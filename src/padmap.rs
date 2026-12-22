//! Button remapping for the controller that is forwarded to the Thor while mirroring.
//!
//! scrcpy reads controllers through SDL and has no remap option of its own. SDL however reads
//! `SDL_GAMECONTROLLERCONFIG`, a list of mapping strings (`guid,name,a:b0,b:b1,...`) that replace
//! the built-in ones. So ThorBro asks SDL (the same library scrcpy uses, loaded at run time) for
//! the current mapping of every connected controller, swaps the fields the user wants swapped
//! and hands the result to scrcpy through that variable. Nothing is installed or bundled for this.
//!
//! The map is `output -> source`: "when the Thor should see `output`, press `source` on the pad".
//! Names are SDL's logical buttons (`a` = bottom face button on an Xbox pad). The Nintendo layout
//! swaps A/B and X/Y, because on a Nintendo pad A is the right-hand button, not the bottom one.
//! Sticks are never remapped.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Logical buttons that can be remapped, in the order the UI shows them.
pub const BUTTONS: [&str; 17] = [
    "a", "b", "x", "y", "leftshoulder", "rightshoulder", "lefttrigger", "righttrigger",
    "back", "start", "guide", "leftstick", "rightstick", "dpup", "dpdown", "dpleft", "dpright",
];

/// What the user chose, saved in `settings.json`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct PadMap {
    /// `"default"` (pad as it is), `"nintendo"` (A/B and X/Y swapped) or `"custom"`.
    pub layout: String,
    /// For `"custom"`: output button -> source button. Buttons not listed stay as they are.
    pub custom: BTreeMap<String, String>,
}

impl Default for PadMap {
    fn default() -> Self {
        PadMap { layout: "default".into(), custom: BTreeMap::new() }
    }
}

impl PadMap {
    /// Checks the names before saving.
    pub fn validate(&self) -> Result<(), String> {
        if !["default", "nintendo", "custom"].contains(&self.layout.as_str()) {
            return Err(format!("Unknown controller layout: {}", self.layout));
        }
        for (out, src) in &self.custom {
            if !BUTTONS.contains(&out.as_str()) || !BUTTONS.contains(&src.as_str()) {
                return Err(format!("Unknown controller button: {out} / {src}"));
            }
        }
        Ok(())
    }

    /// output -> source for every button that differs from the pad's own layout.
    pub fn effective(&self) -> BTreeMap<String, String> {
        let pairs: Vec<(String, String)> = match self.layout.as_str() {
            "nintendo" => [("a", "b"), ("b", "a"), ("x", "y"), ("y", "x")]
                .iter()
                .map(|(o, s)| (o.to_string(), s.to_string()))
                .collect(),
            "custom" => self.custom.iter().map(|(o, s)| (o.clone(), s.clone())).collect(),
            _ => Vec::new(),
        };
        pairs.into_iter().filter(|(o, s)| o != s).collect()
    }
}

/// Applies `map` to one SDL mapping string. Fields that aren't remappable buttons (guid, name,
/// sticks, platform, ...) are kept as they are. An output whose source the pad doesn't have
/// gets no field, so it does nothing.
pub fn remap_mapping(base: &str, map: &BTreeMap<String, String>) -> String {
    let fields: Vec<&str> = base.trim().trim_end_matches(',').split(',').collect();
    let value_of = |key: &str| fields.iter().skip(2).find_map(|f| f.strip_prefix(key).and_then(|r| r.strip_prefix(':')));
    let mut out: Vec<String> = Vec::new();
    for (i, field) in fields.iter().enumerate() {
        let key = field.split(':').next().unwrap_or("");
        if i >= 2 && map.contains_key(key) && BUTTONS.contains(&key) {
            continue; // replaced below
        }
        out.push(field.to_string());
    }
    for (output, source) in map {
        if let Some(value) = value_of(source) {
            out.push(format!("{output}:{value}"));
        }
    }
    out.join(",") + ","
}

/// The value for `SDL_GAMECONTROLLERCONFIG`, or `None` when nothing is to be changed (layout
/// "default", or no readable controller). One mapping line per connected controller.
pub fn sdl_config(map: &PadMap) -> Option<String> {
    let effective = map.effective();
    if effective.is_empty() {
        return None;
    }
    let (backend, pads) = sdl::connected();
    let lines: Vec<String> = pads.iter().map(|pad| remap_mapping(&pad.mapping, &effective)).collect();
    // Visible in the terminal / log, like the scrcpy arguments: what scrcpy's SDL is given.
    eprintln!("controller remap via {}: {} pad(s) {}", backend.unwrap_or("no SDL"), lines.len(), lines.join(" | "));
    if lines.is_empty() { None } else { Some(lines.join("\n")) }
}

/// Names of the connected controllers and the SDL that found them, for the Stream tab.
/// No SDL found = `None` and no names.
pub fn controllers() -> (Option<&'static str>, Vec<String>) {
    let (backend, pads) = sdl::connected();
    (backend, pads.into_iter().map(|pad| pad.name).collect())
}

/// Minimal access to SDL's game controller API, loaded when needed (`libloading`).
///
/// scrcpy 3.2+ is built on SDL3 (its Windows build ships `SDL3.dll`), older ones on SDL2. The
/// mapping must come from the same SDL generation as scrcpy's, because the GUIDs of the same
/// pad can differ between them (a line with an unknown GUID is silently ignored). So SDL3 is
/// tried first, then SDL2.
mod sdl {
    use libloading::{Library, Symbol};
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::path::PathBuf;
    use std::sync::Mutex;

    pub struct Pad {
        pub name: String,
        pub mapping: String,
    }

    /// SDL isn't meant to be initialised from two threads at once.
    static LOCK: Mutex<()> = Mutex::new(());
    const INIT_GAMECONTROLLER: u32 = 0x0000_2000; // SDL_INIT_GAMECONTROLLER (2) = SDL_INIT_GAMEPAD (3)

    /// Library file names to try: next to scrcpy first (the Windows build ships its own), then the system.
    fn candidates(names: &[&str]) -> Vec<PathBuf> {
        let mut list = Vec::new();
        if let Some(dir) = crate::stream::scrcpy_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            for name in names.iter().filter(|n| n.ends_with(".dll")) {
                list.push(dir.join(name));
            }
        }
        list.extend(names.iter().map(PathBuf::from));
        list
    }

    fn load(names: &[&str]) -> Option<Library> {
        candidates(names).iter().find_map(|path| unsafe { Library::new(path).ok() })
    }

    /// The connected game controllers and which SDL answered ("SDL3", "SDL2"; `None` = no SDL found).
    pub fn connected() -> (Option<&'static str>, Vec<Pad>) {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(lib) = load(&["SDL3.dll", "libSDL3.so.0", "libSDL3.so", "libSDL3.0.dylib", "libSDL3.dylib"]) {
            if let Some(pads) = unsafe { read_sdl3(&lib) } {
                return (Some("SDL3"), pads);
            }
        }
        if let Some(lib) = load(&["SDL2.dll", "libSDL2-2.0.so.0", "libSDL2.so", "libSDL2-2.0.0.dylib", "libSDL2.dylib"]) {
            if let Some(pads) = unsafe { read_sdl2(&lib) } {
                return (Some("SDL2"), pads);
            }
        }
        (None, Vec::new())
    }

    unsafe fn text(ptr: *const c_char) -> Option<String> {
        if ptr.is_null() { None } else { Some(CStr::from_ptr(ptr).to_string_lossy().into_owned()) }
    }

    unsafe fn read_sdl3(lib: &Library) -> Option<Vec<Pad>> {
        let init: Symbol<unsafe extern "C" fn(u32) -> bool> = lib.get(b"SDL_Init\0").ok()?;
        let quit: Symbol<unsafe extern "C" fn()> = lib.get(b"SDL_Quit\0").ok()?;
        let gamepads: Symbol<unsafe extern "C" fn(*mut c_int) -> *mut u32> = lib.get(b"SDL_GetGamepads\0").ok()?;
        let mapping_for: Symbol<unsafe extern "C" fn(u32) -> *mut c_char> = lib.get(b"SDL_GetGamepadMappingForID\0").ok()?;
        let name_for: Symbol<unsafe extern "C" fn(u32) -> *const c_char> = lib.get(b"SDL_GetGamepadNameForID\0").ok()?;
        let free: Symbol<unsafe extern "C" fn(*mut c_void)> = lib.get(b"SDL_free\0").ok()?;
        if !init(INIT_GAMECONTROLLER) {
            return None;
        }
        let mut pads = Vec::new();
        let mut count: c_int = 0;
        let ids = gamepads(&mut count);
        if !ids.is_null() {
            for i in 0..count.max(0) as usize {
                let id = *ids.add(i);
                let raw = mapping_for(id);
                let Some(mapping) = text(raw) else { continue };
                free(raw as *mut c_void);
                pads.push(Pad { name: text(name_for(id)).unwrap_or_else(|| "Controller".into()), mapping });
            }
            free(ids as *mut c_void);
        }
        quit();
        Some(pads)
    }

    unsafe fn read_sdl2(lib: &Library) -> Option<Vec<Pad>> {
        let init: Symbol<unsafe extern "C" fn(u32) -> c_int> = lib.get(b"SDL_Init\0").ok()?;
        let quit: Symbol<unsafe extern "C" fn()> = lib.get(b"SDL_Quit\0").ok()?;
        let count: Symbol<unsafe extern "C" fn() -> c_int> = lib.get(b"SDL_NumJoysticks\0").ok()?;
        let is_pad: Symbol<unsafe extern "C" fn(c_int) -> c_int> = lib.get(b"SDL_IsGameController\0").ok()?;
        let mapping_for: Symbol<unsafe extern "C" fn(c_int) -> *mut c_char> = lib.get(b"SDL_GameControllerMappingForDeviceIndex\0").ok()?;
        let name_for: Symbol<unsafe extern "C" fn(c_int) -> *const c_char> = lib.get(b"SDL_GameControllerNameForIndex\0").ok()?;
        let free: Symbol<unsafe extern "C" fn(*mut c_void)> = lib.get(b"SDL_free\0").ok()?;
        if init(INIT_GAMECONTROLLER) != 0 {
            return None;
        }
        let mut pads = Vec::new();
        for i in 0..count() {
            if is_pad(i) == 0 {
                continue;
            }
            let raw = mapping_for(i);
            let Some(mapping) = text(raw) else { continue };
            free(raw as *mut c_void);
            pads.push(Pad { name: text(name_for(i)).unwrap_or_else(|| "Controller".into()), mapping });
        }
        quit();
        Some(pads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XBOX: &str = "030000005e040000ea02000000000000,Xbox,a:b0,b:b1,x:b2,y:b3,back:b6,start:b7,leftshoulder:b4,lefttrigger:a2,leftx:a0,platform:Linux,";

    #[test]
    fn nintendo_swaps_face_buttons() {
        let map = PadMap { layout: "nintendo".into(), custom: BTreeMap::new() };
        let out = remap_mapping(XBOX, &map.effective());
        assert!(out.contains(",a:b1,") && out.contains(",b:b0,") && out.contains(",x:b3,") && out.contains(",y:b2,"));
        assert!(out.contains("leftx:a0") && out.contains("platform:Linux") && out.starts_with("030000005e040000ea02000000000000,Xbox,"));
    }

    #[test]
    fn custom_trigger_to_button_and_missing_source() {
        let mut custom = BTreeMap::new();
        custom.insert("a".to_string(), "lefttrigger".to_string());
        custom.insert("x".to_string(), "dpup".to_string()); // the pad has no dpup field here
        let map = PadMap { layout: "custom".into(), custom };
        let out = remap_mapping(XBOX, &map.effective());
        assert!(out.contains(",a:a2,") && !out.contains(",x:"));
        assert!(map.validate().is_ok());
    }

    #[test]
    fn default_changes_nothing_and_bad_names_fail() {
        assert!(PadMap::default().effective().is_empty());
        let mut bad = PadMap { layout: "custom".into(), ..Default::default() };
        bad.custom.insert("a".into(), "nope".into());
        assert!(bad.validate().is_err());
    }
}

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/thorbro-icon-transparent-dark.svg">
    <img src="docs/thorbro-icon-transparent.svg" width="160" alt="ThorBro mascot">
  </picture>
</p>

<h1 align="center">ThorBro</h1>

<p align="center">
  A desktop app for the <b>AYN Thor</b>. Manage files and games on the Thor,<br>
  sync save files with your PC, and stream between PC and Thor. Over USB, with adb.
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇ Download</b></a> ·
  <a href="docs/GUIDE.md">Guide</a> ·
  <a href="#setup">Setup</a> ·
  <a href="#troubleshooting">Troubleshooting</a>
</p>

---

## What it is

ThorBro runs on Windows, Linux and macOS. It talks to the Thor over a USB cable through adb.
You need **USB debugging** turned on on the Thor. Nothing else has to be installed on the Thor.

ThorBro is a fan project. It is not affiliated with AYN.

## Features

| Area | What it does |
|---|---|
| **Start** | Shows the Thor's battery, storage (internal and SD card), CPU load, RAM and CPU temperature. The ThorBro mascot shows a mood based on these values. Lists your games per console, with covers. Shows your pinned folders. |
| **Files** | File manager for the Thor's internal storage and SD card. Multi-select, cut/copy/paste, drag into folders, right-click menu, sorting, pinned folders. |
| **Game sorting** | Drop a game anywhere in the window. ThorBro detects the system and suggests the matching folder in your games library. Switch updates and DLC can go to `switch/update`. |
| **Unpacking** | Extracts zip, 7z and tar itself, before copying or in place on the Thor. File names are made SD-card safe. |
| **File pool** | Collect files from the Thor, then copy them all to the PC in one go. |
| **Import ES-DE info** | Writes ES-DE `systeminfo.txt` files into console folders that ES-DE didn't create. |
| **Saves** | Push saves PC → Thor or Thor → PC with one click. Shows which side is newer. **Makes a backup before every overwrite.** Imports saves from archives. |
| **Mirror screens** | Mirrors the top screen, the bottom screen or both to your PC (via scrcpy). View only. |
| **Stream PC games** | Play PC games on the Thor with [Sunshine](https://github.com/LizardByte/Sunshine) and [Moonlight](https://github.com/moonlight-stream/moonlight-android). ThorBro checks the setup, helps with pairing and starts games on the Thor. |
| **Command line** | Mirror screens and sync saves from a terminal. |

## Screenshots

<!--
  Placeholders. Add real screenshots to docs/screenshots/ and uncomment the lines below.

  ![Start tab](docs/screenshots/start.png)
  ![Files tab](docs/screenshots/files.png)
  ![Saves tab](docs/screenshots/saves.png)
  ![Stream tab](docs/screenshots/stream.png)
-->

_Screenshots will follow._

---

## Status

Be aware: parts of ThorBro were built without a Thor at hand. They are covered by unit tests and a browser test with a fake adb bridge, **not** by a real device.
The step-by-step list is [docs/DEVICE-TESTS.md](docs/DEVICE-TESTS.md). Results go into this table.

| Area | Verified on a real Thor |
|---|---|
| Connection, Start status, file manager, copy queue | Yes (used daily) |
| Saves Eden/Citron-style (Switch), Azahar (3DS) | Partly. Re-check with the list |
| Trash, undo, folder scan, grid, search | Not yet |
| Saves: Vita3K, Cemu, Dolphin, melonDS, PS2 cards, extdata | Not yet |
| Wi-Fi adb, Log tab, update hint | Not yet |
| Send over Wi-Fi (Thor app receive server) | Protocol tested against a fake server only, not a real Thor |
| Mirror screens, PC stream | Partly |

---

## Setup

### 1. On the Thor: turn on USB debugging

**ThorBro can't see the Thor without USB debugging.** You only do this once.

1. Open **Settings → About device**. Tap **Build number** 7 times until it says you are a developer.
2. Open **Settings → System → Developer options**. Turn on **USB debugging**.
3. Connect the Thor to your PC with a USB cable.
4. The Thor asks *"Allow USB debugging?"*. Tick **"Always allow from this computer"** and tap **OK**.

### 2. On your PC: install ThorBro

Get the file for your system from the [Releases page](../../releases/latest).

| System | File | Notes |
|---|---|---|
| **Windows 10/11** | `ThorBro_x.y.z_x64-setup.exe` | Installer. adb and scrcpy are included. |
| | `ThorBro-x.y.z-windows-portable.zip` | No install. Unzip and run `ThorBro.exe`. Keep the `tools` folder next to it. |
| **Linux** | `ThorBro_x.y.z_amd64.AppImage` | Any distro. Install adb and scrcpy yourself. |
| | `.deb` / `.rpm` | Ubuntu/Debian/Mint or Fedora/openSUSE. Install adb and scrcpy yourself. |
| **macOS** *(experimental)* | `.dmg` | Untested. Only attached if the macOS build succeeded. Otherwise [build from source](#build-from-source). Install adb and scrcpy with Homebrew. |

<details>
<summary><b>Windows</b></summary>

ThorBro isn't signed with a paid certificate. SmartScreen may say *"Windows protected your PC"*.
Click **More info**, then **Run anyway**.

If Windows doesn't see the Thor at all, install the [Google USB Driver](https://developer.android.com/studio/run/win-usb) and plug the Thor back in.
</details>

<details>
<summary><b>Linux</b></summary>

Install adb and scrcpy:

```bash
# Arch / Manjaro / CachyOS
sudo pacman -S android-tools android-udev scrcpy

# Ubuntu / Debian / Mint / Pop!_OS
sudo apt install adb scrcpy

# Fedora
sudo dnf install android-tools scrcpy

# openSUSE
sudo zypper install android-tools scrcpy
```

Make the AppImage executable, then start it:

```bash
chmod +x ThorBro_*.AppImage
./ThorBro_*.AppImage
```

- The AppImage won't start and mentions *FUSE*: install `fuse2` (Arch) or `libfuse2` (Ubuntu).
- The `.deb` and `.rpm` need WebKitGTK 4.1 and GTK 3. The package manager installs them. The AppImage bundles them.
</details>

<details>
<summary><b>macOS</b></summary>

Install adb and scrcpy:

```bash
brew install android-platform-tools scrcpy
```

**The current macOS build is unsigned.** macOS may block it or say *"ThorBro is damaged and can't be opened"*.
The app is not damaged. macOS blocks unsigned apps downloaded from the internet.

Move ThorBro to **Applications**, then run this once in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/ThorBro.app
```

This removes the download flag, so macOS opens the app. It is only needed for unsigned builds.
</details>

### 3. Start ThorBro

Start ThorBro and plug in the Thor. The status in the top right shows the device name once the Thor is found.
Click it to reconnect.

---

## Usage

### Start

- **Thor status:** battery, internal storage, SD card, CPU load, RAM and CPU temperature.
  Values that can't be read are left out, e.g. the SD card when none is inserted.
  Readings refresh every 4 seconds while the Start tab is open.
- **ThorBro's mood:** the mascot on Start and in the header reacts to the status.
  Working hard at 80 % CPU or 70 °C and up. Tired at 20 % battery or less when not charging.
  Stuffed when internal storage is at least 90 % full. Asleep when no Thor is connected.
- **Games:** one block per console folder, with the installed emulators and square covers.
  Covers come from the iiSU launcher art on your Thor. ThorBro ships no art.
  Click a game to open its folder in Files.
- **Files needed per console:** under each console's emulators, ThorBro says if the files the emulators can't do without look present: Switch `prod.keys` and firmware, PS2 BIOS, Vita firmware, and optional ones (DS BIOS, Wii U `keys.txt`). It only looks at presence and size. It never downloads or copies keys, firmware or BIOS files; a missing one only gets a hint where it goes (hover the chip). Nothing is blocked. The emulators' usual locations are used and are not yet confirmed on a Thor.
- **Pinned folders:** one click opens them in Files.
- **Drop files anywhere:** works on every tab. Games go to their console folder, other files to the folder open in Files.

### Files and games

- **Add files:** drag files or folders into the window. Or press Ctrl+O, or right-click the list → *Add files …* / *Add folder …*.
  If ThorBro recognizes a game, it suggests a target folder (★). You can change it before copying.
  Other files go into the open folder.
- **Games library:** ThorBro looks for ES-DE `ROMs/` folders on internal storage and the SD card.
  ES-DE creates them on its first launch. For any other folder, open it and press **Set games folder**.
- **Archives:** tick *Extract first* when dropping. It is pre-ticked for systems whose emulator can't read packed games.
  rar and tar.xz need [7-Zip](https://www.7-zip.org) (or `unrar` / `bsdtar`) on the PC.
- **Organize:** select with click, Ctrl+click, Shift+click, Ctrl+A or by dragging a frame.
  Drag entries onto a folder or a part of the path bar to move them. Hold Ctrl to copy.
  Moves inside one storage are instant. Copies, and moves between internal storage and SD card, run in the copy queue with progress and *Cancel*.
- **Undo:** *Ctrl+Z* undoes the last move or copy on the Thor: moved entries go back where they came from (never overwriting), copies go to the Trash. Every batch is logged in `ThorBro/logs` in the same format as the Thor app.
- **Thor log:** The *Log* tab shows the Thor's system log (`adb logcat`) live: pause, lowest level, one app only (it must be running), a text filter, and *Save log to PC …* for bug reports. It also opens the Thor app's own logs (`ThorBro/logs`).
- **Language:** English and German. The select on Start (*Auto*, *English*, *Deutsch*) switches it; *Auto* follows the system language. Names of files, games and folders are never translated, and the command line stays English. The German table is `ui/js/core/i18n.js`; text without a German entry simply stays English (new strings are welcome as pull requests).
- **First-run setup:** when adb or the Thor is missing, Start shows a card instead of raw errors: it says if adb is found, offers *Download adb* (Google's official platform-tools, into ThorBro's own folder `thorBro/tools` in your data folder; nothing system-wide, no admin rights), walks through USB debugging step by step with the current step highlighted (also when the Thor waits for your OK), and on Windows names a USB device with a driver problem and points to the Google USB Driver. *Download scrcpy* is offered the same way for screen mirroring. Your own adb/scrcpy (next to ThorBro or in `PATH`) always wins. Downloads start only when you press the button.
- **Debug info:** *Copy debug info* on Start copies ThorBro's version, your OS, the adb and scrcpy versions, the Thor's model and Android version, the games folders found and the last errors shown. Your home folder, user name and the Thor's serial number are removed. Nothing is sent anywhere; paste it into a bug report.
- **Without a cable:** *Use over Wi-Fi …* on Start now starts with a choice: **A** only send files (no adb, needs the Thor app, step by step in the dialog), or **B** use everything over Wi-Fi (adb): B1 with the cable once, B2 pairing without a cable with numbered steps. The text below describes B. It switches a plugged-in Thor to Wi-Fi (`adb tcpip`, until the Thor restarts) or pairs with the code from Android's *Wireless debugging*. ThorBro remembers the address and reconnects by itself; with the Thor on USB and Wi-Fi at once, USB is used. Files, Saves, Status and Stream work the same.
- **Send over Wi-Fi (no adb):** *Send over Wi-Fi (no adb) …* on Start sends files and folders to the ThorBro app without a cable and without USB debugging. On the Thor press *Start receiving* in the ThorBro tab (it shows a 6 digit code and an address), then *Find my Thor* here (or type the address), enter the code and add files. They land in the Thor's `Download` folder, or in a folder below it that you name; nothing is overwritten (`a (2).nsp`), and *Cancel* stops after the current piece without leaving a half file under the real name. Plain HTTP on your home network, protected by the code (5 wrong tries lock it until restarted on the Thor). Needs Thor app 0.2+ with the receive server.
- **Screenshots and recordings:** *Screenshots and recordings …* on Start shows the pictures and screen recordings from the Thor's usual folders (`Pictures/Screenshots`, `DCIM/Screenshots`, `Movies` …) as a gallery, newest first. Tick some and *Copy to PC …*; with *then move to the Thor's Trash* ticked they go to the Trash, but only after the whole copy finished without an error (restore from *Trash* in Files). *Take screenshot* (one button per screen when the Thor reports its screens) saves a PNG in `Pictures/Screenshots` with `screencap`.
- **Several devices:** with two or more adb devices attached (second Thor, a phone, USB and Wi-Fi at once) the pill at the top says "2 devices" and shows the one in use; click it to choose by model, connection and serial. The choice is remembered and used whenever that device is ready; *Choose automatically* goes back to the default (USB before Wi-Fi).
- **Save watch (opt-in):** tick *Check for newer saves when the Thor connects* on the Saves tab. After each connection ThorBro looks at every save in the background (read-only, nothing is copied) and puts a number on the Saves tab, e.g. "3 games newer on the Thor" in its tooltip. Open Saves and decide; backups before overwriting stay as they are.
- **Copy progress:** the strip at the bottom shows file X of Y, percent and, after a few seconds, the time left for the running file; *Cancel* stops the running copy and removes the half file (only if it did not exist before).
- **New versions:** a few seconds after start, the Start page says when a newer ThorBro or Thor app is out, with a link to its release page. Nothing is downloaded or installed by itself; install the new version when ThorBro is closed and no copy is running.
- **No ES-DE?** *Create game folders …* (in the "No games folder found" hint in Files, or *+ Add a console or a folder* on Start) creates a `ROMs` folder with one folder per console you tick, each with a `systeminfo.txt` like ES-DE writes, so dropped games can be sorted right away. Existing folders and files are kept.
- **Grid view:** *Grid* in the Files toolbar shows the folder as tiles; pictures (JPEG, PNG, WebP up to 16 MB, e.g. screenshots) show a thumbnail, copied from the Thor only while in view and kept in the cover cache. The arrow keys move by tile and line. *List* switches back; the choice is remembered.
- **Picture preview:** pictures also show a small thumbnail in the list view. Enter, Space or a double click opens a picture large; ← and → step through the folder, *Add to pool* puts it in the file pool. Nothing on the Thor changes.
- **Themes:** the *Theme* select on Start switches Forest (default), Midnight, Dusk, Aurora, Cherry, Paper (light), High contrast or *Custom colors* (five color fields). Everything follows at once, there are no animations. The choice is remembered per PC.
- **Game art:** save cards show the game's cover (iiSU's art on the Thor, matched by title ID or title). *Fetch game art* on Start and on Saves reads the Thor's games again and copies missing covers into the PC cache.
- **Search:** the box in the Files toolbar (*Ctrl+F*) filters the open folder while you type. With *Sub folders* ticked, *Enter* also searches everything below the open folder on the Thor (not `Android/` and the Trash); clicking a hit opens its folder with it selected.
- **Scan for games:** *Scan Download* in the sidebar (or *Scan this folder for games …* in the context menu of any Thor folder) looks at the files directly in the folder and shows where each one would go in the games folder: games, updates and DLC are recognized like dropped files, Switch files without title ID ask game, update or DLC, and saves, cheats, mods, apps, firmware and unfinished downloads stay where they are. Nothing moves before *Move*, and *Ctrl+Z* puts the whole scan back. The same rules as *Scan this folder* in the Thor app.
- **Clean up the library:** *Clean up the library …* at the bottom of Start scans a games folder on the Thor and shows the size per console, duplicates (identical content by MD5, or the same game name and file type, e.g. two regions), archives that look broken (empty, wrong header, zip without its end, CHD without header; the check can't prove every byte is fine) and junk next to the games (`.nfo`, `.txt`, `.url` … directly in a console folder; `systeminfo.txt` and files inside game folders are left alone). It is a preview: you tick what to remove and it goes to the Trash. Files over 1 GB are not compared by content.
- **Compare PC and Thor:** *Compare PC and Thor …* at the bottom of Start (next to *Clean up the library*) reads a games folder on the PC (one folder per console inside) and one on the Thor and lists per console what is only on the PC, only on the Thor, on both, and which games have another size. Games match by console, name without region tags and file type; contents are not hashed. *Copy N games to the Thor / to the PC* queues the missing ones in the normal copy queue (progress, Cancel, nothing is overwritten) and shows the size and the free space on the Thor first.
- **ES-DE media:** *Copy ES-DE media …* at the bottom of Start copies covers, marquees, screenshots, videos and so on from ES-DE on the PC (`~/ES-DE/downloaded_media`, or the folder you choose) to the Thor's `ES-DE/downloaded_media`. Only for games that are on the Thor (file names match), and only what is missing or has another size. You see the size per media type first; videos and manuals are not ticked by default. It runs in the copy queue with progress and *Cancel*; files that arrived stay.
- **Trash:** *Del* moves entries into the Trash of their storage (`ThorBro/trash`, the same Trash as the Thor app). *Trash* in the sidebar restores them where they came from, or deletes them for good after asking. Emptying the Trash is the only way to delete for good.
- **Protected folders:** storage roots, `Android/`, `ThorBro/`, the games folder with its system folders, and Azahar's data in the 3DS folder (apart from `load` and `cheats`) can't be cut, moved, renamed or deleted, and nothing can be pasted into `Android/`, `ThorBro/` or Azahar's data. Copying out always works, and so do drops from the PC. Dragging a folder to move it asks first. Same rules as the Thor app.
- **Never overwrites:** if a name is taken (uploads, paste, moves, sorted drops), the new entry gets a counter: `a.txt` → `a (2).txt`. Same rule as the Thor app.
- **Pinned folders:** press the pin button in the path bar (or Ctrl+D). Pins show in the Files sidebar and on Start.
  Up to 12 pins. A folder that is gone shows as "not found". Remove it with × or right-click.
- **Keys:** Ctrl+O add files · Backspace or Alt+Up up · Alt+Left/Right back/forward · F2 rename · Del delete ·
  Ctrl+Shift+N new folder · Ctrl+D pin · F5 refresh · Enter open · Shift+F10 menu · type letters to jump to a name.

### File pool (Thor → PC)

The file pool sits at the bottom of the Files sidebar. It is the way to copy files from the Thor to the PC.

1. Drag entries into the pool, or right-click → *Add to file pool*. Entries can come from different folders.
2. Press **Copy to PC…** and pick a folder on the PC.

The copy runs in the copy queue with progress and *Cancel*. It never overwrites files on the PC: a taken name gets a counter (`a (2).txt`). The Thor stays untouched.
The pool is cleared when you close ThorBro.

### Import ES-DE info

For console folders that ES-DE didn't create, e.g. a `Wii` folder from another launcher.

1. Open the games folder in Files. Right-click empty space in the list → **Import ES-DE info …**.
2. ThorBro shows a preview. It writes a `systeminfo.txt` into each console folder it recognizes.
   Folders whose name only differs by case from the ES-DE name (`Wii` → `wii`) can be renamed.
3. Nothing is written until you confirm.

ROM files are never touched. Unknown folders are left alone. An existing `systeminfo.txt` is only replaced if you tick it.

### Saves

1. In the **Saves** tab, click **+ Add a game save**.
2. Search the game. The results come from the games on your Thor.
3. Pick the emulator. Emulators with a save for this game come first. The others are greyed out.
4. ThorBro shows the save folder it found (path, number of files, last change). Click **Add this save**.
   Wrong folder? Click **Wrong folder? Browse**.

Each game then shows which side has the newer save. **Continue on PC** and **Continue on Thor** copy it over.
The first **Continue on PC** asks where the save lives on the PC.

- **Sync all:** *Sync all …* checks every save and shows one list with the newer side of each game preselected (conflicts with the same age are highlighted and left on *Skip*). Change the direction or choose *Skip* per game, confirm once, and ThorBro copies them one after the other. Each overwrite is backed up first and checked afterwards, as with the single buttons. It warns about newer targets, running emulators and memory cards that are replaced as a whole.
- **Backup setup:** *Backup setup …* (Saves tab) puts the ES-DE gamelists and favorites, custom collections, settings and custom systems, plus the settings folders of installed emulators you tick, into one dated zip on the PC (`setup-backups` in the data folder). *Restore* shows first, per folder, how many files are new, would be overwritten or look the same; then it backs up the current state of exactly those folders and merges the zip into the Thor (files from the backup replace same-named files, files only on the Thor stay). Saves have their own sync; covers and videos are not included. The emulator settings locations are the usual ones, not all confirmed on a Thor.
- The old save is backed up before every overwrite. Open the backups from the game's menu → *Open backups*.
- Import a save package (e.g. a 100 % save) from the game's menu → *Import save …*. Sources: an archive or folder on the PC, a dropped file, or the Thor.
- Some emulators can't be written to yet. Then *Continue on Thor* is disabled and says why.
- **Game not on the Thor?** Click *The game isn't on the Thor* in the dialog. ThorBro then searches all folders on the PC and the Thor.

> **Optional:** if [Claude Code](https://claude.com/claude-code) is installed and logged in (`claude` in a terminal),
> the *The game isn't on the Thor* search lets the AI pick the matching folders. This helps with Switch and 3DS emulators,
> which store saves in title-ID folders. Without Claude Code you pick them yourself.

### Mirror Thor screens

Open **Stream → Mirror Thor screens**. Click *Both screens*, *Top only* or *Bottom only*.
Each screen opens in its own window. Audio comes with the top screen only. *Stop mirroring* closes them.
You keep playing on the Thor.

The top screen is display id 0, the bottom screen id 4. If a screen fails, the error shows under the status and the other screen keeps running.

### Stream PC games to your Thor

You need [Sunshine](https://docs.lizardbyte.dev/projects/sunshine/latest/md_docs_2getting__started.html) on the PC
and [Moonlight](https://github.com/moonlight-stream/moonlight-android) on the Thor.
For playing away from home also [Tailscale](https://tailscale.com/download) on both. ThorBro doesn't install or ship any of them.

Open **Stream → Stream PC games**. The chips at the top show if Sunshine runs, if Tailscale is connected and if Moonlight is on the Thor.
Click a chip for details.

Enter your Sunshine web UI login once under **Help → Sunshine on this PC**. It is stored in your system keychain, not in ThorBro's settings.

1. **Pair:** tap the PC in Moonlight on the Thor. Click *Pair Moonlight* in ThorBro, type the PIN that Moonlight shows, click *Pair*. Only needed once.
2. **Play:** open the PC's game list in Moonlight once. Then click *Play on Thor* next to a game in ThorBro.

**Send to Thor app** (in the *Thor app* card) sends this PC and your game list to the
[ThorBro Android app](https://github.com/catzeyea/ThorBroAndroid) on the Thor.
ThorBro can't see if the app accepted it. Check the app's Status tab on the Thor.

### Command line

```text
thorbro                       start the app
thorbro stream [top|bottom]   mirror screens (default: both)
thorbro displays              list the screens scrcpy can mirror
thorbro list                  list configured games
thorbro status <game>         compare saves
thorbro pc <game>             pull the Thor's save to the PC
thorbro thor <game>           push the PC's save to the Thor
```

Game names can be shortened: `thorbro pc totk`, `thorbro status zelda`.

---

## Troubleshooting

| Problem | Fix |
|---|---|
| **"No Thor found"** | **Check that USB debugging is on** ([Setup step 1](#1-on-the-thor-turn-on-usb-debugging)). Try another cable (some only charge) or another port. Then click the device status at the top to reconnect. |
| **"Confirm the USB debugging prompt on the Thor"** | A dialog is open on the Thor. Confirm it. If none shows up, tap *Revoke USB debugging authorizations* in Developer options and plug the cable back in. |
| **Windows doesn't see the Thor** | Install the [Google USB Driver](https://developer.android.com/studio/run/win-usb) and plug the Thor back in. |
| **Linux: "no permissions" / "unauthorized"** | udev rules are missing. Install `android-udev` (Arch) or `android-sdk-platform-tools-common` (Debian/Ubuntu), then replug. |
| **"adb not found"** | Windows: keep the `tools` folder next to `ThorBro.exe`. Linux/macOS: install adb (see [Setup](#2-on-your-pc-install-thorbro)). |
| **macOS: "ThorBro is damaged"** | The build is unsigned. Run `xattr -dr com.apple.quarantine /Applications/ThorBro.app` (see the macOS section in [Setup](#2-on-your-pc-install-thorbro)). |
| **No games on Start / no game folders** | Launch ES-DE on the Thor once so it creates `ROMs/`. Or open your games folder in Files and press **Set games folder**. |
| **Bottom screen doesn't start or stays black** | Check that the bottom screen is on. Run `thorbro displays` to list the ids scrcpy sees. If the bottom screen isn't id 4, please [open an issue](../../issues). |

More problems and a short walk-through: [docs/GUIDE.md](docs/GUIDE.md).

Found a bug? Press *Copy debug info* on Start and paste it into a [new issue](../../issues), together with what happened.

---

## Where is my data?

| What | Linux | Windows | macOS |
|---|---|---|---|
| Configured saves | `~/.config/thor-save/games.json` | `%APPDATA%\thor-save\games.json` | `~/Library/Application Support/thor-save/games.json` |
| Save backups | `~/.local/share/thor-save/backups/` | `%APPDATA%\thor-save\backups\` | `~/Library/Application Support/thor-save/backups/` |
| Settings (pins, games folders) | `~/.config/thorBro/settings.json` | `%APPDATA%\thorBro\settings.json` | `~/Library/Application Support/thorBro/settings.json` |
| Cover cache | `~/.cache/thorBro/art/` | `%LOCALAPPDATA%\thorBro\art\` | `~/Library/Caches/thorBro/art/` |

ThorBro doesn't send anything to the internet. The one exception is the optional AI save search. It passes the folder paths it found to Claude Code.

---

## Build from source

You need [Rust](https://rustup.rs) (stable).
On Linux you also need WebKitGTK 4.1 (Arch: `webkit2gtk-4.1`, Ubuntu: `libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev`).

```bash
git clone https://github.com/catzeyea/ThorBro.git
cd ThorBro
cargo build --release          # -> target/release/thorbro(.exe)
```

Installers and packages are built with the Tauri CLI (needs Node.js):

```bash
npx @tauri-apps/cli@2 build    # -> target/release/bundle/
```

The Rust backend is in `src/` (Tauri 2). The UI is plain HTML/CSS/JS in `ui/`.
See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for a walkthrough (German: [docs/ARCHITEKTUR.md](docs/ARCHITEKTUR.md)).

Releases are built by GitHub Actions from a version tag. See [CONTRIBUTING.md](CONTRIBUTING.md#releasing-a-new-version).

---

## Contributing

Issues and pull requests are welcome, especially macOS testing, other Thor firmware versions,
and more systems and emulators. See [CONTRIBUTING.md](CONTRIBUTING.md).

---

## License

ThorBro uses two licenses.

| What | License |
|---|---|
| Source code (`src/`, `ui/` except the paths below, `tests/`, build files) | [MIT](LICENSE) |
| Mascot, logo, icons and design files: `ui/assets/mascot/`, `ui/assets/logo-256.png`, `icons/`, `docs/logo*`, `docs/thorbro-icon-transparent*.svg`, `docs/design/` | **All rights reserved** by Alek ([catzeyea](https://github.com/catzeyea)). Use only with written permission. See [ASSETS-LICENSE.md](ui/assets/ASSETS-LICENSE.md). |
| Font in `ui/assets/fonts/` (JetBrains Mono) | [SIL Open Font License 1.1](ui/assets/fonts/OFL.txt) |

**Forks** may use the code freely under MIT, but must replace the mascot, logo and icons with their own.

The Windows release bundles the [scrcpy](https://github.com/Genymobile/scrcpy) Windows release unchanged:
scrcpy (Apache 2.0), FFmpeg (LGPL 2.1 or later), SDL3 (zlib), libusb (LGPL 2.1 or later) and adb from the
[Android SDK Platform-Tools](https://developer.android.com/tools/releases/platform-tools)
([Android SDK terms](https://developer.android.com/studio/terms)).
Versions and license texts are in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt), which is also in the Windows downloads.

ThorBro doesn't include any games, BIOS files or firmware. Only use games you own.

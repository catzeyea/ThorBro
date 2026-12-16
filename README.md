<p align="center">
  <img src="docs/thorbro-icon-transparent.svg" width="260" alt="ThorBro logo">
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

<p align="center">
  <img src="docs/catzeyea-thorbro-diagram.png" width="960" alt="ThorBro logo">
</p>

## What it is

ThorBro runs on Windows, Linux and macOS. It talks to the Thor over a USB cable through adb.
You need **USB debugging** turned on on the Thor. Nothing else has to be installed on the Thor.

ThorBro is a fan project. It is not affiliated with AYN.

## Features

| Area | What it does |
|---|---|
| **Start** | The Thor's battery, storage, CPU, RAM and temperature, with a mascot that reacts. Games per console with covers, pinned folders, an **Emulators** card (installed, missing, versions). |
| **Files** | File manager for internal storage and SD card: multi-select, drag and drop, list or grid with pictures, search, Trash, **Properties**, **History** with Undo, free-space and FAT32 check. |
| **Game sorting** | Drop a game anywhere. ThorBro finds the console, unpacks zip, 7z and tar, and files it in your games library. **Scan** sorts a whole folder, and can watch for new downloads. |
| **Saves** | Sync saves PC ⇄ Thor with one click or **Sync all**. Backup before every overwrite, save import, optional watch for newer saves. |
| **Setup backup** | ES-DE data and emulator settings in one zip, with preview on restore. |
| **Mirror screens** | Top, bottom or both screens on your PC (scrcpy), with picture quality up to *Best* and a *Gaming* preset. |
| **Stream PC games** | [Sunshine](https://github.com/LizardByte/Sunshine) and [Moonlight](https://github.com/moonlight-stream/moonlight-android): ThorBro checks the setup, pairs and starts games. |
| **Wi-Fi** | Use adb without a cable, or send files to the Thor app without adb. Several devices are supported. |
| **More** | Gallery for screenshots and recordings, PC ⇄ Thor library compare, ES-DE media copy, library cleanup, Log tab, setup card for adb and scrcpy. |
| **Make it yours** | Settings tab, 8 themes, layout and picture options, English and German, help on **?** / **F1**. |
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
| Newer features (Properties, History, space check, game watch, mirror quality, Emulators card) | Not yet. Tested in a browser harness and unit tests only |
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

The basics. Everything in detail is in [docs/USAGE.md](docs/USAGE.md), a walk-through in the [guide](docs/GUIDE.md).

- **Add games:** drop them anywhere in the window. ThorBro suggests the console folder. Or press **Scan Download** to sort what is already on the Thor. *Ctrl+Z* undoes it.
- **Move files:** drag, cut and paste in **Files**. Deleting goes to the Trash. Nothing is overwritten, and system folders only give a warning.
- **Saves:** **Saves → + Add a game save**, then *Continue on PC* or *Continue on Thor*. *Sync all …* does every game at once. The old save is always backed up first.
- **Mirror screens:** **Stream → Mirror Thor screens**, with a choice of picture quality.
- **Stream PC games:** needs Sunshine on the PC and Moonlight on the Thor. See [docs/USAGE.md](docs/USAGE.md#stream-pc-games-to-your-thor).
- **Help in the app:** **?** or **F1** explains the open tab.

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

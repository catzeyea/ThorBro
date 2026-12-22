# ThorBro guide

A short walk through the first hour, and what to do when something goes wrong.
The [README](../README.md) has every feature in detail.

## 1. Install

1. On the Thor: **Settings → About device**, tap *Build number* 7 times. Then **Settings → System → Developer options → USB debugging** on.
2. On the PC: download ThorBro from the [Releases page](../../../releases/latest). Windows: the installer or the portable zip. Linux: AppImage, `.deb` or `.rpm`, and install `adb` and `scrcpy` from your package manager. See the README for the commands.

## 2. Connect

1. Plug the Thor in with a USB cable that carries data.
2. Start ThorBro. On the Thor, tick *Always allow from this computer* and tap **OK**.
3. The top right shows the Thor's name. **Start** now shows battery, storage and temperature.

No cable? **Start → Use over Wi-Fi …** switches the Thor to wireless adb. USB stays the first choice when both exist.

## 3. Sort games

1. Drag a game (zip, 7z or the file itself) anywhere into the ThorBro window.
2. ThorBro suggests the console folder (★). Change it if it is wrong and confirm.
3. Archives are unpacked first where the emulator can't read them packed.

Games already on the Thor but in the wrong place: **Files → Scan Download**, check the preview, press **Move**. `Ctrl+Z` puts everything back.
No ES-DE on the Thor yet? **Create game folders …** makes a `ROMs` folder with one folder per console.

## 4. Sync saves

1. **Saves → + Add a game save**, search the game, pick the emulator, check the folder, **Add this save**.
2. Each game shows which side is newer. **Continue on PC** or **Continue on Thor** copies it.
3. Before every overwrite ThorBro makes a backup (game menu → *Open backups*).

## 5. Stream

- **Mirror Thor screens:** *Stream → Mirror Thor screens*. View only, uses scrcpy.
- **PC games on the Thor:** install Sunshine on the PC and Moonlight on the Thor, then follow *Stream → Stream PC games*. Pair once, then *Play on Thor*.

## 6. Moving files from the Thor to the PC

Drag entries into the **File pool** (Files sidebar), then **Copy to PC…**. Dragging a file straight out of the window is not supported; the pool works the same on every system.

### Updates without a release

Settings > About > **Update channel**: *Release* (default) only points to published releases. *Nightly* follows every new build of `main`: the Start page then shows **Update now**, which downloads the new ThorBro (or the Thor app, installed over adb) and installs it. It waits while a copy or sync is running. The Thor app keeps its data on update.

## Troubleshooting

| Symptom | What to do |
|---|---|
| **"No Thor found"** | USB debugging on? Another cable (many only charge)? Another port? Then click the device status at the top. |
| **"Confirm the USB debugging prompt on the Thor"** | Look at the Thor's screen and tap *Allow*. No prompt? Developer options → *Revoke USB debugging authorizations*, replug. |
| **"unauthorized" or "no permissions" (Linux)** | udev rules are missing. Arch: `android-udev`. Debian/Ubuntu: `android-sdk-platform-tools-common`. Replug afterwards. |
| **Windows doesn't see the Thor** | Install the [Google USB Driver](https://developer.android.com/studio/run/win-usb) (Device Manager → the Thor → Update driver → Browse → the extracted folder). Replug. Try a USB 2.0 port. |
| **"adb not found"** | Windows: keep the `tools` folder next to `ThorBro.exe`. Linux/macOS: install adb. |
| **Dragging a file out of ThorBro does nothing (Wayland, Hyprland, …)** | Not supported. Use the **File pool** and **Copy to PC…**. |
| **Dropping files into ThorBro does nothing (Wayland)** | Use *Ctrl+O* or right-click → *Add files …* instead. |
| **Games land in the wrong folder** | Change the suggested folder in the drop dialog. For other launchers than ES-DE, open your games folder in Files and press **Set games folder**. |
| **No games on Start** | Start ES-DE on the Thor once (it creates `ROMs/`), or use **Create game folders …**. |
| **Wi-Fi connection drops** | Wireless adb ends when the Thor restarts. Plug it in once and switch again, or pair with the code from *Wireless debugging*. |
| **Bottom screen stays black** | Check it is on, run `thorbro displays` in a terminal; the bottom screen should be id 4. |
| **A save is not found** | *The game isn't on the Thor* searches all folders of PC and Thor. |
| **Something else** | Press **Copy debug info** on Start and paste it into a [new issue](../../../issues). |

## Screenshots

Real screenshots follow in issue #37; they have to come from the real app on a Thor.

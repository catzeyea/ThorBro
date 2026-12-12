# Real-device test checklist

Most features were built and tested without a Thor in reach: Rust unit tests, and the UI in a
browser with a fake adb bridge (`tests/ui`). This list is for everything that touches a real
Thor. Run it with a Thor plugged in, a **spare copy** of your saves, and a few throw-away files.

How to use it: do the steps, compare with *Expected*, and write `PASS`, `FAIL` or `SKIP` into the
last column. Put the app version (Help → About) and date in the header below. For every FAIL, open an
issue with the step number and the Log tab's saved log (*Save log to PC …*).

| | |
|---|---|
| ThorBro version | |
| Thor firmware / Android | |
| OS of the PC | |
| Date / tester | |

Nothing here should delete or overwrite anything you care about. Where a step does, it says so.

## 0. Connection

| # | Do | Expected | Result |
|---|---|---|---|
| 0.1 | Plug in the Thor with USB debugging on, start ThorBro. | Header shows the device name, Start shows battery, storage, RAM, temperature. | |
| 0.2 | Revoke USB debugging authorizations on the Thor, replug. | Header says to confirm the prompt; after tapping *Allow* it connects without restarting. | |
| 0.3 | Unplug the cable while Files is open. | Header goes to "no device", no crash, the mascot sleeps. Replug reconnects. | |
| 0.4 | Insert/remove the SD card. | SD card appears/disappears in Start and Files. No false "SD card" error without a card. | |

### First-run setup

| # | Do | Expected | Result |
|---|---|---|---|
| 0.5 | Start ThorBro without adb on the PC (rename it away or use a clean VM). | The setup card says adb is missing; *Download adb* installs it into `thorBro/tools`; the Thor is found afterwards without restarting. | |
| 0.6 | Same for scrcpy (*Download scrcpy*), then mirror a screen. | scrcpy found in `thorBro/tools/scrcpy`, mirroring starts. | |
| 0.7 | With adb but without USB debugging / without confirming the prompt. | The card shows the steps with the right one highlighted, no raw adb text. | |
| 0.8 | Windows without the USB driver. | The card names the device with the driver problem and points to the Google USB Driver. | |
| 0.9 | Linux without udev rules. | The card explains udev rules (state "no permissions"). | |

## 1. Files, trash and undo

| # | Do | Expected | Result |
|---|---|---|---|
| 1.1 | Create a folder `tb-test` on internal storage, rename it, then drag a PC file into it. | Folder created, renamed, file copied with progress. | |
| 1.2 | Copy the file inside the Thor (Ctrl+C / Ctrl+V). | Second file named `name (2).ext`, original untouched. | |
| 1.3 | Move the file to a folder on the SD card. | Runs in the copy queue (different storage), progress and *Cancel* work. | |
| 1.4 | Press `Del` on the copy. | Entry moves to `ThorBro/trash` on its storage and disappears from the folder. | |
| 1.5 | Trash tab → restore it. | Back at its original path. Restore with a taken name keeps both (counter). | |
| 1.6 | Trash tab → delete for good (confirm). | Entry gone from `ThorBro/trash`. | |
| 1.7 | Move two entries, press Ctrl+Z. | They return to the original folder, never overwriting. | |
| 1.8 | Copy an entry, press Ctrl+Z. | The copy lands in the Trash. | |
| 1.9 | Try to delete `Android/` or move a storage root. | A warning explains what could happen. **Nothing is blocked** (except moving a storage root). Cancel it. | |
| 1.10 | Open a folder with 2000+ entries. | List scrolls smoothly, no freeze. | |
| 1.11 | Grid view in a folder with screenshots. | Thumbnails appear for visible tiles only. | |
| 1.12 | Search (Ctrl+F), then *Sub folders* + Enter. | Hits from below the open folder, not from `Android/` or the Trash. | |

## 2. Folder scan

| # | Do | Expected | Result |
|---|---|---|---|
| 2.1 | Put one ROM, one Switch update and one `.nfo` into `Download`. *Scan Download*. | The ROM and update get a target folder in the games folder, the `.nfo` stays. | |
| 2.2 | Press *Move*. | Files land where announced. | |
| 2.3 | Ctrl+Z. | The whole scan is put back. | |

## 3. Saves (per emulator)

Use a **copy** of one save per emulator. *Backups* are in the game's menu → *Open backups*.

| # | Emulator / system | Do | Expected | Result |
|---|---|---|---|---|
| 3.1 | Eden / Citron / Sudachi / yuzu forks (Switch) | Add a save, *Continue on PC*, then change it on the PC and *Continue on Thor*. | Both directions copy, a backup exists before each overwrite, verification passes. | |
| 3.2 | Vita3K (PS Vita) | Same. | Save under `ux0/user/00/savedata/<TITLEID>` is found and copied. | |
| 3.3 | Cemu / Wii U | Same. | Save folder for the title found, copied both ways. | |
| 3.4 | Dolphin (GameCube / Wii) | Same, one Wii game. | Wii save under `title/00010000/...` handled. | |
| 3.5 | melonDS (DS) | Same, single `.sav` file. | File copied, backup made. | |
| 3.6 | AetherSX2/NetherSX2 (PS2) | Same, *Memory card contents*. | Card contents and diff shown, save copied. | |
| 3.7 | Azahar / Citra (3DS) extdata | Add a game with extdata. | Extdata found next to the save, copied. | |
| 3.8 | Any | Import a save package (archive, folder, from the Thor). | Preview, backup, files in place. | |
| 3.9 | Any | Game not on the Thor → *The game isn't on the Thor*. | Search over PC and Thor folders finds candidates. | |
| 3.10 | Any | Open the game on the Thor after a push. | The emulator loads the pushed save. | |

### Sync all

| # | Do | Expected | Result |
|---|---|---|---|
| 3.11 | Saves → *Sync all …* with 3+ games set up. | One list, newer side preselected per game, same-age differences highlighted and on *Skip*. | |
| 3.12 | Skip one game, confirm the rest. | Only ticked games are copied, each with a backup; the skipped one is untouched. | |
| 3.13 | Include a game whose emulator is running. | Confirmation names it, it is closed before the copy. | |

### Setup backup

| # | Do | Expected | Result |
|---|---|---|---|
| 3.14 | Saves → *Backup setup …*. Tick ES-DE items and one emulator, *Create backup*. | Zip in the backup list; opening it shows `manifest.json` and the folders. | |
| 3.15 | Change a favorite in ES-DE on the Thor, then *Preview restore* of the backup. | Preview shows the changed gamelist as overwritten; nothing changed yet. | |
| 3.16 | *Restore ticked*. Restart ES-DE. | Favorite is back; a `ThorBro-before-restore-…zip` exists with the state before. Emulator settings load. | |

## 4. Wi-Fi, log, update

| # | Do | Expected | Result |
|---|---|---|---|
| 4.1 | *Use over Wi-Fi …* → switch (adb tcpip), unplug. | Thor stays connected over Wi-Fi; Files and Saves work. | |
| 4.2 | Pair with the code from Android's *Wireless debugging*. | Pairing succeeds, address is remembered, reconnects after restart. | |
| 4.3 | Replug USB while on Wi-Fi. | USB is preferred, no duplicate devices. | |
| 4.4 | Log tab → start, open an app on the Thor. | Live lines, pause, level filter, app filter, text filter work. | |
| 4.5 | *Save log to PC …*. | File written, readable. | |
| 4.6 | Open the Thor app's logs in the Log tab. | `ThorBro/logs` entries listed. | |
| 4.7 | Start with a newer release available. | Start shows a hint with a link. Nothing is downloaded. | |

### Screenshots and recordings
- [ ] Start, *Screenshots and recordings …*: your screenshots show with thumbnails; recordings show as "video". If a folder is missing, tell us where the Thor keeps them.
- [ ] *Take screenshot* (each screen): a new PNG appears; the second screen shows the second screen, not a copy of the first.
- [ ] Tick two, *Copy to PC …* with *move to Trash*: files arrive on the PC, then vanish from the Thor and are in *Trash*.
### Several devices
- [ ] Plug in a phone with USB debugging next to the Thor: the pill says "2 devices"; clicking lists both with model and "in use".
- [ ] Pick the phone: Files/Status show the phone. Restart ThorBro: still the phone. *Choose automatically*: back to the default.

### Save watch
- [ ] Saves tab: tick *Check for newer saves when the Thor connects*. Play a game on the Thor so its save is newer, replug: a number appears on the Saves tab, the tooltip says which side is newer. Nothing was copied.

### Send over Wi-Fi (no adb)
- [ ] Thor app: ThorBro tab, *Start receiving*. PC: Start, *Send over Wi-Fi (no adb) …*, *Find my Thor*. The Thor appears (if not, type the address from the Thor).
- [ ] Wrong code: the message says so. Right code, add a file and a folder: they arrive in `Download` (and below the folder you typed).
- [ ] Send the same file twice: the second arrives as `name (2).ext`, the dialog says so.
- [ ] A big file (1 GB+): progress moves; *Cancel* stops and leaves no `.thorbro-part` file.
- [ ] PC on another network or VPN: clear "Couldn't reach the Thor" message.

## 5. Games and streaming

| # | Do | Expected | Result |
|---|---|---|---|
| 5.1 | *Create game folders …* on a Thor without ES-DE. | `ROMs` with chosen consoles and `systeminfo.txt`. Existing files untouched. | |
| 5.2 | Drop a `.pkg` for PS Vita (with zRIF). | Converted and placed in the Vita folder. | |
| 5.3 | Mirror top / bottom / both screens. | Windows open, bottom screen is display id 4. | |
| 5.4 | Stream tab with Sunshine + Moonlight: pair, *Play on Thor*. | Game starts on the Thor. | |
| 5.5 | Linux/Wayland: add a Thor file to the File pool, *Copy to PC…*. | File arrives on the PC. | |
| 5.6 | Windows: unplug and replug without the Google USB driver. | Message explains the driver. | |

## 6. Start page checks

| # | Do | Expected | Result |
|---|---|---|---|
| 6.1 | Start, with Eden (or another Switch emulator) that has keys and firmware installed. | The Switch block shows "keys, firmware and BIOS look ready". | |
| 6.2 | Rename `prod.keys` on the Thor temporarily, press F5 / reconnect. | A warning chip "prod.keys missing" with a hint in its tooltip. Rename it back. | |
| 6.3 | Same for PS2 BIOS (`files/bios`), Vita3K firmware, Cemu `keys.txt`. | Right chip, or "ready" when present. Note any emulator whose real location differs. | |
| 6.4 | *Copy debug info* on Start, paste it. | Version, OS, adb/scrcpy, device, folders; no user name, home path or serial number. | |

## 7. Library cleanup

| # | Do | Expected | Result |
|---|---|---|---|
| 7.1 | Start → *Clean up the library …* on your real games folder. | Scan finishes (note the time for N files), sizes per console are plausible. | |
| 7.2 | Copy one ROM twice under another name into the same console folder. Scan again. | Shown as "Identical content". Tick the copy → Move to Trash → it is in the Trash tab. | |
| 7.3 | Put a truncated zip (cut a copy in half) and an empty `.7z` into a console folder. | Both listed as broken with a reason; good archives are not listed. | |
| 7.4 | Add `readme.txt` next to games, and one inside a DOS game folder. | Only the first is listed as junk. `systeminfo.txt` never. | |

### Compare PC and Thor
- [ ] Start, *Compare PC and Thor …*, choose your PC games folder: counts per console look right; a game with a different region tag on each side counts as "both".
- [ ] *Copy N games to the Thor* for one small console: the games land in the right console folder, the console folder is created if missing.

## 8. ES-DE media

| # | Do | Expected | Result |
|---|---|---|---|
| 8.1 | Start → *Copy ES-DE media …* with media on the PC. | Estimate per type; games not on the Thor are not counted. | |
| 8.2 | Copy covers only. Open ES-DE on the Thor. | Covers show for the games; videos untouched. | |
| 8.3 | Run the dialog again. | Covers say "already there", nothing to copy. | |

## 9. Language

| # | Do | Expected | Result |
|---|---|---|---|
| 9.1 | Start → language select → *Deutsch*. | The page reloads in German: tabs, Start, Files, Saves, Stream, Log, dialogs. File and game names stay as they are. | |
| 9.2 | Note English text that stays in a German page. | Add it to `ui/js/core/i18n.js` (or list it in an issue). | |

## Honest status

After each run, update the *Verified on a real Thor* table in the [README](../README.md#status).
Anything marked FAIL or SKIP stays "not verified".

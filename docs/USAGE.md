# Usage

The details behind the [README](../README.md). A shorter walk-through is the [guide](GUIDE.md).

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
- **Emulators card:** shows which emulators are installed (x of y), their version and where their saves are. Missing ones are greyed out with a short note; nothing is an error. A click jumps to the Saves tab.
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
- **Layout:** *Layout …* (Settings → Appearance) sets the density (compact, normal, roomy), the tile size in Files and which tabs and Start cards show. Start and Files can't be hidden.
- **Pictures:** *Pictures …* sets the picture size (S, M, L) and when titles show (never, on hover or focus, always) for Files, Saves and the gallery.
- **Settings tab:** the gear tab gathers the options in sections: Appearance, Device, Library, Saves, Notifications, Backup and About.
- **Help:** the **?** button in the header or **F1** opens a short card for the open tab with a link to the guide. *Show a tip the first time I open a tab* is off by default.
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
- **Properties:** right-click → *Properties* or *Alt+Enter* shows type, size, date, owner, permissions and free space; for a folder also the total size and number of files. Read only.
- **History:** *History* in the Files sidebar lists the last 10 batches (moves, scans) with *Undo*, also after a restart. Nothing is overwritten; a taken place keeps the file where it is and says so.
- **Space check:** before copying to the Thor ThorBro checks free space and the FAT32 limit (no single file of 4 GB or more). It only refuses what cannot work; if it cannot read the values, nothing is blocked.
- **Default scan folder:** right-click a folder → *Set as default scan folder* (one per storage). *Scan* uses it, and for internal storage *Open Files here at start* is offered.
- **Watch for new games (opt-in):** the switch under *Scan* in the Files sidebar checks the scan folder every 3 minutes while a Thor is connected and offers *Sort now* when new games arrived. Off by default; unfinished downloads are ignored.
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
**Picture quality** (remembered): *Standard* (16 Mbit/s H.264), *Sharp* (40 Mbit/s H.264), *Best* (60 Mbit/s H.265; fails if the Thor has no H.265 encoder) and *Gaming* (30 Mbit/s H.264 with low-latency options). Sharp and Best also raise the audio quality; Best sends uncompressed audio. The status line shows the mode in use. Not tested on a real Thor yet.
Each screen opens in its own window. Audio comes with the top screen only. *Stop mirroring* closes them.

**Picture quality** (next to the tiles): *Standard* 16 Mbit/s, *Sharp* 40 Mbit/s, *Gaming* 30 Mbit/s CBR with minimal buffers, *Smooth* 120 fps at 40 Mbit/s (for the 120 Hz screen; needs a USB 3 cable and an encoder that can do it, otherwise use Gaming), *Best* 60 Mbit/s H.265. The running mode is shown per screen.

**Cleanest possible picture over USB-C:** mirroring always goes through the Thor's video encoder, so it is lossy. A lossless image needs the Thor's USB-C video output (DisplayPort) into an HDMI capture card on the PC, shown in OBS or mpv. ThorBro doesn't drive that path; mirroring remains the one-cable option.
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

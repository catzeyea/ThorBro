// ThorBro UI – languages (issue #80). English is the default and the text in the code. German is
// a table that maps the English text to German; the page is translated in place when the language
// is German (text, title, placeholder and aria-label), including everything built later
// (dialogs, toasts, lists), so no code changes per string are needed.
//
// - Language: "auto" (follows the system language), "en" or "de". The choice is stored in
//   localStorage and changed with the select on the Start page (the page reloads).
// - Exact texts live in DE, texts with numbers or names in DE_PATTERNS (regular expressions).
// - What is user data is never translated: file names, game titles, paths (SKIP selectors).
// - A text without a German entry stays English. `I18N.missing` lists them, to see what to add.
// - The command line and log files stay English.
"use strict";

const DE = {
  // ---- header, tabs, start
  "Start": "Start", "Files": "Dateien", "Saves": "Spielstände", "Stream": "Stream", "Log": "Log",
  "Looking for Thor …": "Suche den Thor …",
  "Zzz…": "Zzz…",
  "Waiting for my Thor. Plug it in with USB.": "Ich warte auf meinen Thor. Steck ihn per USB an.",
  "Use over Wi-Fi …": "Über WLAN nutzen …",
  "Copy debug info": "Debug-Infos kopieren",
  "Drop files anywhere in ThorBro": "Dateien einfach irgendwo in ThorBro ablegen",
  "On any page. Games, updates and DLC go into the right folder on your Thor, other files into the folder open in Files.": "Auf jeder Seite. Spiele, Updates und DLC landen im richtigen Ordner auf dem Thor, andere Dateien im Ordner, der unter Dateien offen ist.",
  "pinned": "angepinnt", "Games": "Spiele", "by console, with covers from the launchers on your Thor": "nach Konsole, mit Covern aus den Launchern auf deinem Thor",
  "storage": "Speicher", "Trash": "Papierkorb", "Scan Download": "Download scannen",
  "Pin the open folder with the pin button.": "Pinne den offenen Ordner mit der Pin-Taste.",
  "libraries": "Bibliotheken", "File pool": "Dateisammlung",
  "Collect files and folders from the Thor here, then copy them all to your PC in one go. Drag them in from the list. The Thor stays untouched.": "Sammle hier Dateien und Ordner vom Thor und kopiere sie dann auf einmal auf deinen PC. Zieh sie aus der Liste hinein. Der Thor bleibt unverändert.",
  "Drop here": "Hier ablegen", "You pick the folder on your PC next. Nothing on the Thor changes.": "Als Nächstes wählst du den Ordner auf deinem PC. Auf dem Thor ändert sich nichts.",
  "Copy to PC…": "Auf den PC kopieren …", "Clear pool": "Sammlung leeren",
  "Sub folders": "Unterordner", "Hide empty": "Leere ausblenden", "Grid": "Raster", "List": "Liste", "New folder": "Neuer Ordner",
  "keyboard shortcuts": "Tastenkürzel", "Keyboard shortcuts": "Tastenkürzel",
  "Add files from the PC": "Dateien vom PC hinzufügen", "Open": "Öffnen", "Up one folder": "Eine Ebene höher", "Back / forward": "Zurück / vor",
  "Refresh": "Aktualisieren", "Filter this folder": "Diesen Ordner filtern", "Select all": "Alles auswählen", "Copy": "Kopieren", "Cut": "Ausschneiden",
  "Paste here": "Hier einfügen", "Undo last move or copy": "Letztes Verschieben oder Kopieren rückgängig", "Rename": "Umbenennen",
  "Move to Trash": "In den Papierkorb", "Delete": "Löschen", "Pin / unpin folder": "Ordner anpinnen / lösen", "Menu for the selection": "Menü für die Auswahl",
  "No games folder found.": "Kein Spieleordner gefunden.",
  "ThorBro looks for a": "ThorBro sucht auf jedem Speicher nach einem",
  "folder on every storage. If your games are somewhere else (e.g.": "-Ordner. Liegen deine Spiele woanders (z. B.",
  "), open or select that folder below.": "), öffne oder wähle diesen Ordner unten aus.",
  "Create game folders …": "Spieleordner anlegen …", "Set games folder": "Spieleordner festlegen",
  "Name": "Name", "Size": "Größe", "Modified": "Geändert",
  "No Thor connected": "Kein Thor verbunden",
  "Plug the Thor in with USB and make sure USB debugging is on. ThorBro wakes up as soon as it sees it.": "Steck den Thor per USB an und prüfe, ob USB-Debugging an ist. ThorBro wacht auf, sobald er ihn sieht.",
  "Drop to add to the Thor": "Loslassen, um auf den Thor zu kopieren", "Goes into": "Kommt nach", "Cancel": "Abbrechen",
  "Move a save between PC and Thor with one click. Every copy makes a backup first.": "Verschiebe einen Spielstand mit einem Klick zwischen PC und Thor. Vor jedem Kopieren wird ein Backup gemacht.",
  "Backup setup …": "Setup sichern …", "Sync all …": "Alle abgleichen …", "+ Add a game save": "+ Spielstand hinzufügen",
  "No saves yet": "Noch keine Spielstände", "Add a game save: search the game, pick the emulator that has your save, done.": "Spielstand hinzufügen: Spiel suchen, den Emulator mit deinem Spielstand wählen, fertig.",
  "Thor log": "Thor-Log", "The Thor's system log (adb logcat), for bug reports. Start an app first to follow only its lines.": "Das Systemlog des Thor (adb logcat), für Fehlerberichte. Starte zuerst eine App, um nur ihre Zeilen zu verfolgen.",
  "Save log to PC …": "Log auf dem PC speichern …", "System log": "Systemlog", "ThorBro app logs": "Logs der ThorBro-App", "All apps": "Alle Apps", "Pause": "Pause",
  "Stream PC games": "PC-Spiele streamen", "Mirror Thor screens": "Thor-Bildschirme spiegeln", "Help": "Hilfe", "Check again": "Erneut prüfen",
  "Play on Thor": "Auf dem Thor spielen", "Scan PC games": "PC-Spiele suchen",
  "Pick what the Thor should start. It opens Moonlight and connects.": "Wähle, was der Thor starten soll. Er öffnet Moonlight und verbindet sich.",
  "Not checked yet.": "Noch nicht geprüft.", "Thor app": "Thor-App", "Sends this PC and your game list to ThorBro on the Thor.": "Schickt diesen PC und deine Spieleliste an ThorBro auf dem Thor.",
  "Send to Thor app": "An die Thor-App senden", "Pair Moonlight": "Moonlight koppeln", "Pairing is only needed once.": "Das Koppeln ist nur einmal nötig.",
  "Nothing is streaming right now.": "Gerade läuft kein Stream.", "Mirror screens": "Bildschirme spiegeln",
  "Shows the Thor's screens on your PC over USB (scrcpy). View only unless you forward the keyboard, controllers or mouse below. Audio comes with the top screen.": "Zeigt die Bildschirme des Thor per USB auf deinem PC (scrcpy). Nur Ansicht, außer du leitest unten Tastatur, Controller oder Maus weiter. Der Ton kommt mit dem oberen Bildschirm.",
  "Both screens": "Beide Bildschirme", "Top only": "Nur oben", "Bottom only": "Nur unten", "Forward to the Thor": "An den Thor weiterleiten",
  "Keyboard": "Tastatur", "Controller": "Controller", "Mouse": "Maus", "Nothing running right now.": "Gerade läuft nichts.", "Stop mirroring": "Spiegeln beenden",
  "← Back to Stream": "← Zurück zu Stream", "Help and details": "Hilfe und Details",
  "Everything you rarely need. Open a section when something does not work.": "Alles, was du selten brauchst. Öffne einen Abschnitt, wenn etwas nicht klappt.",
  "Open Moonlight on the Thor and tap this PC.": "Öffne Moonlight auf dem Thor und tippe auf diesen PC.", "Moonlight shows a 4-digit PIN.": "Moonlight zeigt eine vierstellige PIN.",
  "Type the PIN in ThorBro (Stream, Pair Moonlight) and press Pair. ThorBro hands it to Sunshine.": "Gib die PIN in ThorBro ein (Stream, Moonlight koppeln) und drücke Koppeln. ThorBro gibt sie an Sunshine weiter.",
  "PC not listed? Tap + in Moonlight and type the PC's address (see Addresses below).": "PC nicht in der Liste? Tippe in Moonlight auf + und gib die Adresse des PCs ein (siehe Adressen unten).",
  "Addresses of this PC": "Adressen dieses PCs", "Sunshine on this PC": "Sunshine auf diesem PC", "Sunshine login": "Sunshine-Login", "Apps on the Thor": "Apps auf dem Thor",
  "Starting games": "Spiele starten", "Shown once a Sunshine login is saved.": "Wird angezeigt, sobald ein Sunshine-Login gespeichert ist.",
  "Low-latency checklist": "Checkliste für geringe Latenz", "PC on a cable.": "PC am Kabel.", "Connect it to the router by Ethernet.": "Verbinde ihn per Ethernet mit dem Router.",
  "Thor on 5 GHz Wi-Fi": "Thor im 5-GHz-WLAN", ", close to the router.": ", nah am Router.", "GPU sync:": "GPU-Sync:",
  "Measure it:": "Miss nach:", "Try 120 FPS": "Probiere 120 FPS",
  "Moonlight setup guide ↗": "Moonlight-Einrichtung ↗", "What the stats mean ↗": "Was die Statistik bedeutet ↗", "Sunshine performance tuning ↗": "Sunshine-Leistung optimieren ↗", "Troubleshooting ↗": "Fehlersuche ↗",
  "Stream profile": "Stream-Profil", "Show stream profile": "Stream-Profil anzeigen", "Drop to send": "Zum Senden loslassen",
  "Main": "Hauptbereich", "Reconnect": "Neu verbinden", "Thor status": "Thor-Status", "Use the Thor without a cable": "Den Thor ohne Kabel nutzen",
  "Copy version, system and device info for a bug report": "Version, System- und Geräteinfos für einen Fehlerbericht kopieren",
  "Updates": "Updates", "Drop files anywhere": "Dateien überall ablegen", "Pinned folders": "Angepinnte Ordner", "Locations": "Orte",
  "Restore or delete for good what was moved to the Trash": "Verschobenes aus dem Papierkorb wiederherstellen oder endgültig löschen",
  "Empties the pool. Files on the Thor are not touched.": "Leert die Sammlung. Dateien auf dem Thor bleiben unberührt.",
  "Location": "Ort", "Back (Alt+Left)": "Zurück (Alt+Links)", "Back": "Zurück", "Forward (Alt+Right)": "Vor (Alt+Rechts)", "Forward": "Vor",
  "Refresh (F5)": "Aktualisieren (F5)", "Pin this folder (Ctrl+D)": "Diesen Ordner anpinnen (Strg+D)", "Pin this folder": "Diesen Ordner anpinnen",
  "Filter (Ctrl+F)": "Filtern (Strg+F)", "Enter also searches the sub folders": "Enter durchsucht auch die Unterordner",
  "Hide system folders without games in this games folder": "Systemordner ohne Spiele in diesem Spieleordner ausblenden",
  "No ES-DE on the Thor? Create a ROMs folder with one folder per console": "Kein ES-DE auf dem Thor? Lege einen ROMs-Ordner mit je einem Ordner pro Konsole an",
  "Transfer progress": "Übertragungsfortschritt",
  "Back up ES-DE gamelists, favorites and emulator settings, or restore them": "ES-DE-Gamelists, Favoriten und Emulator-Einstellungen sichern oder wiederherstellen",
  "Check every save and copy the newer side in one go": "Alle Spielstände prüfen und die neuere Seite in einem Rutsch kopieren",
  "Which log": "Welches Log", "App": "App", "Lowest level": "Niedrigste Stufe", "Filter lines": "Zeilen filtern", "Log file": "Logdatei",
  "Check Sunshine, Tailscale and the Thor again": "Sunshine, Tailscale und den Thor erneut prüfen",
  "Scan this PC's Steam library and pick games to add": "Die Steam-Bibliothek dieses PCs durchsuchen und Spiele zum Hinzufügen wählen",
  "Reload the game list": "Spieleliste neu laden",
  "A real mouse pointer on the Thor; if that doesn't work, clicks and drags act as touch": "Ein echter Mauszeiger auf dem Thor; wenn das nicht klappt, wirken Klicks und Ziehen wie Berührungen",
  "Language": "Sprache", "Auto (system language)": "Automatisch (Systemsprache)",

  // ---- themes, game art, picture preview
  "Theme": "Design", "Color theme": "Farbdesign", "Forest": "Wald", "Midnight": "Mitternacht", "Dusk": "Dämmerung", "Aurora": "Aurora", "Cherry": "Kirsche", "Paper": "Papier", "High contrast": "Hoher Kontrast", "Custom colors": "Eigene Farben",
  "Background": "Hintergrund", "Cards": "Karten", "Text": "Text", "Accent": "Akzent", "Main action": "Hauptaktion",
  "Fetch game art": "Game-Art holen", "Copy missing game art from the Thor (iiSU) into the PC cache": "Fehlende Game-Art vom Thor (iiSU) in den PC-Cache kopieren", "Looking for game art on the Thor …": "Suche Game-Art auf dem Thor …",
  "Previous picture (←)": "Vorheriges Bild (←)", "Next picture (→)": "Nächstes Bild (→)", "Add this picture to the file pool": "Bild zur Dateisammlung hinzufügen", "Add to pool": "Zur Sammlung", "Loading …": "Lade …",
  "This picture can't be shown (too big or unreadable).": "Dieses Bild kann nicht angezeigt werden (zu groß oder nicht lesbar).",

  // ---- new dialogs (cleanup, sync all, backups, media, BIOS, debug)
  "Clean up the library …": "Bibliothek aufräumen …", "Clean up the library": "Bibliothek aufräumen",
  "Sizes, duplicates, broken archives and junk": "Größen, Duplikate, kaputte Archive und Müll",
  "Copy ES-DE media …": "ES-DE-Medien kopieren …", "Copy covers, marquees and videos from ES-DE on the PC": "Cover, Marquees und Videos von ES-DE auf dem PC kopieren",
  "Move to Trash anyway": "Trotzdem in den Papierkorb",
  "Scan again": "Erneut scannen", "Close": "Schließen", "Size per console": "Größe pro Konsole", "Duplicates": "Duplikate", "Broken archives": "Kaputte Archive", "Junk next to games": "Müll neben den Spielen",
  "Identical content": "Gleicher Inhalt", "Same name, different file": "Gleicher Name, andere Datei", "Tick all but the first": "Alle außer dem ersten anhaken", "Tick all": "Alle anhaken",
  "Files like .nfo, .txt and .url directly inside a console folder. systeminfo.txt is never listed.": "Dateien wie .nfo, .txt und .url direkt in einem Konsolenordner. systeminfo.txt wird nie aufgeführt.",
  "Identical: same size and checksum. Same name: the same game name and file type with another region or version. Keep one per group.": "Identisch: gleiche Größe und Prüfsumme. Gleicher Name: derselbe Spielname und Dateityp mit anderer Region oder Version. Behalte eine Datei pro Gruppe.",
  "Empty files and archives with a wrong header or a missing end (often unfinished downloads). This looks at the header and the end of the file; it can't check every byte.": "Leere Dateien und Archive mit falschem Kopf oder fehlendem Ende (oft unfertige Downloads). Geprüft werden Anfang und Ende der Datei, nicht jedes Byte.",
  "Looking through the games folder on the Thor … this can take a minute for large libraries.": "Durchsuche den Spieleordner auf dem Thor … bei großen Bibliotheken kann das eine Minute dauern.",
  "Sync all saves": "Alle Spielstände abgleichen", "Checking all saves …": "Prüfe alle Spielstände …", "Everything is in sync.": "Alles ist abgeglichen.",
  "Skip": "Überspringen", "PC → Thor": "PC → Thor", "Thor → PC": "Thor → PC", "Copy these saves?": "Diese Spielstände kopieren?", "Let's go": "Los geht's",
  "Checking what will happen …": "Prüfe, was passieren wird …", "In sync": "Abgeglichen", "Only on the Thor": "Nur auf dem Thor", "Only on the PC": "Nur auf dem PC",
  "Thor save is newer": "Thor-Spielstand ist neuer", "PC save is newer": "PC-Spielstand ist neuer", "No save on either side": "Auf keiner Seite ein Spielstand",
  "Different, but the same age: decide for yourself": "Unterschiedlich, aber gleich alt: entscheide selbst",
  "Use “Continue on PC” once to choose the PC folder": "Erst einmal „Auf dem PC weiterspielen“ nutzen, um den PC-Ordner zu wählen",
  "Back up and restore the Thor setup": "Thor-Setup sichern und wiederherstellen", "Back up": "Sichern", "Restore": "Wiederherstellen", "Create backup": "Backup erstellen",
  "Looking at the Thor …": "Schaue auf dem Thor nach …", "Tick what to include.": "Hake an, was dabei sein soll.", "No backups yet.": "Noch keine Backups.",
  "Preview restore": "Wiederherstellung ansehen", "Choose another backup file …": "Andere Backup-Datei wählen …", "Restore ticked": "Angehakte wiederherstellen",
  "Comparing with the Thor …": "Vergleiche mit dem Thor …",
  "Pick a backup. You see what would change before anything is written, and the current state is backed up first.": "Wähle ein Backup. Du siehst vorher, was sich ändern würde, und der aktuelle Stand wird zuerst gesichert.",
  "Files from the backup replace files with the same name. Files that are only on the Thor stay. Your current state is backed up first.": "Dateien aus dem Backup ersetzen gleichnamige Dateien. Dateien, die nur auf dem Thor liegen, bleiben. Dein aktueller Stand wird zuerst gesichert.",
  "Done. Restart ES-DE on the Thor to see the changes.": "Fertig. Starte ES-DE auf dem Thor neu, um die Änderungen zu sehen.",
  "Copy ES-DE covers and media to the Thor": "ES-DE-Cover und -Medien auf den Thor kopieren", "On the PC": "Auf dem PC", "On the Thor": "Auf dem Thor",
  "Check what is missing": "Prüfen, was fehlt", "Choose …": "Wählen …", "Choose the ES-DE media folder on the PC first.": "Wähle zuerst den ES-DE-Medienordner auf dem PC.",
  "Comparing the PC with the Thor …": "Vergleiche den PC mit dem Thor …", "Everything for the games on the Thor is already there.": "Alles für die Spiele auf dem Thor ist schon da.",
  "No media on the PC matches the games on the Thor.": "Keine Medien auf dem PC passen zu den Spielen auf dem Thor.",
  "No ~/ES-DE/downloaded_media found. Choose the folder where ES-DE on your PC keeps its media.": "Kein ~/ES-DE/downloaded_media gefunden. Wähle den Ordner, in dem ES-DE auf deinem PC die Medien ablegt.",
  "keys, firmware and BIOS look ready": "Keys, Firmware und BIOS sehen bereit aus", "files needed": "benötigte Dateien", "emulators": "Emulatoren",
  "Debug info": "Debug-Infos", "Copy this text into your bug report.": "Kopiere diesen Text in deinen Fehlerbericht.",
  "Debug info copied. Paste it into your bug report.": "Debug-Infos kopiert. Füge sie in deinen Fehlerbericht ein.",

  // ---- status and mood (status.js, device.js)
  "I feel great!": "Mir geht's super!", "Working hard!": "Ich arbeite hart!", "I'm tired…": "Ich bin müde …", "I'm stuffed!": "Ich bin vollgestopft!",
  "All good here.": "Alles gut hier.", "Plenty of battery, plenty of room.": "Viel Akku, viel Platz.",
  "Plenty of battery, plenty of room. Nothing heavy running.": "Viel Akku, viel Platz. Nichts Schweres läuft.",
  "Charging up, plenty of room. Nothing heavy running.": "Lädt, viel Platz. Nichts Schweres läuft.", "Charging up.": "Lädt.", "Nothing heavy running.": "Nichts Schweres läuft.",
  "battery": "Akku", "internal storage": "interner Speicher", "SD card": "SD-Karte", "free": "frei", "cpu": "CPU", "ram": "RAM", "temperature": "Temperatur",
  "cool and calm": "kühl und ruhig", "Internal storage": "Interner Speicher",
  "Connect your Thor to see its games.": "Verbinde deinen Thor, um seine Spiele zu sehen.", "Looking at the games on your Thor …": "Schaue mir die Spiele auf deinem Thor an …",
  "No games folder found yet. Set one up in Files with “Set games folder”.": "Noch kein Spieleordner gefunden. Richte einen unter Dateien mit „Spieleordner festlegen“ ein.",
  "Your games folder has no games yet. Drop some above.": "In deinem Spieleordner sind noch keine Spiele. Leg oben welche ab.",
  "Drag files or folders from your PC into this window to add them to this folder. No drag and drop? Press Ctrl+O or right-click the list.": "Zieh Dateien oder Ordner vom PC in dieses Fenster, um sie diesem Ordner hinzuzufügen. Kein Drag & Drop? Drück Strg+O oder klick mit rechts auf die Liste.",
  "Restart": "Neu starten", "Starting …": "Starte …",
  "Verbose and up": "Ausführlich und höher", "Debug and up": "Debug und höher", "Info and up": "Info und höher", "Warning and up": "Warnung und höher", "Error and up": "Fehler und höher", "Fatal and up": "Fatal und höher",
  "English": "English", "Deutsch": "Deutsch",
  "Moonlight on the Thor, Settings, \"Show performance stats while streaming\".": "Moonlight auf dem Thor, Einstellungen, „Leistungsstatistik beim Streamen anzeigen“.",
  "in Moonlight: the Thor's top screen supports 120 Hz at 1920×1080.": "in Moonlight: Der obere Bildschirm des Thor schafft 120 Hz bei 1920×1080.",
  "(Windows).": "(Windows).", ", AMD": ", AMD", "NVIDIA": "NVIDIA", "Fast Sync": "Fast Sync", "Enhanced Sync": "Enhanced Sync",
  "The data the ThorBro app on the Thor needs to start PC games: PC name, host ID, addresses, port and game names. No passwords or keys. Format: docs/STREAM-PROFILE.md.": "Die Daten, die die ThorBro-App auf dem Thor braucht, um PC-Spiele zu starten: PC-Name, Host-ID, Adressen, Port und Spielnamen. Keine Passwörter oder Schlüssel. Format: docs/STREAM-PROFILE.md.",

  // ---- first-run setup card
  "Let's connect your Thor": "Verbinden wir deinen Thor", "Hide": "Ausblenden", "Optional: screen mirroring": "Optional: Bildschirmspiegelung",
  "adb (talks to the Thor)": "adb (spricht mit dem Thor)", "not found": "nicht gefunden", "Download adb": "adb herunterladen", "Download scrcpy": "scrcpy herunterladen",
  "Downloading … this can take a minute": "Lade herunter … das kann eine Minute dauern", "Check again": "Erneut prüfen",
  "ThorBro downloads Google's official Android platform-tools into its own folder. Nothing is installed system-wide. Or install it yourself (see the README) and press Check again.": "ThorBro lädt die offiziellen Android-Platform-Tools von Google in seinen eigenen Ordner. Es wird nichts systemweit installiert. Oder installiere adb selbst (siehe README) und drücke Erneut prüfen.",
  "scrcpy (shows the Thor's screens on this PC, optional)": "scrcpy (zeigt die Bildschirme des Thor auf diesem PC, optional)",
  "Open Settings → About device and tap Build number 7 times.": "Öffne Einstellungen → Über das Gerät und tippe 7-mal auf Build-Nummer.",
  "Open Settings → System → Developer options and turn on USB debugging.": "Öffne Einstellungen → System → Entwickleroptionen und schalte USB-Debugging ein.",
  "Connect the Thor to this PC with a USB cable that can carry data.": "Verbinde den Thor mit einem USB-Kabel, das auch Daten überträgt, mit diesem PC.",
  "On the Thor tick “Always allow from this computer” and tap OK.": "Hake auf dem Thor „Immer von diesem Computer zulassen“ an und tippe auf OK.",
  "The Thor is waiting for your OK on its screen.": "Der Thor wartet auf dein OK auf seinem Bildschirm.",
  "The Thor is listed but offline. Unplug the cable and plug it in again.": "Der Thor wird gelistet, ist aber offline. Zieh das Kabel ab und steck es wieder an.",
  "More than one Android device is attached. Unplug the others.": "Es sind mehrere Android-Geräte angeschlossen. Zieh die anderen ab.",
  "No Thor found yet. Do these steps once:": "Noch kein Thor gefunden. Mach diese Schritte einmal:",
  "adb is ready.": "adb ist bereit.", "scrcpy is ready.": "scrcpy ist bereit.",

  // ---- common toasts, dialog titles and buttons
  "OK": "OK", "Remove": "Entfernen", "Use this folder": "Diesen Ordner verwenden", "Import": "Importieren", "Scan": "Scannen", "Reload": "Neu laden",
  "Open Files": "Dateien öffnen", "Open profiles folder": "Profilordner öffnen", "Choose folder…": "Ordner wählen …", "Create login": "Login anlegen", "Restart Sunshine now": "Sunshine jetzt neu starten",
  "Copy here": "Hier kopieren", "Keep copying": "Weiter kopieren", "Cancel this one, copy the rest": "Dieses abbrechen, Rest kopieren", "Cancel everything": "Alles abbrechen",
  "Use open folder as games folder": "Offenen Ordner als Spieleordner verwenden",
  "No games folder found yet.": "Noch kein Spieleordner gefunden.", "Thor is not connected": "Der Thor ist nicht verbunden", "The Thor is not connected.": "Der Thor ist nicht verbunden.",
  "Nothing selected": "Nichts ausgewählt", "No storage found on the Thor": "Kein Speicher auf dem Thor gefunden", "Select an entry first": "Wähle zuerst einen Eintrag", "Nothing to paste": "Nichts zum Einfügen",
  "A folder can't be put into itself": "Ein Ordner lässt sich nicht in sich selbst legen", "Nothing to undo": "Nichts rückgängig zu machen", "The folder is still loading": "Der Ordner wird noch geladen",
  "That's not an archive (zip, 7z, rar, tar …)": "Das ist kein Archiv (zip, 7z, rar, tar …)", "Careful": "Vorsicht",
  "This folder is already used as games folder": "Dieser Ordner ist schon ein Spieleordner", "Games folder removed": "Spieleordner entfernt",
  "Stop using this games folder?": "Diesen Spieleordner nicht mehr verwenden?", "Choose another folder …": "Anderen Ordner wählen …", "Choose the games folder": "Spieleordner wählen", "Or type a Thor path": "Oder Thor-Pfad eingeben", "Add this as a games folder?": "Das als Spieleordner hinzufügen?",
  "Enter username and password": "Gib Benutzername und Passwort ein", "Login works and is saved in the keychain": "Login funktioniert und ist im Schlüsselbund gespeichert",
  "Sunshine restarted": "Sunshine neu gestartet", "The PIN has 4 digits; Moonlight shows it on the Thor": "Die PIN hat 4 Stellen; Moonlight zeigt sie auf dem Thor",
  "Tap the PC in Moonlight first": "Tippe zuerst in Moonlight auf den PC", "Paired. Moonlight on the Thor can now stream from this PC.": "Gekoppelt. Moonlight auf dem Thor kann jetzt von diesem PC streamen.",
  "Save a working Sunshine login first": "Speichere zuerst einen funktionierenden Sunshine-Login", "No Steam games found on this PC": "Keine Steam-Spiele auf diesem PC gefunden",
  "This folder can't be pinned": "Dieser Ordner lässt sich nicht anpinnen", "Connect the Thor first (USB debugging on)": "Verbinde zuerst den Thor (USB-Debugging an)",
  "No saves set up yet.": "Noch keine Spielstände eingerichtet.", "Choose save": "Spielstand wählen", "Folder containing the save": "Ordner mit dem Spielstand",
  "Import failed": "Import fehlgeschlagen", "Import save?": "Spielstand importieren?", "No backups for this game yet": "Noch keine Backups für dieses Spiel",
  "Can't write to this emulator yet": "In diesen Emulator kann noch nicht geschrieben werden", "Something went wrong": "Etwas ist schiefgelaufen",
  "Switch: game, update or DLC?": "Switch: Spiel, Update oder DLC?", "Updates": "Updates", "DLC": "DLC", "Mods & patches": "Mods & Patches", "Already in place": "Schon am richtigen Platz",
  "Unclear: stays where it is": "Unklar: bleibt, wo es ist", "Still downloading": "Wird noch heruntergeladen", "Scan a folder for games": "Einen Ordner nach Spielen durchsuchen",
  "Tick something first.": "Hake zuerst etwas an.", "Add a console or a folder": "Konsole oder Ordner hinzufügen", "+ Add a console or a folder": "+ Konsole oder Ordner hinzufügen",
  "Save the Thor log": "Thor-Log speichern", "No games folder set up": "Kein Spieleordner eingerichtet", "Cancel the transfer?": "Übertragung abbrechen?",
  "Wi-Fi forgotten. ThorBro uses USB only.": "WLAN vergessen. ThorBro nutzt nur noch USB.", "+ Add emulator": "+ Emulator hinzufügen",
  "Use the Thor over Wi-Fi": "Den Thor über WLAN nutzen", "Switch to Wi-Fi": "Auf WLAN umschalten", "Pair with code": "Mit Code koppeln", "Pair and connect": "Koppeln und verbinden",
  "Connect to an address": "Mit einer Adresse verbinden", "Connect": "Verbinden", "Forget Wi-Fi": "WLAN vergessen",
  "Continue on PC": "Auf dem PC weiterspielen", "Continue on Thor": "Auf dem Thor weiterspielen", "In sync.": "Abgeglichen.",
  "Only on PC": "Nur auf dem PC", "Only on Thor": "Nur auf dem Thor", "PC save is newer.": "PC-Spielstand ist neuer.", "Thor not connected": "Thor nicht verbunden",
  "Checking the saves …": "Prüfe die Spielstände …", "Couldn't read the saves": "Spielstände konnten nicht gelesen werden", "Open backups": "Backups öffnen", "Import save …": "Spielstand importieren …",
  "Restore backup …": "Backup wiederherstellen …", "Restoring the backup …": "Backup wird wiederhergestellt …",
  "With extra data": "Mit Zusatzdaten", "Made before an import": "Vor einem Import erstellt",
  "Close the game on the PC first.": "Schließe zuerst das Spiel auf dem PC.",
  "A memory card holds the saves of all games on it. The whole card is replaced.": "Eine Memory Card enthält die Spielstände aller Spiele darauf. Die ganze Karte wird ersetzt.",
  "Releases": "Releases", "Release page": "Release-Seite", "Mood": "Stimmung", "Log file": "Logdatei",
  // ---- Wi-Fi dialog, send over Wi-Fi, screenshots, compare, device picker
  "Use the Thor over Wi-Fi": "Den Thor über WLAN nutzen",
  "PC and Thor must be on the same Wi-Fi. Pick what you want to do:": "PC und Thor müssen im selben WLAN sein. Wähle, was du tun willst:",
  "A. Only send files (easiest)": "A. Nur Dateien senden (am einfachsten)",
  "No cable and no USB debugging. Needs the ThorBro app on the Thor.": "Kein Kabel und kein USB-Debugging nötig. Braucht die ThorBro-App auf dem Thor.",
  "Send files over Wi-Fi …": "Dateien per WLAN senden …",
  "B. Use everything over Wi-Fi (Files, Saves, Stream)": "B. Alles über WLAN nutzen (Dateien, Spielstände, Stream)",
  "This sets up Android's wireless debugging. Choose one way:": "Das richtet das „Kabellose Debugging“ von Android ein. Wähle einen Weg:",
  "B1. With the cable (quickest)": "B1. Mit Kabel (am schnellsten)",
  "Plug the Thor in with the USB cable.": "Steck den Thor mit dem USB-Kabel an.",
  "Press the button below.": "Drück unten auf den Knopf.",
  "Unplug the cable.": "Zieh das Kabel wieder ab.",
  "It lasts until the Thor restarts. Then do it again.": "Das hält, bis der Thor neu startet. Danach machst du es noch einmal.",
  "Switch to Wi-Fi": "Auf WLAN umschalten",
  "B2. Without a cable (pairing)": "B2. Ohne Kabel (Koppeln)",
  "On the Thor: Settings, Developer options, turn on “Wireless debugging”.": "Am Thor: Einstellungen, Entwickleroptionen, „Kabelloses Debugging“ einschalten.",
  "Tap “Pair device with pairing code”. The Thor shows an address (like 192.168.1.5:37123) and a 6-digit code. Type both here:": "Tippe auf „Gerät mit Kopplungscode koppeln“. Der Thor zeigt eine Adresse (z. B. 192.168.1.5:37123) und einen 6-stelligen Code. Gib beides hier ein:",
  "Close the pairing window on the Thor. On the “Wireless debugging” screen you see “IP address & port”. Type it here:": "Schließe das Kopplungsfenster am Thor. Auf dem Bildschirm „Kabelloses Debugging“ steht „IP-Adresse und Port“. Gib das hier ein:",
  "Pair and connect": "Koppeln und verbinden",
  "I already know the address": "Ich kenne die Adresse schon",
  "Connect": "Verbinden",
  "Plug the Thor in with the USB cable first": "Steck den Thor zuerst mit dem USB-Kabel an",
  "Pairing address, like 192.168.1.5:37123": "Kopplungsadresse, z. B. 192.168.1.5:37123",
  "6-digit code": "6-stelliger Code", "Pairing address": "Kopplungsadresse", "Pairing code": "Kopplungscode",
  "IP address and port, like 192.168.1.5:41234": "IP-Adresse und Port, z. B. 192.168.1.5:41234", "Address to connect": "Adresse zum Verbinden",
  "Send over Wi-Fi (no adb) …": "Per WLAN senden (ohne adb) …",
  "Send to the Thor over Wi-Fi": "Per WLAN an den Thor senden",
  "No cable and no USB debugging. Both devices must be on the same Wi-Fi. Do this:": "Kein Kabel und kein USB-Debugging nötig. Beide Geräte müssen im selben WLAN sein. So geht's:",
  "On the Thor: open the ThorBro app, go to the ThorBro tab and press “Start receiving”. It shows a 6-digit code.": "Am Thor: ThorBro-App öffnen, zum Tab „ThorBro“ gehen und „Empfang starten“ drücken. Der Thor zeigt einen 6-stelligen Code.",
  "Here: press “Find my Thor” and pick it (or type the address the Thor shows).": "Hier: „Meinen Thor suchen“ drücken und ihn auswählen (oder die Adresse eintippen, die der Thor zeigt).",
  "Type the 6-digit code, add the files and press “Send”.": "Den 6-stelligen Code eingeben, Dateien hinzufügen und „Senden“ drücken.",
  "Step 1 and 2: the Thor and its code": "Schritt 1 und 2: der Thor und sein Code",
  "Step 3: what to send": "Schritt 3: was gesendet werden soll",
  "Find my Thor": "Meinen Thor suchen", "Add files …": "Dateien hinzufügen …", "Add folder …": "Ordner hinzufügen …", "Send": "Senden",
  "Address, e.g. 192.168.1.20:41234": "Adresse, z. B. 192.168.1.20:41234", "6 digit code": "6-stelliger Code",
  "Folder on the Thor below Download (optional), e.g. switch/update": "Ordner auf dem Thor unter Download (optional), z. B. switch/update",
  "Address of the Thor": "Adresse des Thor", "Code shown on the Thor": "Code, den der Thor zeigt", "Folder on the Thor": "Ordner auf dem Thor",
  "Checking the code …": "Prüfe den Code …",
  "Looking for a Thor on the network … (a few seconds)": "Suche einen Thor im Netzwerk … (ein paar Sekunden)",
  "Found one Thor.": "Einen Thor gefunden.", "Found several, pick one.": "Mehrere gefunden, wähle einen.",
  "No Thor found. Is “Start receiving” on? You can also type the address shown on the Thor.": "Kein Thor gefunden. Ist „Empfang starten“ an? Du kannst auch die Adresse eintippen, die der Thor zeigt.",
  "Stopping after this piece …": "Stoppe nach diesem Stück …",
  "Screenshots and recordings …": "Screenshots und Aufnahmen …", "Screenshots and recordings": "Screenshots und Aufnahmen",
  "From the Thor's screenshot and screen recording folders, newest first. Tick what you want, then copy it to a folder on the PC.": "Aus den Screenshot- und Aufnahme-Ordnern des Thor, neueste zuerst. Hake an, was du willst, und kopiere es in einen Ordner auf dem PC.",
  "Looking in the screenshot and recording folders …": "Suche in den Screenshot- und Aufnahme-Ordnern …",
  "No screenshots or recordings found in the usual folders.": "Keine Screenshots oder Aufnahmen in den üblichen Ordnern gefunden.",
  "Copy to PC …": "Auf den PC kopieren …", "then move to the Thor's Trash": "danach in den Papierkorb des Thor verschieben",
  "Take screenshot": "Screenshot aufnehmen",
  "Check for newer saves when the Thor connects": "Beim Verbinden nach neueren Spielständen suchen",
  "Compare PC and Thor …": "PC und Thor vergleichen …", "Compare PC and Thor": "PC und Thor vergleichen",
  "Choose the games folder on the PC (one folder per console inside, like ES-DE's ROMs). Games count as the same when the console, the name (without region tags) and the size match. Contents are not compared.": "Wähle den Spiele-Ordner auf dem PC (darin ein Ordner pro Konsole, wie ES-DEs ROMs). Spiele gelten als gleich, wenn Konsole, Name (ohne Regions-Tags) und Größe passen. Der Inhalt wird nicht verglichen.",
  "Compare": "Vergleichen", "Games folder on the PC": "Spiele-Ordner auf dem PC", "Games folder on the Thor": "Spiele-Ordner auf dem Thor",
  "Copy missing to the Thor": "Fehlendes auf den Thor kopieren", "Copy missing to the PC": "Fehlendes auf den PC kopieren",
  "Choose the games folder on the PC first.": "Wähle zuerst den Spiele-Ordner auf dem PC.",
  "Comparing … (reading both folders)": "Vergleiche … (lese beide Ordner)",
  "Both sides have the same games.": "Beide Seiten haben dieselben Spiele.",
  "Which device?": "Welches Gerät?", "More than one Android device is attached. ThorBro remembers your choice.": "Es ist mehr als ein Android-Gerät angeschlossen. ThorBro merkt sich deine Wahl.",
  "Choose automatically": "Automatisch wählen",
  "More than one Android device is attached. Click the pill at the top right to choose the Thor.": "Es ist mehr als ein Android-Gerät angeschlossen. Klick oben rechts auf die Anzeige, um den Thor zu wählen.",
  "Choose a device": "Gerät wählen", "Allow the device": "Gerät erlauben", "Restart adb": "adb neu starten",
  "Stops and starts the adb server. Helps when a device hangs on authorizing or another adb is running.": "Stoppt und startet den adb-Server neu. Hilft, wenn ein Gerät bei \"authorizing\" hängt oder ein anderes adb läuft.",
  "The device is still authorizing. Wait a few seconds, or choose \"Restart adb\" below.": "Das Gerät wird noch autorisiert. Ein paar Sekunden warten oder unten \"adb neu starten\" wählen.",
  "Device is authorizing… If this stays, click here and choose \"Restart adb\".": "Gerät wird autorisiert … Bleibt das so, hier klicken und \"adb neu starten\" wählen.",
  "Device was stuck while authorizing, adb was restarted. Wait a moment or click to restart adb again.": "Gerät hing beim Autorisieren, adb wurde neu gestartet. Kurz warten oder hier klicken, um adb nochmal neu zu starten.",
  "Switch between your Android devices (Thor, phone …). ThorBro remembers your choice.": "Wechsle zwischen deinen Android-Geräten (Thor, Handy …). ThorBro merkt sich deine Wahl.",
  "Look at that device's screen and tap \"Allow\" on the USB debugging prompt (tick \"Always allow\"). Then click here again.": "Schau auf den Bildschirm des Geräts und tippe bei der USB-Debugging-Abfrage auf \"Zulassen\" (\"Immer zulassen\" anhaken). Dann hier nochmal klicken.",
  "Allow USB debugging on the device: tap \"Allow\" in the prompt on its screen": "USB-Debugging am Gerät erlauben: tippe in der Abfrage auf dem Bildschirm auf \"Zulassen\"",
  "Device is offline. Unplug the cable and plug it in again.": "Gerät ist offline. Kabel abziehen und wieder einstecken.",
  "Properties": "Eigenschaften",
  "Path": "Pfad",
  "Type": "Typ",
  "Folder": "Ordner",
  "File": "Datei",
  "Contains": "Enthält",
  "Modified": "Geändert",
  "Owner": "Besitzer",
  "Permissions": "Rechte",
  "Storage": "Speicher",
  "Free space": "Freier Platz",
  "Items": "Elemente",
  "In": "In",
  "Copy path": "Pfad kopieren",
  "Path copied": "Pfad kopiert",
  "Internal storage": "Interner Speicher",
  "calculating …": "wird berechnet …",
  "unknown": "unbekannt",
  "Select a file or folder first": "Wähle zuerst eine Datei oder einen Ordner",
  "Emulators": "Emulatoren",
  "Show": "Anzeigen",
  "Show or hide the list": "Liste ein- oder ausblenden",
  "installed": "installiert",
  "missing": "fehlt",
  "version unknown": "Version unbekannt",
  "no saves found yet": "noch keine Spielstände gefunden",
  "History": "Verlauf",
  "The last moves and copies, with Undo": "Die letzten Verschiebungen und Kopien, mit Rückgängig",
  "Move history": "Verschiebe-Verlauf",
  "Moves and copies on the Thor, shared with the ThorBro app. Undo puts moved files back (nothing is overwritten) and sends copies to the Trash.": "Verschiebungen und Kopien auf dem Thor, gemeinsam mit der ThorBro-App. Rückgängig legt verschobene Dateien zurück (nichts wird überschrieben) und schickt Kopien in den Papierkorb.",
  "No moves or copies yet.": "Noch keine Verschiebungen oder Kopien.",
  "Undo": "Rückgängig",
  "Undo this?": "Das rückgängig machen?",
  "Nothing could be undone": "Nichts konnte rückgängig gemacht werden",
  "Watch for new games": "Auf neue Spiele achten",
  "While the Thor is connected, look at the scan folder every few minutes and tell you when new games are there. Nothing moves by itself.": "Solange der Thor verbunden ist, schaut ThorBro alle paar Minuten in den Scan-Ordner und meldet neue Spiele. Es wird nichts von allein verschoben.",
  "Sort now": "Jetzt sortieren",
  "Set as default scan folder": "Als Standard-Scan-Ordner festlegen",
  "Open Files here at start": "Dateien beim Start hier öffnen",
  "Don't open Files here at start": "Dateien beim Start nicht hier öffnen",
  "Files now opens in the default scan folder at start": "Dateien öffnet beim Start jetzt im Standard-Scan-Ordner",
  "Files opens in the last folder at start again": "Dateien öffnet beim Start wieder im zuletzt offenen Ordner",
  "Pictures …": "Bilder …",
  "Picture size and when titles show": "Bildgröße und wann Titel angezeigt werden",
  "Pictures": "Bilder",
  "Picture size": "Bildgröße",
  "Show titles": "Titel anzeigen",
  "Always": "Immer",
  "On hover or focus": "Bei Hover oder Fokus",
  "Never": "Nie",
  "Applies to the Files grid, the covers on Saves and the screenshot gallery. A hidden title stays in the tooltip.": "Gilt für das Dateiraster, die Cover bei Spielständen und die Screenshot-Galerie. Ein ausgeblendeter Titel bleibt im Tooltip.",
  "How it works": "So funktioniert's",
  "How it works (F1)": "So funktioniert's (F1)",
  "What it does": "Was es macht",
  "The most common actions": "Die häufigsten Aktionen",
  "If something goes wrong": "Wenn etwas schiefgeht",
  "Show a tip the first time I open a tab": "Beim ersten Öffnen eines Tabs einen Tipp zeigen",
  "Open the guide": "Anleitung öffnen",
  "Got it": "Verstanden",
  "How it works: Start": "So funktioniert's: Start",
  "How it works: Files": "So funktioniert's: Dateien",
  "How it works: Saves": "So funktioniert's: Spielstände",
  "How it works: Stream": "So funktioniert's: Stream",
  "How it works: Log": "So funktioniert's: Log",
  "How it works: Settings": "So funktioniert's: Einstellungen",
  "Shows your Thor at a glance: battery, storage and temperature, plus your games sorted by console.": "Zeigt deinen Thor auf einen Blick: Akku, Speicher und Temperatur, dazu deine Spiele nach Konsole sortiert.",
  "Drop games, updates or DLC anywhere in the window and ThorBro puts them in the right folder.": "Zieh Spiele, Updates oder DLC irgendwo ins Fenster, ThorBro legt sie im richtigen Ordner ab.",
  "Click a cover to open its console folder in Files.": "Klick auf ein Cover öffnet den Konsolenordner unter Dateien.",
  "Pinned folders give you one-click access to places you use often.": "Angepinnte Ordner öffnen Orte, die du oft brauchst, mit einem Klick.",
  "Nothing shows? Check that the Thor is plugged in and USB debugging is on, or use it over Wi-Fi.": "Nichts zu sehen? Prüfe, ob der Thor angesteckt und USB-Debugging an ist, oder nutze ihn über WLAN.",
  "No covers? Press Fetch game art once, it copies them from your launcher.": "Keine Cover? Drück einmal „Game-Art holen“, das kopiert sie aus deinem Launcher.",
  "A file manager for the Thor's internal storage and SD card. Nothing is deleted for good: removed files go to the Trash.": "Ein Dateimanager für den internen Speicher und die SD-Karte des Thor. Nichts wird endgültig gelöscht: Entferntes landet im Papierkorb.",
  "Drag files in from your PC, or into the File pool and press Copy to PC.": "Zieh Dateien vom PC herein, oder in die Dateisammlung und drück „Auf den PC kopieren“.",
  "Scan Download sorts finished downloads into the console folders. Ctrl+Z puts a move back.": "„Download scannen“ sortiert fertige Downloads in die Konsolenordner. Strg+Z macht ein Verschieben rückgängig.",
  "Pin a folder you use often, or filter the open folder with Ctrl+F.": "Pinne einen oft genutzten Ordner oder filtere den offenen Ordner mit Strg+F.",
  "A move went wrong? Press Ctrl+Z right away, or restore from the Trash.": "Verschieben schiefgegangen? Drück sofort Strg+Z oder stell es aus dem Papierkorb wieder her.",
  "Games land in the wrong folder? Use Scan Download and change the suggested console before you confirm.": "Spiele im falschen Ordner? Nutze „Download scannen“ und ändere die vorgeschlagene Konsole vor dem Bestätigen.",
  "Moves game saves between the PC and the Thor. Every copy makes a backup first.": "Verschiebt Spielstände zwischen PC und Thor. Vor jedem Kopieren wird ein Backup gemacht.",
  "Add a game save: search the game, pick the emulator, check the folder.": "Spielstand hinzufügen: Spiel suchen, Emulator wählen, Ordner prüfen.",
  "Each game shows which side is newer; Continue on PC or Continue on Thor copies it.": "Jedes Spiel zeigt, welche Seite neuer ist; „Am PC weiterspielen“ oder „Am Thor weiterspielen“ kopiert ihn.",
  "Sync all checks every save in one go.": "„Alle abgleichen“ prüft alle Spielstände auf einmal.",
  "Emulator not found? Open it once on the Thor so it creates its save folder, then add the save again.": "Emulator nicht gefunden? Öffne ihn einmal auf dem Thor, damit er seinen Spielstand-Ordner anlegt, und füge den Spielstand dann nochmal hinzu.",
  "Copied the wrong way? Open the game's backups and restore the older copy.": "In die falsche Richtung kopiert? Öffne die Backups des Spiels und stell die ältere Kopie wieder her.",
  "Mirrors the Thor's screens on your PC, or plays PC games on the Thor through Sunshine and Moonlight.": "Spiegelt die Bildschirme des Thor auf deinen PC oder spielt PC-Spiele über Sunshine und Moonlight auf dem Thor.",
  "Mirror Thor screens: pick both screens, top or bottom and press the tile.": "Thor-Bildschirme spiegeln: Beide, oben oder unten wählen und die Kachel drücken.",
  "Stream PC games: pair Moonlight once, then press Play on Thor.": "PC-Spiele streamen: Moonlight einmal koppeln, dann „Auf dem Thor spielen“ drücken.",
  "Forward keyboard, controller or mouse to the Thor while mirroring.": "Tastatur, Controller oder Maus beim Spiegeln an den Thor weiterleiten.",
  "No picture? Check that scrcpy is installed (Start shows a setup card if not).": "Kein Bild? Prüfe, ob scrcpy installiert ist (Start zeigt sonst eine Einrichtungskarte).",
  "Pairing fails? Open the Help page of this tab for the step by step fix.": "Koppeln klappt nicht? Öffne die Hilfeseite dieses Tabs für die Schritt-für-Schritt-Lösung.",
  "The Thor's system log (adb logcat) and ThorBro's own logs, for bug reports.": "Das Systemlog des Thor (adb logcat) und die eigenen Logs von ThorBro, für Fehlerberichte.",
  "Start an app on the Thor first, then pick it to see only its lines.": "Starte zuerst eine App auf dem Thor und wähle sie dann, um nur ihre Zeilen zu sehen.",
  "Filter lines with the box and set the lowest level.": "Filtere Zeilen mit dem Feld und stell die niedrigste Stufe ein.",
  "Save log to PC writes what you see into a file you can attach to an issue.": "„Log auf dem PC speichern“ schreibt, was du siehst, in eine Datei für dein Issue.",
  "Empty? Press Start and check that the Thor is connected.": "Leer? Drück Start und prüfe, ob der Thor verbunden ist.",
  "Too much noise? Pick the app and raise the level to Warning.": "Zu viel Rauschen? Wähle die App und setz die Stufe auf Warning.",
  "Every option in one place: language, theme, device, library, saves and backup.": "Alle Optionen an einem Ort: Sprache, Farbschema, Gerät, Bibliothek, Spielstände und Sicherung.",
  "Pick language and theme under Appearance, they change at once.": "Sprache und Farbschema wählst du unter „Aussehen“, sie gelten sofort.",
  "Device: use the Thor over Wi-Fi or choose between several devices.": "Gerät: Thor über WLAN nutzen oder zwischen mehreren Geräten wählen.",
  "Backup: back up or restore your setup, or copy debug info for a bug report.": "Sicherung: Setup sichern oder wiederherstellen, oder Debug-Infos für einen Fehlerbericht kopieren.",
  "Wrong device used? Choose it under Device.": "Falsches Gerät? Wähle es unter „Gerät“.",
  "Something odd? Copy debug info under Backup and attach it to an issue.": "Etwas komisch? Kopiere unter „Sicherung“ die Debug-Infos und hänge sie an ein Issue.",
  "Settings": "Einstellungen",
  "Appearance": "Aussehen",
  "Device": "Gerät",
  "Library": "Bibliothek",
  "Notifications": "Benachrichtigungen",
  "Backup": "Sicherung",
  "About": "Info",
  "Language": "Sprache",
  "Theme": "Farbschema",
  "Colors": "Farben",
  "Reset section": "Bereich zurücksetzen",
  "Language auto, theme Forest": "Sprache automatisch, Farbschema Forest",
  "Connection": "Verbindung",
  "Several devices": "Mehrere Geräte",
  "Choose device …": "Gerät wählen …",
  "Choose which Android device ThorBro uses": "Wähle, welches Android-Gerät ThorBro nutzt",
  "adb and scrcpy are found automatically. If one is missing, the setup card on Start offers to download it.": "adb und scrcpy werden automatisch gefunden. Fehlt eines, bietet die Einrichtungskarte auf Start den Download an.",
  "Games folder": "Spieleordner",
  "Set games folder …": "Spieleordner festlegen …",
  "Choose the folder that holds your games on the Thor": "Wähle den Ordner mit deinen Spielen auf dem Thor",
  "Hide empty systems and the pinned folders are in Files.": "Leere Systeme ausblenden und angepinnte Ordner findest du unter Dateien.",
  "No notification options yet.": "Noch keine Benachrichtigungs-Optionen.",
  "Setup backup": "Setup-Sicherung",
  "Bug report": "Fehlerbericht",
  "New releases show as a hint on Start. Licenses of the bundled parts are in THIRD-PARTY-NOTICES.txt next to the app.": "Neue Versionen erscheinen als Hinweis auf Start. Die Lizenzen der enthaltenen Teile stehen in THIRD-PARTY-NOTICES.txt neben der App.",
  "Layout …": "Layout …",
  "Layout": "Layout",
  "Density": "Dichte",
  "Compact": "Kompakt",
  "Normal": "Normal",
  "Roomy": "Luftig",
  "Tile size (Files grid)": "Kachelgröße (Raster in Dateien)",
  "Small": "Klein",
  "Medium": "Mittel",
  "Large": "Groß",
  "Show these tabs": "Diese Tabs anzeigen",
  "Show these cards on Start": "Diese Karten auf Start anzeigen",
  "Thor status": "Thor-Status",
  "Drop files hint": "Hinweis zum Ablegen",
  "Pinned folders": "Angepinnte Ordner",
  "Games by console": "Spiele nach Konsole",
  "Start and Files are always shown. Changes apply at once.": "Start und Dateien sind immer sichtbar. Änderungen gelten sofort.",
  "Reset": "Zurücksetzen",
  "Done": "Fertig",
  "Density, tile size, which tabs and Start cards show": "Dichte, Kachelgröße, welche Tabs und Start-Karten angezeigt werden",
};

/** Texts with numbers or names: [pattern, replacement]. `$1` … refer to the captures. */
const DE_PATTERNS = [
  [/^Properties: (\d+) items$/, (m) => `Eigenschaften: ${m[1]} Elemente`],
  [/^(\d+) files?, (\d+) folders?$/, (m) => `${m[1]} ${m[1] === "1" ? "Datei" : "Dateien"}, ${m[2]} ${m[2] === "1" ? "Ordner" : "Ordner"}`],
  [/^SD card \((.+)\)$/, (m) => `SD-Karte (${m[1]})`],
  [/^(\d+) of (\d+) installed$/, (m) => `${m[1]} von ${m[2]} installiert`],
  [/^Not installed\. Only needed for (.+)\.$/, (m) => `Nicht installiert. Nur nötig für ${m[1]}.`],
  [/^(Moved|Copied) (\d+) files? or folders?$/, (m) => `${m[1] === "Moved" ? "Verschoben" : "Kopiert"}: ${m[2]} ${m[2] === "1" ? "Datei oder Ordner" : "Dateien oder Ordner"}`],
  [/^(\d+) new games? in (.+)\. Sort them now\?$/, (m) => `${m[1]} ${m[1] === "1" ? "neues Spiel" : "neue Spiele"} in ${m[2]}. Jetzt sortieren?`],
  [/^(\d+) new games? in (.+)$/, (m) => `${m[1]} ${m[1] === "1" ? "neues Spiel" : "neue Spiele"} in ${m[2]}`],
  [/^(.+) is now the default scan folder$/, (m) => `${m[1]} ist jetzt der Standard-Scan-Ordner`],
  [/^Game art: (\d+) new, (\d+) of (\d+) games have a cover$/, (m) => `Game-Art: ${m[1]} neu, ${m[2]} von ${m[3]} Spielen haben ein Cover`],
  [/^(\d+) items?\.$/, (m) => `${m[1]} ${m[1] === "1" ? "Eintrag" : "Einträge"}.`],
  [/^(\d+) items? selected$/, (m) => `${m[1]} ausgewählt`], [/^(\d+) selected$/, (m) => `${m[1]} ausgewählt`],
  [/^(\d+) items?$/, (m) => `${m[1]} ${m[1] === "1" ? "Eintrag" : "Einträge"}`],
  [/^(.+) · (USB|Wi-Fi) · (.+?)( · in use)?( · (?:unauthorized|offline))?$/, (m) => `${m[1]} · ${m[2] === "Wi-Fi" ? "WLAN" : "USB"} · ${m[3]}${m[4] ? " · in Benutzung" : ""}${m[5] ? m[5].replace("unauthorized", "nicht erlaubt") : ""}`],
  [/^Connected: (.+) · (\d+) devices$/, (m) => `Verbunden: ${m[1]} · ${m[2]} Geräte`],
  [/^Take screenshot: screen (\d+)$/, (m) => `Screenshot aufnehmen: Bildschirm ${m[1]}`],
  [/^Saved (.+) on the Thor\.$/, (m) => `${m[1]} auf dem Thor gespeichert.`],
  [/^File (\d+) of (\d+): (.+) \((.+) of (.+)\)$/, (m) => `Datei ${m[1]} von ${m[2]}: ${m[3]} (${m[4]} von ${m[5]})`],
  [/^Sent (\d+) files? \((.+)\) to the Download folder on the Thor\.( Kept both: (.+)\.)?$/, (m) => `${m[1]} ${m[1] === "1" ? "Datei" : "Dateien"} (${m[2]}) in den Download-Ordner auf dem Thor gesendet.${m[4] ? ` Beide behalten: ${m[4]}.` : ""}`],
  [/^Stopped\. (\d+) files? arrived before that\.$/, (m) => `Gestoppt. Vorher ${m[1] === "1" ? "kam 1 Datei" : `kamen ${m[1]} Dateien`} an.`],
  [/^Wrong code\. Look at the 6 digit code on the Thor\.$/, () => "Falscher Code. Schau auf den 6-stelligen Code am Thor."],
  [/^Couldn't reach the Thor\. Is “Start receiving” on, and are both on the same Wi-Fi\?$/, () => "Der Thor ist nicht erreichbar. Ist „Empfang starten“ an und sind beide im selben WLAN?"],
  [/^Too many wrong codes\. Press Stop and Start receiving on the Thor for a new code\.$/, () => "Zu viele falsche Codes. Drück am Thor auf Stopp und dann auf „Empfang starten“ für einen neuen Code."],
  [/^The Thor only accepts devices on the same Wi-Fi network\.$/, () => "Der Thor akzeptiert nur Geräte im selben WLAN."],
  [/^The Thor doesn't have enough free space\.$/, () => "Auf dem Thor ist nicht genug Platz frei."],
  [/^That isn't a ThorBro Thor.*$/, () => "Das ist kein Thor mit ThorBro-App."],
  [/^There is nothing to send\.$/, () => "Es gibt nichts zu senden."],
  [/^Type the address like 192\.168\.1\.20:41234, as shown on the Thor\.$/, () => "Gib die Adresse so ein wie auf dem Thor angezeigt, z. B. 192.168.1.20:41234."],
  [/^Copy (\d+) games? to the (Thor|PC) \((.+)\)$/, (m) => `${m[1]} ${m[1] === "1" ? "Spiel" : "Spiele"} auf den ${m[2]} kopieren (${m[3]})`],
  [/^(\d+) games? queued\. Watch the progress at the bottom of Files\.$/, (m) => `${m[1]} ${m[1] === "1" ? "Spiel" : "Spiele"} eingereiht. Den Fortschritt siehst du unten bei Dateien.`],
  [/^(\d+) with another size on each side\. Open a console to see the games\.$/, (m) => `${m[1]} mit unterschiedlicher Größe auf beiden Seiten. Öffne eine Konsole, um die Spiele zu sehen.`],
  [/^Open a console to see the games\.$/, () => "Öffne eine Konsole, um die Spiele zu sehen."],
  [/^(.+): (\d+) only on the PC · (\d+) only on the Thor · (\d+) on both( · (\d+) differ)?$/, (m) => `${m[1]}: ${m[2]} nur auf dem PC · ${m[3]} nur auf dem Thor · ${m[4]} auf beiden${m[6] ? ` · ${m[6]} abweichend` : ""}`],
  [/^(\d+) folders? not counted in the sizes$/, (m) => `${m[1]} ${m[1] === "1" ? "Ordner" : "Ordner"} nicht in den Größen enthalten`],
  [/^(.+) free on the Thor$/, (m) => `${m[1]} auf dem Thor frei`],
  [/^(\d+) games? newer on the Thor.*$/, (m) => m[0].replace(/(\d+) games? newer on the Thor/, "$1 Spiel(e) neuer auf dem Thor").replace(/(\d+) games? newer on the PC/, "$1 Spiel(e) neuer auf dem PC").replace(/(\d+) differs? with the same age/, "$1 unterschiedlich bei gleichem Alter")],
  [/^SD card \((.+)\)$/, (m) => `SD-Karte (${m[1]})`],
  [/^ThorBro \(Thor app\)$/, () => "ThorBro (Thor-App)"],
  [/^Ctrl \+ (.+)$/, (m) => `Strg + ${m[1]}`],
  [/^My CPU is at (\d+) %\. Give me a minute\.$/, (m) => `Meine CPU steht bei ${m[1]} %. Gib mir eine Minute.`],
  [/^I'm at (\d+) °C\. Give me a minute to cool down\.$/, (m) => `Ich habe ${m[1]} °C. Gib mir eine Minute zum Abkühlen.`],
  [/^Only (\d+) % battery left\. Plug me in now\.$/, (m) => `Nur noch ${m[1]} % Akku. Steck mich jetzt an.`],
  [/^Battery is at (\d+) %\. Plug me in soon\.$/, (m) => `Der Akku steht bei ${m[1]} %. Steck mich bald an.`],
  [/^Internal storage is (\d+) % full\. Move some games to the SD card\?$/, (m) => `Der interne Speicher ist zu ${m[1]} % voll. Spiele auf die SD-Karte verschieben?`],
  [/^Internal storage is (\d+) % full\. Clean out some games\?$/, (m) => `Der interne Speicher ist zu ${m[1]} % voll. Ein paar Spiele ausmisten?`],
  [/^Connected: (.+)$/, (m) => `Verbunden: ${m[1]}`],
  [/^Live · (\d+) lines$/, (m) => `Live · ${m[1]} Zeilen`],
  [/^each block is about (.+) GB$/, (m) => `jeder Block entspricht etwa ${m[1]} GB`],
  [/^RAM (\d+) %$/, (m) => `RAM ${m[1]} %`],

  // ---- messages built from names and numbers (toasts)
  [/^(\d+) items?$/, (m) => `${m[1]} ${m[1] === "1" ? "Element" : "Elemente"}`],
  [/^(.+) moved to the Trash$/, (m) => `${m[1].replace(/^(\d+) items$/, "$1 Elemente")} in den Papierkorb verschoben`],
  [/^(.+) deleted$/, (m) => `${m[1].replace(/^(\d+) items$/, "$1 Elemente")} gelöscht`],
  [/^(1 item|\d+ items) deleted for good$/, (m) => `${m[1].replace(" items", " Elemente").replace("1 item", "1 Element")} endgültig gelöscht`],
  [/^(1 item|\d+ items) restored$/, (m) => `${m[1].replace(" items", " Elemente").replace("1 item", "1 Element")} wiederhergestellt`],
  [/^(Cut|Copied) (.+) – paste with Ctrl\+V$/, (m) => `${m[1] === "Cut" ? "Ausgeschnitten" : "Kopiert"}: ${m[2].replace(/^(\d+) items$/, "$1 Elemente")} – mit Strg+V einfügen`],
  [/^Couldn't undo: (.+)$/, (m) => `Rückgängig machen fehlgeschlagen: ${m[1]}`],
  [/^Couldn't move: (.+)$/, (m) => `Verschieben fehlgeschlagen: ${m[1]}`],
  [/^Couldn't delete: (.+)$/, (m) => `Löschen fehlgeschlagen: ${m[1]}`],
  [/^Couldn't rename (.+?): (.+)$/, (m) => `${m[1]} konnte nicht umbenannt werden: ${m[2]}`],
  [/^Couldn't create (.+?): (.+)$/, (m) => `${m[1]} konnte nicht angelegt werden: ${m[2]}`],
  [/^Couldn't read the Trash: (.+)$/, (m) => `Der Papierkorb konnte nicht gelesen werden: ${m[1]}`],
  [/^Couldn't scan (.+?): (.+)$/, (m) => `${m[1]} konnte nicht gescannt werden: ${m[2]}`],
  [/^Search failed: (.+)$/, (m) => `Suche fehlgeschlagen: ${m[1]}`],
  [/^Games folder added: (.+)$/, (m) => `Spieleordner hinzugefügt: ${m[1]}`],
  [/^(.+) restored to (.+)$/, (m) => `${m[1]} wiederhergestellt nach ${m[2]}`],
  [/^(.+) has no sub folders$/, (m) => `${m[1]} hat keine Unterordner`],
  [/^(\d+) (?:console folder|console folders) ready in (.+)$/, (m) => `${m[1]} ${m[1] === "1" ? "Konsolenordner" : "Konsolenordner"} bereit in ${m[2]}`],
  [/^Copying media \((\d+) folders?\) – see the progress bar$/, (m) => `Kopiere Medien (${m[1]} ${m[1] === "1" ? "Ordner" : "Ordner"}) – siehe Fortschrittsbalken`],
  [/^Added (1 item|\d+ items) to the file pool – nothing on the Thor changed$/, (m) => `${m[1].replace(" items", " Elemente").replace("1 item", "1 Element")} zur Dateisammlung hinzugefügt – auf dem Thor wurde nichts verändert`],
  [/^That's already in the file pool$/, () => "Das ist schon in der Dateisammlung"], [/^Those are already in the file pool$/, () => "Die sind schon in der Dateisammlung"],
  [/^Moved (1 file|\d+ files)( \(Ctrl\+Z puts them back\))?$/, (m) => `${m[1].replace(" files", " Dateien").replace("1 file", "1 Datei")} verschoben${m[2] ? " (Strg+Z holt sie zurück)" : ""}`],
  [/^Scanning (.+) …$/, (m) => `Scanne ${m[1]} …`],
  [/^The sidebar now scans (.+)$/, (m) => `Die Seitenleiste scannt jetzt ${m[1]}`],
  [/^(\d+) lines saved to (.+)$/, (m) => `${m[1]} Zeilen gespeichert in ${m[2]}`],
  [/^Connected over Wi-Fi: (.+)$/, (m) => `Über WLAN verbunden: ${m[1]}`],
  [/^(\d+) games? added\. Use "Send to Thor app" to update the app's list\.$/, (m) => `${m[1]} ${m[1] === "1" ? "Spiel" : "Spiele"} hinzugefügt. Nutze „An die Thor-App senden“, um die Liste der App zu aktualisieren.`],
  [/^“(.+)” is set up$/, (m) => `„${m[1]}“ ist eingerichtet`],
  [/^“(.+)”: save imported 🎮$/, (m) => `„${m[1]}“: Spielstand importiert 🎮`],
  [/^“(.+)” \((.+)\) is in your saves$/, (m) => `„${m[1]}“ (${m[2]}) ist in deinen Spielständen`],
  [/^Thor folder of “(.+)” changed$/, (m) => `Thor-Ordner von „${m[1]}“ geändert`],
  [/^“(.+)” was not found on the Thor\. Unpin it or check the folder\.$/, (m) => `„${m[1]}“ wurde auf dem Thor nicht gefunden. Löse den Pin oder prüfe den Ordner.`],
  [/^Already in sync – you can play on the (PC|Thor) right away$/, (m) => `Schon abgeglichen – du kannst sofort auf dem ${m[1]} spielen`],
  [/^Done! Have fun on the (PC|Thor) 🎮$/, (m) => `Fertig! Viel Spaß auf dem ${m[1]} 🎮`],
  [/^Couldn't detect the screens: (.+)$/, (m) => `Die Bildschirme konnten nicht erkannt werden: ${m[1]}`],

  [/^(\d+) games?$/, (m) => `${m[1]} ${m[1] === "1" ? "Spiel" : "Spiele"}`],
  [/^(\d+) files? moved to the Trash$/, (m) => `${m[1]} ${m[1] === "1" ? "Datei" : "Dateien"} in den Papierkorb verschoben`],
  [/^(\d+) saves?$/, (m) => `${m[1]} ${m[1] === "1" ? "Spielstand" : "Spielstände"}`],
  [/^Show all (\d+)$/, (m) => `Alle ${m[1]} anzeigen`], [/^Show fewer$/, () => "Weniger anzeigen"],
  [/^Copy (\d+) saves?$/, (m) => `${m[1]} ${m[1] === "1" ? "Spielstand" : "Spielstände"} kopieren`],
  [/^(\d+) saves? (?:will be copied)\. Each old save is backed up first and checked afterwards\.$/, (m) => `${m[1]} ${m[1] === "1" ? "Spielstand wird" : "Spielstände werden"} kopiert. Jeder alte Stand wird vorher gesichert und hinterher geprüft.`],
  [/^(\d+) of (\d+) saves copied\.(.*)$/, (m) => `${m[1]} von ${m[2]} Spielständen kopiert.${m[3].replace(" Have fun! 🎮", " Viel Spaß! 🎮").replace(" Some failed, see above.", " Einiges ist fehlgeschlagen, siehe oben.")}`],
  [/^Copying (.+) …$/, (m) => `Kopiere ${m[1]} …`],
  [/^(\d+) ticked, (.+)$/, (m) => `${m[1]} angehakt, ${m[2]}`],
  [/^(.+) to copy$/, (m) => `${m[1]} zu kopieren`],
  [/^(\d+) new · (\d+) overwritten · (\d+) same$/, (m) => `${m[1]} neu · ${m[2]} überschrieben · ${m[3]} gleich`],
  [/^(\d+) files · (.+?)( · (\d+) already there)?$/, (m) => `${m[1]} Dateien · ${m[2]}${m[4] ? ` · ${m[4]} schon da` : ""}`],
  [/^(\d+) already there$/, (m) => `${m[1]} schon da`],
  [/^(\d+) games on the Thor\. Tick the media types to copy\.$/, (m) => `${m[1]} Spiele auf dem Thor. Hake die Medientypen zum Kopieren an.`],
  [/^Restore from (.+)$/, (m) => `Wiederherstellen aus ${m[1]}`],
  [/^Backup created: (.+)$/, (m) => `Backup erstellt: ${m[1]}`],
  [/^(\d+) files?, (.+) in total\.$/, (m) => `${m[1]} Dateien, insgesamt ${m[2]}.`],
  [/^Couldn't scan: (.+)$/, (m) => `Scan fehlgeschlagen: ${m[1]}`],
  [/^Couldn't move to the Trash: (.+)$/, (m) => `Konnte nicht in den Papierkorb verschieben: ${m[1]}`],
  [/^(.+) is out$/, (m) => `${m[1]} ist erschienen`],
  [/^Remembered: (.+)\. ThorBro connects to it by itself when no cable is plugged in\.$/, (m) => `Gemerkt: ${m[1]}. ThorBro verbindet sich selbst damit, wenn kein Kabel steckt.`],
  [/^Right now ThorBro only uses USB\.$/, () => "Im Moment nutzt ThorBro nur USB."],
  [/^last synced (.+)$/, (m) => `zuletzt abgeglichen ${m[1].replace("today", "heute").replace("yesterday", "gestern")}`],
  [/^never synced$/, () => "nie abgeglichen"],
  // ---- restore backup
  [/^Restore backup: (.+)$/, (m) => `Backup wiederherstellen: ${m[1]}`],
  [/^Restore this backup on the (PC|Thor)\?$/, (m) => `Dieses Backup auf dem ${m[1]} wiederherstellen?`],
  [/^The current save on the (PC|Thor) is backed up first, then the backup replaces it\.$/, (m) => `Der aktuelle Stand auf dem ${m[1]} wird zuerst gesichert, dann ersetzt ihn das Backup.`],
  [/^⚠ (.+) is running on the Thor and will be closed\. Save in-game first!$/, (m) => `⚠ ${m[1]} läuft auf dem Thor und wird geschlossen. Speichere vorher im Spiel!`],
  [/^Backup restored on the (PC|Thor)$/, (m) => `Backup auf dem ${m[1]} wiederhergestellt`],
  [/^(\d+) files, (.+), last changed (.+)$/, (m) => `${m[1]} ${m[1] === "1" ? "Datei" : "Dateien"}, ${m[2]}, zuletzt geändert ${m[3]}`],
];

const DE_VALUES = new Set(Object.values(DE));

/** Parts of the page that show user data: names of files, games, folders. Never translated. */
const I18N_SKIP = "#filelist, #list-sizer, .pool-list, .cover-title, .cleanup-path, .syncall-title, .card h2, .console h3, .crumb, #pathbar, .pin-name, .path, code, pre, textarea, [data-no-i18n]";
/** Tooltips and placeholders are only skipped where the whole part is user data. */
const I18N_SKIP_ATTRS = "#filelist, #list-sizer, .pool-list, [data-no-i18n]";

const I18N = {
  lang: "en",
  /** English texts seen in German mode without a translation (for finding gaps). */
  missing: new Set(),
  /** The choice: "auto", "en" or "de". */
  choice() { try { return localStorage.getItem("thorbro-lang") || "auto"; } catch { return "auto"; } },
  detect() {
    const choice = I18N.choice();
    if (choice === "de" || choice === "en") return choice;
    return String(navigator.language || "en").toLowerCase().startsWith("de") ? "de" : "en";
  },
  set(choice) { try { localStorage.setItem("thorbro-lang", choice); } catch { /* private mode */ } location.reload(); },
};

/** The German text for an English one, or null. */
function translateText(text) {
  const key = text.replace(/\s+/g, " ").trim();
  if (!key) return null;
  if (Object.prototype.hasOwnProperty.call(DE, key) && DE[key]) return DE[key];
  for (const [pattern, make] of DE_PATTERNS) {
    const m = key.match(pattern);
    if (m) return make(m);
  }
  return null;
}

/** `t("Cancel")`: the text in the current language (for strings built in code). */
function t(text) {
  return I18N.lang === "de" ? translateText(text) || text : text;
}

const I18N_ATTRS = ["title", "placeholder", "aria-label"];

/** Translates the text nodes and attributes below `root` (and `root` itself). */
function translateTree(root) {
  if (I18N.lang !== "de" || !root) return;
  const skipped = (node) => {
    const element = node.nodeType === 1 ? node : node.parentElement;
    return !element || !!element.closest(I18N_SKIP) || /^(SCRIPT|STYLE)$/.test(element.tagName);
  };
  const translateAttrs = (element) => {
    for (const name of I18N_ATTRS) {
      const value = element.getAttribute && element.getAttribute(name);
      if (!value) continue;
      const german = translateText(value);
      if (german && german !== value) element.setAttribute(name, german);
    }
  };
  if (root.nodeType === 3) {
    if (!skipped(root)) translateNode(root);
    return;
  }
  if (root.nodeType !== 1) return;
  if (!root.closest(I18N_SKIP_ATTRS)) translateAttrs(root);
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (node.nodeType === 3) { if (!skipped(node)) translateNode(node); }
    else if (!node.closest(I18N_SKIP_ATTRS)) translateAttrs(node);
  }
}

function translateNode(node) {
  const text = node.nodeValue;
  const german = translateText(text);
  if (german) {
    // Keep the spaces around the text, they matter next to inline elements.
    const lead = text.match(/^\s*/)[0], trail = text.match(/\s*$/)[0];
    const next = lead + german + trail;
    if (next !== text) node.nodeValue = next;
  } else if (/[A-Za-z]{3}/.test(text) && I18N.missing.size < 500 && !DE_VALUES.has(text.replace(/\s+/g, " ").trim())) {
    I18N.missing.add(text.replace(/\s+/g, " ").trim());
  }
}

function startI18n() {
  I18N.lang = I18N.detect();
  document.documentElement.lang = I18N.lang;
  const select = document.querySelector("#lang-select");
  if (select) {
    select.value = I18N.choice();
    select.onchange = () => I18N.set(select.value);
  }
  if (I18N.lang !== "de") return;
  translateTree(document.body);
  document.title = translateText(document.title) || document.title;
  let queued = false;
  const pending = new Set();
  const flush = () => { queued = false; const nodes = [...pending]; pending.clear(); nodes.forEach((n) => translateTree(n)); };
  new MutationObserver((records) => {
    for (const record of records) {
      if (record.type === "childList") record.addedNodes.forEach((n) => pending.add(n));
      else if (record.type === "characterData") pending.add(record.target);
      else if (record.type === "attributes") pending.add(record.target);
    }
    if (!queued) { queued = true; queueMicrotask(flush); }
  }).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: I18N_ATTRS });
}

startI18n();

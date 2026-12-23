# Bauplan

## Was es ist
ThorBro ist die Desktop-App für den AYN Thor (Windows, Linux, macOS experimentell; Rust + Tauri 2, Verbindung per USB über adb). Sie verwaltet Dateien und Spiele auf dem Thor, gleicht Spielstände mit dem PC ab und spiegelt oder streamt Bildschirme. Das Gegenstück auf dem Gerät ist ThorBro for Android (Repo catzeyea/ThorBroAndroid); beide tauschen Stream-Profil, Save-Backups und Setup-Backup aus.

## Für wen
Für Besitzer eines AYN Thor, die Spiele, Spielstände und Streaming bequem vom PC aus steuern wollen, ohne etwas auf dem Thor einzurichten außer USB-Debugging.

## Ansichten
### Start
Akku, Speicher, CPU, RAM und Temperatur des Thor mit einem Maskottchen, das reagiert. Spiele pro Konsole mit Covern, angeheftete Ordner, Karte „Emulators“ (installiert, fehlt, Versionen).

### Files
Dateimanager für internen Speicher und SD-Karte: Mehrfachauswahl, Drag & Drop, Liste oder Raster mit Bildern, Suche, Papierkorb, Eigenschaften, Verlauf mit Undo, Prüfung auf freien Platz und FAT32. Ein Spiel irgendwohin ziehen sortiert es in die richtige Bibliothek; „Scan“ sortiert einen ganzen Ordner.

### Saves
Spielstände PC ⇄ Thor mit einem Klick oder „Sync all“. Vor jedem Überschreiben entsteht ein Backup. Import, optionale Überwachung auf neuere Stände, Setup-Backup (ES-DE-Daten und Emulator-Einstellungen als Zip, mit Vorschau beim Wiederherstellen).

### Stream
Top-, Bottom- oder beide Thor-Bildschirme auf dem PC spiegeln (scrcpy, Qualität bis „Best“, Preset „Gaming“, Controller-Belegung). PC-Spiele per Sunshine/Moonlight auf den Thor streamen: ThorBro prüft die Einrichtung, koppelt und startet Spiele.

### Log
Systemlog vom Thor (logcat).

### Settings
8 Themes, Layout- und Bildoptionen, Deutsch und Englisch, Update-Hinweis mit Nightly-Option, Einrichtungskarte für adb und scrcpy. Hilfe über ? oder F1.

## Das soll man können
- Dateien auf dem Thor verwalten und aus dem Thor auf den PC ziehen
- Spiele, Updates, Mods und DLC per Drag & Drop reinziehen, automatisch erkannt und einsortiert
- Spielstände zwischen PC und Thor abgleichen und auf dem anderen Gerät weiterspielen
- Beide Thor-Bildschirme spiegeln, PC-Spiele mit wenig Verzögerung auf den Thor streamen
- adb auch ohne Kabel nutzen, Dateien per WLAN an die Thor-App senden, mehrere Geräte
- PC- und Thor-Bibliothek vergleichen, Bibliothek aufräumen
- Per Kommandozeile spiegeln und Saves synchronisieren

## So soll es aussehen
Maskottchen mit Stimmung, 8 Themes, Schrift und Layout einstellbar, Logo und Dark-Variante im Repo (docs/).

## Das soll es nicht sein
- Kein Zwang, etwas auf dem Thor zu installieren; nur USB-Debugging
- Nichts wird ohne Backup überschrieben, kein stilles Löschen
- Schutzregeln sind nur Warnungen, nie Sperren
- Kein Anspruch auf Verbindung mit AYN: reines Fan-Projekt

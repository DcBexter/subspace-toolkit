# Entwicklung

## Bauen und prüfen

Windows x64, rustup und Visual Studio Build Tools mit C++/Windows SDK erforderlich. Compiler steht in `rust-toolchain.toml`, Abhängigkeiten in `Cargo.lock`.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --bin subspace-toolkit -- -D warnings
cargo test --locked --bin subspace-toolkit
cargo build --locked --release --bin subspace-toolkit
```

EXE: `target/release/subspace-toolkit.exe`. CI-Artefakte: [Actions](https://github.com/DcBexter/subspace-toolkit/actions/workflows/ci.yml).

Vollständiges Paket inklusive Loader, privater .NET-Laufzeit und eigenem Mod:

```powershell
./scripts/prepare-loader.ps1
dotnet run --project scripts/check-mod -c Release
$env:SUBSPACE_TEST_PAYLOAD = (Resolve-Path dist/SubspaceToolkit/payload).Path
cargo test --locked --bin subspace-toolkit release_payload_installs -- --ignored
```

Letzter Test installiert nur in temporären Ordner. Keine Spielinstallation erforderlich. Payload, Versionsbindung und Quellen/Lizenzen: [Loader-Build](../scripts/LOADER.md). Erste Installation kopiert Loader-Dateien mit Fortschrittsanzeige; spätere Speichervorgänge aktualisieren kleine JSON-Konfiguration. Ein Update ersetzt nur die per SHA256 bekannte eigene Mod-DLL einer veröffentlichten Version oder der geprüften Überlappungs-Testfassung, bei geschlossenem Spiel und nach vollständiger Paketprüfung. Original bleibt als `UserData/SubspaceToolkit-<Zeitstempel>.dll.bak` erhalten. Andere abweichende Dateien werden nicht überschrieben. CI prüft auch das Upgrade aus jeder veröffentlichten Version. Beim ersten Start erzeugt MelonLoader zusätzlich spielabhängige Wrapper; das kann dauern.

## Integration

Untersuchter Build: Windows **273416**, Unity **6000.3.19f1**, IL2CPP-Metadaten **39**. Künftige Spielversionen sind nicht automatisch kompatibel.

Der Trainer lädt seinen Live-Bootstrap in den laufenden Spielprozess, auch ohne permanent installierten Loader. Mit vorhandenem MelonLoader nutzt er dessen Update-Ereignis, sonst einen Kamera-Update-Hook. Beide Wege verwenden `mod/Engine.cs` und kurzlebige JSON-Befehle. Nur „Permanent speichern“ schreibt `UserData/SubspaceToolkit.json` im Spielordner. Regler ändern Trainer-Werte und lokale Voreinstellungen. Nach Toolkit-Ende oder spätestens nach Ablauf der Drei-Sekunden-Frist gelten wieder permanente Werte, sonst Originalwerte. Kameraeigenschaften werden über benannte IL2CPP-Mitglieder angesprochen.

Kamera: Zoomlimit 300–1000, gemeinsame Geschwindigkeit 25–300 % für WASD/Randscroll und Mauspan. Mausrad-, Rotations- und Neigungsfelder bleiben unverändert. Reset entfernt eigene dauerhafte Konfiguration und Trainer-Voreinstellungen. Alte Datei-Patches lassen sich nur noch über den geprüften Wiederherstellungspfad zurücksetzen; neue Asset-Patches sind im regulären Build ausgeschlossen.

`mod/ResourceHighlight.cs` öffnet Ressourcenübersicht bei Mouseover in Anfragen/Nachschub und markiert passenden Kachelrahmen; Icon und Anzahl bleiben unverändert. Bereits sichtbare Übersicht bleibt nach Hover offen. Nur vom Mod geöffnete Übersicht wird wieder geschlossen. Der Spielbuild kann eine sichtbare Übersicht mit internem Zustand `Hidden` melden; deshalb wird zusätzlich tatsächliche Canvas-Sichtbarkeit geprüft. Im Anfragen-Bildschirm sowohl mit unabhängigem Live-Trainer als auch permanent installiert ohne Trainer bestätigt: korrekte Kacheln einschließlich Bestand 0, Entfernen des Rahmens und beide Menü-Ausgangszustände. Nachschub-Auswahl mit CI-Paket ebenfalls geprüft: Polylegierung, Hypospray und hochwertige Mahlzeit mit Bestand 0; Kachelrahmen, beide Menü-Ausgangszustände und temporäres Abschalten im Trainer bestanden.

`mod/RepeatBuild.cs` hält Platzierungsmodus bei Shift gedrückt; Spiel prüft weiterhin Kosten und Bauplatz. Zusatzmods sind standardmäßig aus, über Reiter Mods wählbar und haben unabhängige Fehlermeldungen. Flags folgen derselben Trainer-/Permanent-Trennung wie Kamera. Hook- und Metadatenprüfungen bestanden; echter Shift-Platzierungstest mit installiertem CI-Paket vom Benutzer bestätigt.

`mod/MoveBuildings.cs` erweitert den vorhandenen Bewegen-Button. Nur während `AgentInfoButtons.UpdateButtonStates` wird `AgentDefinition.IsBuildingMovable` für Gebäude freigegeben und anschließend im Finalizer wiederhergestellt. Der untersuchte native Code liest das Feld direkt; ein Getter-Hook reicht nicht. Bau-/Abbausperren und ursprüngliche Platzierungsprüfung bleiben erhalten, Ein-/Ausschalten aktualisiert auch bereits offene Panels. Keine dauerhafte Änderung an Gebäude-Definitionen oder Spieldateien. Bridge-Version 3 übernimmt eine laufende permanente Version 2; ein bereits geladener älterer Live-Host benötigt Spielneustart.

Live-Test am 24.10.2026: Wasserlieferant ohne Mod ohne Bewegen-Button, nach Aktivieren sofort mit Button; Verschiebemodus, Abbruch und tatsächliches Umsetzen auf freie Fläche bestätigt. Ungültiger Bauplatz bleibt rot. Organiksammler besitzt Bewegen bereits im Original und dient nur als Regression, nicht als Freischaltnachweis. Benutzer bestätigt anschließend Funktion. Automatisierte Prüfungen decken Wiederherstellung einschließlich verschachtelter Aufrufe, deaktivierten Mod, Nicht-Gebäude, Bau-/Abbauflags sowie getrennte Live-/Permanent-Einstellungen ab. Nicht jeder Gebäudetyp und kein vollständiger Speicher-/Ladezyklus mit versetztem Gebäude einzeln geprüft.

Überlappungskorrektur (0.1.2): `BuildingPlacer.IsGridOccupied` lehnt das alte eigene Rasterfeld ab, bevor `DeterminePlacementValidity` die vollständige Kollisionsprüfung mit Selbstausnahme erreicht. Ein Postfix gibt ausschließlich Felder frei, deren `GroundLayer.OccupantGrid` exakt die `RuntimeId` des bewegten Gebäudes enthält. Andere Belegungen, Neubau, Besatzung, deaktivierter Mod und fehlgeschlagene Abfragen behalten das Originalergebnis. Anschließende Grundriss-, Abstands- und Nebelprüfung bleibt erhalten; keine Rasterdaten werden verändert. Mod und Live-Trainer bauen; 119 isolierte Prüfungen bestehen. Bindungen zusätzlich gegen die vorhandenen IL2CPP-Wrapper geprüft; Testfassung am 24.10.2026 installiert, vom Benutzer im Spiel als funktionierend bestätigt. Eigenständiger vollständiger Gegenversuch für Rotation, Nachbarkollision und Abbruch nicht abgeschlossen; diese Live-Abdeckung wird nicht aus isolierten Tests abgeleitet.

### Architektur

- `Controller` in `main.rs` steuert Verbindung, Wiederverbindung, Einstellungen und Installationsaufträge. `Toolkit` rendert Oberfläche; Reiterzustand bleibt dort. Keine zusätzliche Datei oder Weiterleitungsschicht.
- `GameSession::apply` übergibt Kamera und Mod-Schalter gemeinsam. Status zeigt tatsächlich gemeldete Werte; Befehlsdatei allein bestätigt keine Anwendung.
- `permanent::reset` führt alte Wiederherstellung, Entfernen dauerhafter Konfiguration und Löschen lokaler Voreinstellungen zusammen. Dateisperre nach Teilabschluss bleibt sichtbar und ist wiederholbar.
- Versionsgebundene Asset-Prüfung existiert nur im Wiederherstellungspfad `legacy.rs`. Regulärer Mod bindet benannte Eigenschaften; alter Asset-Patcher und LZ4-Abhängigkeit wurden entfernt.
- EN/DE-Oberfläche trennt Kamera und Zusatzmods in zwei Reiter. Kamera-Ablesewerte stehen im Status-Tooltip; Fortschritt erscheint nur beim Speichern. Beide Reiter, Sprachwechsel, manueller Ordnerdialog und anschließende automatische Wiederverbindung wurden mit gebauter EXE visuell geprüft.

### Loader-Kompatibilität (24.10.2026)

Unveränderte MelonLoader-Versionen 0.7.3 und 0.7.4-ci.2630 stürzten ohne Mods ab. Der IL2CPP-Fallback setzte einen Hook mitten in eine Funktion. Neun Zeilen aus [Il2CppInterop PR #291](https://github.com/BepInEx/Il2CppInterop/pull/291) wurden auf die exakt verwendete Version zurückportiert. Mit korrigierter Loader-Bibliothek erreicht das Spiel Hauptmenü und Spielszene. Der Fix betrifft keine Spiel-Assets, ist aber noch nicht upstream freigegeben. Paket enthält vollständige geänderte Quellen, Patch und Lizenzen; Paketbau steht in `scripts/prepare-loader.ps1`. Er übernimmt die per Prüfsumme fixierte, im Spiel getestete Interop-DLL samt zugehörigen Quellen aus Release 0.1.0 unverändert, damit Updates keinen Loader-Dateikonflikt auslösen. Separater Quellen-Build steht in `scripts/LOADER.md`. Diagnose-Nachweise liegen lokal unter `analysis/loader-upstream/`.

Bisherige Datei-Patches sind lokal vollständig zurückgesetzt. Live bestätigt: Originalwerte ohne Toolkit, automatische Verbindung mit 1000/300 %, explizites permanentes Speichern, temporäres Überschreiben mit 600/50 % ohne Änderung der permanenten Datei, Rückkehr zu 1000/300 % nach Toolkit-Ende. Zusätzlich bestanden: Neustart ohne Toolkit mit gespeicherten 1000/300 %, Reset auf 300/100 % einschließlich Entfernen der Konfiguration sowie automatische Wiederverbindung. Mod-Status und unabhängiges Lesen der tatsächlichen Kamera-Felder stimmen überein.

Ein vorübergehend verweigerter Dateizugriff darf die Kamera nicht dauerhaft sperren. Nach Korrektur mit absichtlicher Statusdatei-Sperre geprüft: 1,2 Sekunden Konflikt sowie 12 Sekunden mit Trainer-Timeout. Nach Freigabe verschwanden Fehler ohne Neustart, Trainer verband sich selbst und setzte seine temporären 50 % wieder durch. Permanente Datei blieb unverändert. Testskript und Nachweise: `analysis/melon-migration/test-status-recovery.ps1`, `recovered-status-timeout-camera.json`.

Der bekannte Beenden-Absturz `UnityPlayer.dll+0xb15f91` trat auch mit Original-Assets, geschlossenem Toolkit und deaktiviertem Loader auf. Der Alpha-Loader zeigte außerdem einen separaten NativeAOT-Fehler in `VERSION.dll`, mit und ohne Kamera-Mod. Aktuell getestet: stabiler Loader 0.7.3 mit korrigierter Interop-Bibliothek und ausgeblendeter Konsole. Dort trat der Alpha-Fehler nicht auf; Beenden scheiterte weiterhin in UnityPlayer, einmal bei `+0x7fc968` (Ursache offen), einmal bei der bekannten Stelle `+0xb15f91`. Kontrolllauf ohne Loader reproduzierte am 24.10. um 06:14 erneut `+0xb15f91`, aber nicht die zusätzliche Variante `+0x7fc968`. Kein erzwungenes Beenden als Workaround aktiviert. Personen-Karten verwendeten dieselbe normalisierte Zoom-Skala wie die Kamera: Ein höheres Maximum verschob ihre Sichtbarkeit. Der Mod verwendet während dieser einzelnen Anzeigeprüfung den ursprünglichen Bereich und stellt anschließend den Kamerawert wieder her. Gegenprobe und Korrektur im Spiel bestätigt: Karten fehlen bei 1000 mit altem Mod, erscheinen mit korrigiertem Mod bei Abstand 269 ohne Trainer. Regressionstest prüft Grenzwerte, Wiederherstellung und fremde Kameras.

Beide UnityPlayer-Absturzstellen dereferenzieren denselben leeren globalen Zeiger (`+0x22328f8`, Offset `0xe0`) in Windows-UI-Automation-Pfaden. `+0x7fc968` verarbeitet `WM_GETOBJECT`; `+0xb15f91` folgt auf `UiaDisconnectAllProviders`. Beide liegen vor `UiaReturnRawElementProvider`. Unity dokumentiert den passenden Fehler **UUM-146676**: Absturz beim Beenden nach Interaktion eines UI-Automation-Clients, behoben in [6000.3.21f1](https://unity.com/releases/editor/whats-new/6000.3.21f1). Das ist ein starker Hinweis auf einen Engine-Fehler im verwendeten 6000.3.19f1, keine abschließende Identitätsprüfung. Computer-Use kann diesen Pfad selbst auslösen; eine vollständige Sitzung ohne UI-Automation ist noch nicht verglichen. Kein Austausch einzelner Unity-DLLs oder Abschalten von Barrierefreiheit als Workaround.

Diagnosen liegen lokal unter `analysis/melon-migration/` und `analysis/exit-crash-20261024/`. Keine Spielassemblies, Dumps oder Assets veröffentlichen.

Reproduzierbar gebautes Paket wurde nach gesicherter Migration eigener manueller DLLs installiert. Neustart ohne Toolkit bestätigt gespeicherte Kamera 1000/300 % und fehlerfreie Bindung beider Zusatzmods. CI-Paket aus Lauf 40065785324 (Quellstand 926f2d6) am 24.10. installiert: Mod-DLL SHA256 8FBB896501D13F50AC04A48274D560113CCE0B948620FD45E959AE435B19B194. Alle 668 Paket-Prüfsummen und Installation in temporären Ordner bestanden. Im Spiel bestätigt: Nachschub-Highlight, sichtbare Personen-Karten und Shift-Bauen (Benutzertest). Mit exakt gepackter EXE temporär 595/105 % gesetzt und Highlight deaktiviert; permanente Datei blieb unverändert. Nach Trainer-Ende wieder 1000/300 % und funktionierendes Highlight. Installationsanzeige prüft neben Konfiguration auch erforderliche Loader-/Mod-Dateien; fehlende Dateien lassen sich erneut installieren, ohne gespeicherte Werte vorab zu löschen.
## Übersetzungen

Windows-Anzeigesprache entscheidet; fehlende Sprache oder Schlüssel fallen auf Englisch zurück. Neue Sprache: `locales/en.json` kopieren, beispielsweise als `fr.json` oder `pt-BR.json`, Werte übersetzen. Schlüssel und Platzhalter erhalten. Externe Kataloge liegen neben EXE im Ordner `locales`; EN/DE sind zusätzlich eingebaut.

## Automatisierung

Ein Workflow enthält Windows-Build, Tests, Clippy, CodeQL für Rust/Actions/C#, RustSec-Audit und Dependency Review. Sicherheitsscans laufen zusätzlich täglich, Windows-Prüfungen zusätzlich montags. Renovate aktualisiert Crates, Rust-Toolchain, Actions, Auditwerkzeug und Lockfile. Alle Updates einschließlich Major-Versionen, Sicherheitskorrekturen und vorhandener Submodule dürfen nach aktuellen Branches und grünen Pflichtprüfungen automatisch mergen. Dependabot-PRs erhalten ebenfalls natives Auto-Merge, ohne ihren Code im privilegierten Workflow auszuführen. Produkt-PRs bleiben ausgeschlossen. Sicherheitsdetails siehe [SECURITY.md](../SECURITY.md).

Spielpakete, dekompilierte Quellen und Backups gehören nicht ins Repository. CI-Paket enthält Rust-Anwendung, Übersetzungen, Loader/Runtime/Mod-Payload, Prüfsummen und zugehörige Interop-Quellen. Lokale Builds und Tests ersetzen keinen erfolgreichen Remote-CI-Lauf und keinen Spieltest.

## Release

Änderungen sammeln sich auf `main`. Ein Release entsteht nur auf Zuruf, dabei vergibt der Ablauf Nummer und Tag:

```powershell
gh workflow run release.yml -f veroeffentlichen=true
```

Was für Nummer und Neuerungen in einen PR gehört und was nach dem Release zu tun ist, steht in [AGENTS.md](../AGENTS.md). Ohne `veroeffentlichen` macht der Workflow dasselbe, ohne etwas zu veröffentlichen. Selbst gebaute Programme tragen die Nummer 0.0.0 und suchen nicht von allein nach Updates.

Die CI liest die Prüfsummen der Mod-DLL aus allen veröffentlichten Paketen und baut sie ein (`SUBSPACE_KNOWN_MODS`, `src/permanent.rs`), damit ein Update die eigene ältere DLL ersetzt und keine fremde. Sie probiert das Update auch aus jeder dieser Versionen. Der gemeinsame Teil von Ablauf und Setup steht in [rust-bausteine](https://github.com/DcBexter/rust-bausteine/tree/main/ablauf), der eigene in `ci.yml` und `packaging/windows.iss`. Der Dateiname `SubspaceToolkit-<Version>-windows-x64.zip` darf sich nicht ändern, das eingebaute Update sucht danach.

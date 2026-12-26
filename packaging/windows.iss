; ISCC /DVersion=X.Y.Z packaging\windows.iss
; Der gemeinsame Teil liegt in https://github.com/DcBexter/rust-bausteine, hier steht nur, was Subspace Toolkit eigen ist.
; Auf dem eigenen Rechner vorher: git clone https://github.com/DcBexter/rust-bausteine .gemeinsam
; Das Update tauscht später den ganzen Ordner gegen den Inhalt der ZIP-Datei, also muss hier dasselbe liegen (src/update.rs).
#define Id "FD2E8659-0070-4C20-9E52-D62651951A38"
#define Name "Subspace Toolkit"
#define Programm "subspace-toolkit"
#define Exe "subspace-toolkit.exe"
#define OhneLizenz

[Setup]
; nur für das eigene Konto: Das Update tauscht den ganzen Ordner selbst, in C:\Program Files dürfte es das nicht
PrivilegesRequiredOverridesAllowed=commandline

#include "..\.gemeinsam\installer\basis.iss"

[InstallDelete]
; nichts Altes neben den neuen Bibliotheken liegen lassen
Type: filesandordirs; Name: "{app}\live"
Type: filesandordirs; Name: "{app}\payload"
Type: filesandordirs; Name: "{app}\sources"
Type: filesandordirs; Name: "{app}\.update"

[Files]
Source: "..\dist\SubspaceToolkit\*"; Excludes: "\subspace-toolkit.exe,\LIZENZEN.txt"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[UninstallDelete]
; auch, was erst ein Update mitgebracht hat. Die Einstellungen in %LocalAppData%\SubspaceToolkit bleiben.
Type: filesandordirs; Name: "{app}\live"
Type: filesandordirs; Name: "{app}\payload"
Type: filesandordirs; Name: "{app}\sources"
Type: filesandordirs; Name: "{app}\locales"
Type: filesandordirs; Name: "{app}\.update"
Type: files; Name: "{app}\subspace-toolkit.exe"
Type: files; Name: "{app}\README.md"
Type: files; Name: "{app}\LIZENZEN.txt"
Type: files; Name: "{app}\SHA256SUMS.txt"

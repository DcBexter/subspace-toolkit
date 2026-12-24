# Setup in der CI: installieren, über eine ältere Installation gehen, entfernen. Aufruf im Ordner des Repos nach dem Bauen.
# Das Programm selbst startet hier nicht, der Runner hat kein OpenGL 2.
param([Parameter(Mandatory)] $setup)
$ErrorActionPreference = 'Stop'
$dir = "$env:LOCALAPPDATA\Programs\Subspace Toolkit"
$settings = "$env:LOCALAPPDATA\SubspaceToolkit\probe.txt"
$links = 'Desktop', 'Programs' | ForEach-Object { Join-Path ([Environment]::GetFolderPath($_)) 'Subspace Toolkit.lnk' }
$null = New-Item $settings -Force -Value 'bleibt'
foreach ($run in 1, 2) {
  $done = Start-Process $setup '/VERYSILENT /SUPPRESSMSGBOXES /CURRENTUSER' -Wait -PassThru
  if ($done.ExitCode) { throw "Setup: $($done.ExitCode)" }
  foreach ($link in $links) { if (!(Test-Path $link)) { throw "Fehlt: $link" } }
  # genau der Inhalt der ZIP-Datei, dazu nur das Deinstallationsprogramm
  $want = Get-Content dist\SubspaceToolkit\SHA256SUMS.txt
  $have = Get-ChildItem $dir -Recurse -File -Force | Where-Object { $_.Name -notmatch '^unins000|^SHA256SUMS' } | Sort-Object FullName | ForEach-Object {
    '{0}  {1}' -f (Get-FileHash -LiteralPath $_.FullName).Hash.ToLowerInvariant(), [IO.Path]::GetRelativePath($dir, $_.FullName).Replace('\', '/')
  }
  $diff = Compare-Object $want $have
  if ($diff) { $diff | Out-String | Write-Host; throw 'Installiert ist etwas anderes als in der ZIP-Datei' }
  $entries = @(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object InstallLocation -eq "$dir\")
  if ($entries.Count -ne 1) { throw "$($entries.Count) Einträge unter Apps" }
  # der zweite Lauf geht über einen Ordner mit Resten und einer eigenen Übersetzung
  Set-Content "$dir\payload\alt.dll" ''
}
Set-Content "$dir\locales\fr.json" '{}'
Start-Process "$dir\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES' -Wait
for ($i = 0; $i -lt 20 -and (Test-Path $dir); $i++) { Start-Sleep 1 }
foreach ($path in $links + $dir) { if (Test-Path $path) { throw "Nicht entfernt: $path" } }
if (!(Test-Path $settings)) { throw 'Die Einstellungen sind weg' }
Remove-Item $settings

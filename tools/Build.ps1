param([switch]$Launch)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-Location (Split-Path -Parent $PSScriptRoot)
if (![Environment]::Is64BitOperatingSystem) { throw 'An x64 Windows system is required.' }
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
if (!(Get-Command cargo.exe -ErrorAction SilentlyContinue)) { throw 'Install Rust stable for Windows MSVC from https://rustup.rs and restart Build.cmd.' }
if (!($env:GPUI_FXC_PATH -and (Test-Path $env:GPUI_FXC_PATH))) {
  $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
  $fxc = Get-ChildItem "$kits\*\x64\fxc.exe" -ErrorAction SilentlyContinue | Sort-Object FullName -Descending | Select-Object -First 1
  if (!$fxc) { throw 'Install Visual Studio Build Tools with Desktop development with C++ and Windows 11 SDK (includes x64 fxc.exe).' }
  $env:GPUI_FXC_PATH = $fxc.FullName
}
$target = 'x86_64-pc-windows-msvc'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target'
$dest = Join-Path $PWD 'dist\FolioQuest'
New-Item -Path $dest -ItemType Directory -Force | Out-Null
$cache = Join-Path $PWD 'target\pdfium-wheel'
New-Item -Path $cache -ItemType Directory -Force | Out-Null
$version = '5.13.0'
Write-Host "Getting PDFium from the pypdfium2 $version x64 wheel. No Python installation needed."
$meta = Invoke-RestMethod "https://pypi.org/pypi/pypdfium2/$version/json"
$wheel = $meta.urls | Where-Object { $_.filename -match 'win_amd64\.whl$' } | Select-Object -First 1
if (!$wheel -or ([uri]$wheel.url).Host -ne 'files.pythonhosted.org' -or ([uri]$wheel.url).Scheme -ne 'https') { throw 'No official PDFium Windows wheel found.' }
$zip = Join-Path $cache 'runtime.zip'
Invoke-WebRequest $wheel.url -UseBasicParsing -OutFile $zip
$pin = '47dcca2a8d507b5fd24f94c3c9d48fb379430f097bc20f01beff6c963ffbcedb'
if ($wheel.digests.sha256 -ne $pin -or (Get-FileHash -Algorithm SHA256 $zip).Hash -ne $pin) { throw 'Wheel checksum mismatch.' }
Expand-Archive $zip "$cache\runtime" -Force
$dll = Get-ChildItem "$cache\runtime" -Recurse -Filter pdfium.dll | Select-Object -First 1
if (!$dll) {throw 'PDFium library missing from the Windows wheel.'}
Copy-Item $dll.FullName $dest -Force
$lic = Join-Path $dest 'PDFium-licenses'
New-Item $lic -ItemType Directory -Force | Out-Null
Get-ChildItem "$cache\runtime" -File -Recurse | Where-Object { $_.FullName -match '(?i)license|copyright|notice' } | ForEach-Object {
  $rel=$_.FullName.Substring("$cache\runtime\".Length).Replace('\','_')
  Copy-Item $_.FullName (Join-Path $lic $rel) -Force
}
if (!(Test-Path 'Cargo.lock')) {
 cargo generate-lockfile
 if ($LASTEXITCODE) { throw 'Cargo dependency resolution failed.' }
}
$env:FOLIO_TEST_DLL = Join-Path $dest 'pdfium.dll'
Write-Host 'Compiling and running native tests. The first build can take a while.'
cargo test --locked --release --target $target --jobs 3
if ($LASTEXITCODE) {throw 'Tests failed. Review Cargo output.'}
cargo build --locked --release --target $target --jobs 3
if ($LASTEXITCODE) {throw 'Windows build failed.'}
Copy-Item "target\$target\release\folio-quest.exe" "$dest\FolioQuest.exe" -Force
Copy-Item docs/user-guide.md (Join-Path $dest 'README.md') -Force
Copy-Item LICENSE (Join-Path $dest 'LICENSE.txt') -Force
Copy-Item CHECKS.md, Cargo.lock, NOTICE.txt, assets/Google-Sans-OFL.txt $dest -Force
Copy-Item -LiteralPath 'assets/lucide/LICENSE' -Destination (Join-Path $dest 'Lucide-LICENSE.txt') -Force
$phone = Join-Path $dest 'Phone Library'
New-Item -Path $phone -ItemType Directory -Force | Out-Null
Copy-Item -LiteralPath 'bridge/library.py','bridge/opentunnel.mjs','bridge/Start Library.cmd','bridge/Stop Library.cmd','bridge/Start OpenTunnel.cmd','bridge/README.md' -Destination $phone -Force
Copy-Item Android/README.md (Join-Path $phone 'Android.md') -Force
Compress-Archive -Path $dest -DestinationPath 'dist\folioquest-windows-x64.zip' -Force
Write-Host "Ready. $dest\FolioQuest.exe"
if ($Launch) { Start-Process -FilePath "$dest\FolioQuest.exe" }

# Installs, checks and removes the installer build for the whole PC, so run it as administrator. Refuses to touch an existing installation.
param([string]$Setup = (Get-ChildItem (Join-Path (Split-Path -Parent $PSScriptRoot) 'release\*-setup.exe') | Select-Object -Last 1).FullName)
$ErrorActionPreference = 'Stop'
# PowerShell 7 (GitHub Actions) passes on its own module path, which hides the built-in commands.
$env:PSModulePath = "$PSHOME\Modules"
$cls = 'HKLM:\Software\Classes'
$id = '{6B1F3C52-8E0D-4C57-9A41-2D7C5E90B3A6}'
if (Test-Path -LiteralPath "$cls\CLSID\$id") { throw 'Zipdori is already installed. Remove it first.' }
Add-Type -Path (Join-Path $PSScriptRoot 'shell-menu.cs')
function Assert($ok, $what) { if (-not $ok) { throw "FAILED: $what" }; "ok  $what" }

Start-Process $Setup '/S' -Wait
$server = (Get-Item -LiteralPath "$cls\CLSID\$id\InprocServer32").GetValue('')
$dir = Split-Path $server
"installed to $dir"
$tmp = Join-Path $env:TEMP "zipdori-install-$PID"
New-Item -ItemType Directory $tmp | Out-Null
try {
    foreach ($f in 'zipdori.exe', 'zipdori_menu.dll', '7z.dll', 'licenses\7-Zip.txt') { Assert (Test-Path "$dir\$f") "file $f" }
    Assert ((Get-Item -LiteralPath "$cls\*\shell\Zipdori").GetValue('ExplorerCommandHandler') -eq $id) 'menu for files'
    Assert ((Get-Item "$cls\Directory\shell\Zipdori").GetValue('ExplorerCommandHandler') -eq $id) 'menu for folders'
    # This also loads the DLL here, like Explorer does while the app is being updated or removed.
    $menu = [Activator]::CreateInstance([Type]::GetTypeFromCLSID($id))
    Assert ($null -ne $menu) 'menu object starts'
    Set-Content "$tmp\a.txt" 'hello'
    $ko = (Get-Item -LiteralPath "$cls\Zipdori.Archive").GetValue('') -ne 'Archive'
    $root = if ($ko) { '집도리' } else { 'Zipdori' }
    $entries = [ShellMenu]::Open("$tmp\a.txt", $root, 'a.zip')
    Assert ($entries.Count -eq 2) "Explorer menu for a file: $($entries -join ' | ')"
    for ($i = 0; $i -lt 50 -and -not (Test-Path "$tmp\a.zip"); $i++) { Start-Sleep -Milliseconds 200 }
    Assert (Test-Path "$tmp\a.zip") 'the menu entry compresses'
    $entries = [ShellMenu]::Open("$tmp\a.zip", $root, $null)
    Assert ($entries.Count -eq 4) "Explorer menu for an archive: $($entries -join ' | ')"
    Assert ([ShellMenu]::Open($tmp, $root, $null).Count -eq 2) 'Explorer menu for a folder'
    Start-Process $Setup '/S' -Wait
    Assert (Test-Path "$dir\zipdori_menu.dll") 'reinstall while the menu is loaded'
} finally {
    Start-Process "$dir\uninstall.exe" '/S' -Wait
    for ($i = 0; $i -lt 50 -and (Test-Path "$dir\uninstall.exe"); $i++) { Start-Sleep -Milliseconds 200 }
    Remove-Item $tmp -Recurse -Force
}
Assert (-not (Test-Path -LiteralPath "$cls\CLSID\$id")) 'menu removed'
Assert (-not (Test-Path -LiteralPath "$cls\Zipdori.Archive")) 'file type removed'
Assert (-not (Test-Path "$dir\zipdori.exe")) 'program removed'
if (Test-Path $dir) { "left in ${dir}: $((Get-ChildItem $dir -Recurse).Name -join ', ')" }

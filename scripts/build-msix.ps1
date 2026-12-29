# Builds the Microsoft Store package: dist-store\Zipdori_<version>_x64.msix (unsigned; the Store signs it).
# Copy the values from Partner Center > Product identity into packaging\store.json first.
$ErrorActionPreference = 'Stop'
# PowerShell 7 (GitHub Actions) passes on its own module path, which hides the built-in commands.
$env:PSModulePath = "$PSHOME\Modules"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$utf8 = New-Object Text.UTF8Encoding $false
function Read-Utf8([string]$Path) { [IO.File]::ReadAllText((Join-Path $root $Path), $utf8) }

$store = Read-Utf8 'packaging\store.json' | ConvertFrom-Json
$version = (Read-Utf8 'package.json' | ConvertFrom-Json).version
if ($store.publisher -like '*00000000-0000*') { Write-Warning 'packaging\store.json still has placeholder values. The Store will reject this package.' }

npx tauri build --no-bundle --features store
if ($LASTEXITCODE -ne 0) { throw 'build failed' }

$out = Join-Path $root 'dist-store'
$layout = Join-Path $out 'layout'
if (Test-Path $layout) { Remove-Item $layout -Recurse -Force }
New-Item -ItemType Directory -Path "$layout\licenses" | Out-Null
Copy-Item target\release\zipdori.exe, target\release\zipdori_menu.dll, vendor\7zip\7z.dll $layout
Copy-Item vendor\7zip\License.txt "$layout\licenses\7-Zip.txt"
Copy-Item node_modules\pretendard\dist\LICENSE.txt "$layout\licenses\Pretendard.txt"
Copy-Item LICENSE "$layout\licenses\Zipdori.txt"
Copy-Item packaging\assets $layout -Recurse

# The Rust list is the single source of file types.
$rust = Read-Utf8 'crates\common\src\lib.rs'
$list = [regex]::Match($rust, 'ARCHIVE_EXTENSIONS[^=]*=\s*\[([^\]]+)\]').Groups[1].Value
$types = [regex]::Matches($list, '"([^"]+)"') | ForEach-Object { "              <uap:FileType>.$($_.Groups[1].Value)</uap:FileType>" }

$manifest = Read-Utf8 'packaging\AppxManifest.xml'
$values = @{
    NAME = $store.name; PUBLISHER = $store.publisher; VERSION = "$version.0"
    DISPLAY_NAME = $store.displayName; PUBLISHER_DISPLAY_NAME = $store.publisherDisplayName
    FILE_TYPES = $types -join "`n"
}
foreach ($key in $values.Keys) { $manifest = $manifest.Replace("{{" + $key + "}}", $values[$key]) }
[IO.File]::WriteAllText("$layout\AppxManifest.xml", $manifest, $utf8)

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $makeappx) { throw 'Windows SDK (makeappx.exe) not found' }
& $makeappx.FullName pack /o /d $layout /p "$out\Zipdori_${version}_x64.msix" | Select-Object -Last 3
if ($LASTEXITCODE -ne 0) { throw 'makeappx failed' }

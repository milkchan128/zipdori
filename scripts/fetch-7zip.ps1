# Downloads the pinned official 7-Zip build and places 7z.dll in vendor/7zip.
$ErrorActionPreference = 'Stop'
# PowerShell 7 (GitHub Actions) passes on its own module path, which hides the built-in commands.
$env:PSModulePath = "$PSHOME\Modules"
$version = '26.06'
$sha256 = '6dc822569e777d9a3ecd5ffcbc22b55600af87e6c5d9810a64e8566cf5a4af9f'
$name = "7z$($version.Replace('.', ''))-x64.msi"

$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'vendor\7zip'
$stamp = Join-Path $out 'VERSION'
if ((Test-Path "$out\7z.dll") -and (Test-Path $stamp) -and ((Get-Content $stamp) -eq $version)) { return }

$work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $msi = Join-Path $work $name
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest "https://www.7-zip.org/a/$name" -OutFile $msi -UseBasicParsing
    if ((Get-FileHash $msi -Algorithm SHA256).Hash -ne $sha256) { throw "7-Zip checksum mismatch: $name" }

    # Administrative extraction: unpacks files without installing anything.
    $p = Start-Process msiexec -ArgumentList '/a', "`"$msi`"", '/qn', "TARGETDIR=`"$work\x`"" -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "msiexec failed: $($p.ExitCode)" }

    New-Item -ItemType Directory -Force -Path $out | Out-Null
    foreach ($file in '7z.dll', 'License.txt') {
        $src = Get-ChildItem "$work\x" -Recurse -Filter $file | Select-Object -First 1
        if (-not $src) { throw "$file not found in $name" }
        Copy-Item $src.FullName (Join-Path $out $file) -Force
    }
    Set-Content $stamp $version -Encoding ascii
} finally {
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}

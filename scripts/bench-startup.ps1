# Startup benchmark. Build first: npx tauri build --features bench --no-bundle
param([string]$Archive, [int]$Runs = 8)
$exe = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\release\zipdori.exe'
$tmp = Join-Path ([IO.Path]::GetTempPath()) "zipdori-bench-$PID.json"
$env:ZIPDORI_BENCH = $tmp
$modes = @{ home = $null }
if ($Archive) { $modes.extract = $Archive }

function Get-TreeMemory([int]$Root) {
    $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId
    $ids = @($Root)
    do { $n = $ids.Count; $ids = @($all | Where-Object { $ids -contains $_.ParentProcessId -or $ids -contains $_.ProcessId } | ForEach-Object ProcessId | Select-Object -Unique) } while ($ids.Count -gt $n)
    $perf = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | Where-Object { $ids -contains $_.IDProcess }
    [math]::Round(($perf | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB)
}

foreach ($mode in $modes.Keys) {
    $rows = for ($i = 0; $i -lt $Runs; $i++) {
        Remove-Item $tmp -ErrorAction SilentlyContinue
        $start = @{ FilePath = $exe; PassThru = $true }
        if ($modes[$mode]) { $start.ArgumentList = 'extract', "`"$($modes[$mode])`"" }
        $p = Start-Process @start
        if ($i -eq 0) { Start-Sleep -Milliseconds 700; "$mode memory: $(Get-TreeMemory $p.Id) MB (private)" | Out-Host }
        if (-not $p.WaitForExit(15000)) { $p.Kill(); throw "timeout in $mode" }
        Get-Content $tmp | ConvertFrom-Json
        if ($modes[$mode]) { Remove-Item -LiteralPath ([IO.Path]::ChangeExtension($modes[$mode], $null).TrimEnd('.')) -Recurse -Force -ErrorAction SilentlyContinue }
    }
    foreach ($name in $rows[0].PSObject.Properties.Name) {
        $v = @($rows.$name | Where-Object { $null -ne $_ } | Sort-Object)
        '{0,-8} {1,-11} median {2,5} ms  min {3,5}  max {4,5}  (n={5})' -f $mode, $name, $v[[int][math]::Floor($v.Count / 2)], $v[0], $v[-1], $v.Count
    }
}

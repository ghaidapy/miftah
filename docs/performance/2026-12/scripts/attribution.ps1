# Which WebView2 processes are Miftah's? Opens the benchmark Miftah's window (second launch, as in
# the lifecycle runs), then records every msedgewebview2.exe on the machine with its parent, its
# --type and its --user-data-dir, and whether it is in Miftah's process tree. Sends no keys; closes
# the window and quits the benchmark Miftah afterwards. Writes raw\webview2-attribution.csv.
$ErrorActionPreference = 'Stop'
$B = Join-Path $env:TEMP 'Miftah-Benchmark-bc47c19'
$Raw = Join-Path $B 'raw'
. (Join-Path $B 'scripts\common.ps1')

Stop-OurMiftah
Set-Settings 'j.auto.enabled=false;j.paused=false;j.updates.automatic=false'
$s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null; Start-Sleep -Seconds 3
[uint32] $mp = $s.Process.Id
$second = Start-Miftah; $second.Process.WaitForExit(15000) | Out-Null
$sw = [Diagnostics.Stopwatch]::StartNew(); $h = [IntPtr]::Zero
while ($h -eq [IntPtr]::Zero -and $sw.ElapsedMilliseconds -lt 15000) { $h = [MB]::VisibleWindow($mp, 'Miftah'); Start-Sleep -Milliseconds 50 }
if ($h -eq [IntPtr]::Zero) { Stop-OurMiftah; throw 'window did not open' }
Start-Sleep -Seconds 5

$tree = @([MB]::Tree($mp) | ForEach-Object { [uint32]$_.Pid })
$out = Join-Path $Raw 'webview2-attribution.csv'
if (Test-Path $out) { Remove-Item $out }
foreach ($p in Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'") {
  $cmd = [string]$p.CommandLine
  $type = if ($cmd -match '--type=(\S+)') { $Matches[1] } else { 'browser' }
  $dir = if ($cmd -match '--user-data-dir="?([^"]+?)"?(\s--|$)') { $Matches[1] } else { '' }
  $exeName = if ($cmd -match '--webview-exe-name=(\S+)') { $Matches[1] } else { '' }
  Write-Row 'webview2-attribution.csv' ([pscustomobject]@{
    pid = $p.ProcessId; parent = $p.ParentProcessId; in_miftah_tree = ($tree -contains [uint32]$p.ProcessId)
    type = $type; webview_exe_name = $exeName
    user_data_dir = ($dir -replace [regex]::Escape($env:LOCALAPPDATA), '%LOCALAPPDATA%') })
}
"miftah pid $mp; tree: $($tree -join ',')"
Import-Csv $out | Format-Table -AutoSize | Out-String -Width 250

[MB]::Close($h)
$sw = [Diagnostics.Stopwatch]::StartNew()
while ($sw.ElapsedMilliseconds -lt 10000 -and ([MB]::Tree($mp) | Where-Object { $_.Name -eq 'msedgewebview2.exe' })) { Start-Sleep -Milliseconds 50 }
Stop-OurMiftah
"done"

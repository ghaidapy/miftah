# Why did scripted Ctrl+Alt+Space presses find nothing selected? Tries three ways of pressing the
# shortcut on a selected 'lvpfh' in the scratch Notepad and logs, every ~15 ms for 3 s, what UI
# Automation sees as focused and selected, the clipboard's change counter (read only) and the
# keyboard. Keys go to that Notepad only, while it is in front. Writes the first paced style that
# converted to raw\probe-choice.txt and exits 0; exits 2 when none did.
$ErrorActionPreference = 'Stop'
$B = Join-Path $env:TEMP 'Miftah-Benchmark-bc47c19'
$Raw = Join-Path $B 'raw'
. (Join-Path $B 'scripts\common.ps1')
$Log = Join-Path $Raw 'probe-hotkey.txt'

function Write-Log($line) { $line; Add-Content -Path $Log -Value $line -Encoding UTF8 }

$np = $null
foreach ($p in Get-Process notepad -ErrorAction SilentlyContinue) {
  if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -like '*notepad-test*') { $np = $p.MainWindowHandle }
}
if (-not $np) { throw 'scratch Notepad not open' }
$edit = [MB]::FindChild($np, 'RichEditD2DPT')

Write-Log "probe started $(Get-Date -Format o); waiting for Notepad in front"
$sw0 = [Diagnostics.Stopwatch]::StartNew()
while ($true) {
  if ($sw0.Elapsed.TotalSeconds -gt 300) { throw 'Notepad never came to the front: nothing was sent' }
  if ([MB]::GetForegroundWindow() -eq $np) { Start-Sleep -Seconds 3; if ([MB]::GetForegroundWindow() -eq $np) { break } }
  Start-Sleep -Milliseconds 200
}
Write-Log 'Notepad in front'

Stop-OurMiftah
Set-Settings 'j.auto.enabled=false;j.paused=false;j.updates.automatic=false'
$s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null; Start-Sleep -Seconds 5
$miftahPid = [uint32]$s.Process.Id
$en = [MB]::Layouts() | Where-Object { ($_ -band 0xFFFF) -eq 0x0409 } | Select-Object -First 1

function Get-State {
  $f = [Windows.Automation.AutomationElement]::FocusedElement
  $tp = $null; $sel = '(no TextPattern)'
  if ($f.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$tp)) {
    $sel = "'" + ((@($tp.GetSelection() | ForEach-Object { $_.GetText(200) })) -join '|') + "'"
  }
  $fg = [MB]::GetForegroundWindow(); $fgPid = 0; [MB]::GetWindowThreadProcessId($fg, [ref]$fgPid) | Out-Null
  $fgWho = if ($fg -eq $np) { 'notepad' } elseif ($fgPid -eq $miftahPid) { 'MIFTAH' } else { "other($fgPid)" }
  "front=$fgWho focused='$($f.Current.Name)' ($($f.Current.ControlType.ProgrammaticName)) sel=$sel text='$([MB]::Text($edit))' clip=$([MB]::GetClipboardSequenceNumber()) kb=0x$('{0:X}' -f [MB]::LayoutOf($np))"
}

function Test-Style($style) {
  if ([MB]::GetForegroundWindow() -ne $np) { Write-Log "[$style] Notepad not in front: skipped"; return $false }
  [MB]::RequestLayout($np, $en); Start-Sleep -Milliseconds 150
  [MB]::SetTextSelected($edit, 'lvpfh'); Start-Sleep -Milliseconds 100
  [MB]::Chord([uint16[]]@(0x11), 0x41) | Out-Null; Start-Sleep -Milliseconds 300
  Write-Log "[$style] before: $(Get-State)"
  if ([MB]::GetForegroundWindow() -ne $np) { Write-Log "[$style] Notepad not in front: skipped"; return $false }
  $sw = [Diagnostics.Stopwatch]::StartNew()
  switch ($style) {
    'burst' { [MB]::Chord([uint16[]]@(0x11, 0x12), 0x20) | Out-Null; $t = @(0, $sw.Elapsed.TotalMilliseconds) }
    'paced' { $t = [MB]::ChordPaced([uint16[]]@(0x11, 0x12), 0x20, $false, 30, 80, $sw) }
    'paced-scan' { $t = [MB]::ChordPaced([uint16[]]@(0x11, 0x12), 0x20, $true, 30, 80, $sw) }
  }
  Write-Log ("[$style] Space down at {0:N1} ms, all keys up at {1:N1} ms" -f $t[0], $t[1])
  $last = ''
  while ($sw.ElapsedMilliseconds -lt 3000) {
    $cur = Get-State
    if ($cur -ne $last) { Write-Log ("[$style] {0,7:N1} ms  {1}" -f $sw.Elapsed.TotalMilliseconds, $cur); $last = $cur }
    Start-Sleep -Milliseconds 15
  }
  $ok = ([MB]::Text($edit)).TrimEnd() -eq 'مرحبا'
  Write-Log "[$style] converted=$ok"
  # A notice window from Miftah (a failure) would sit in front: close it so Notepad returns.
  $fg = [MB]::GetForegroundWindow(); $fgPid = 0; [MB]::GetWindowThreadProcessId($fg, [ref]$fgPid) | Out-Null
  if ($fgPid -eq $miftahPid) { Write-Log "[$style] closing Miftah's window"; [MB]::Close($fg); Start-Sleep -Seconds 1 }
  Start-Sleep -Milliseconds 1200
  return $ok
}

$results = [ordered]@{}
foreach ($style in 'burst', 'paced', 'paced-scan') { $results[$style] = Test-Style $style }
[MB]::SetTextSelected($edit, '')
Stop-OurMiftah
Write-Log ("results: " + (($results.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' '))
$choice = @('paced-scan', 'paced') | Where-Object { $results[$_] } | Select-Object -First 1
if ($choice) { Set-Content -Path (Join-Path $Raw 'probe-choice.txt') -Value $choice -Encoding ASCII; Write-Log "choice: $choice"; exit 0 }
Write-Log 'no paced style converted'
exit 2

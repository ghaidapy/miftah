# Probe 2: which way of pressing Ctrl+Alt+Space converts a selected 'lvpfh' in the scratch Notepad?
# Probe 1 showed the burst leaves Notepad's menu bar focused ('File'), and the later styles then
# started in that state. Here every attempt starts with focus back in the text box (Esc), each
# style runs twice, and the burst runs last. Logs, every ~15 ms for 3 s, what UI Automation sees
# as focused and selected, the clipboard's change counter (read only) and the keyboard. Keys go to
# that Notepad only, while it is in front. Writes the first paced style that converted both times
# to raw\probe-choice.txt and exits 0; exits 2 when none did.
$ErrorActionPreference = 'Stop'
$B = Join-Path $env:TEMP 'Miftah-Benchmark-bc47c19'
$Raw = Join-Path $B 'raw'
. (Join-Path $B 'scripts\common.ps1')
$Log = Join-Path $Raw 'probe-2-hotkey.txt'

function Write-Log([string] $line) { Write-Host $line; Add-Content -Path $Log -Value $line -Encoding UTF8 }

$np = $null
foreach ($p in Get-Process notepad -ErrorAction SilentlyContinue) {
  if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -like '*notepad-test*') { $np = $p.MainWindowHandle }
}
if (-not $np) { throw 'scratch Notepad not open' }
$edit = [MB]::FindChild($np, 'RichEditD2DPT')

Write-Log "probe 2 started $(Get-Date -Format o); waiting for Notepad in front"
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
[uint32] $miftahPid = $s.Process.Id
$en = [MB]::Layouts() | Where-Object { ($_ -band 0xFFFF) -eq 0x0409 } | Select-Object -First 1

function Get-State {
  $f = [Windows.Automation.AutomationElement]::FocusedElement
  $tp = $null; $sel = '(no TextPattern)'
  if ($f.TryGetCurrentPattern([Windows.Automation.TextPattern]::Pattern, [ref]$tp)) {
    $sel = "'" + ((@($tp.GetSelection() | ForEach-Object { $_.GetText(200) })) -join '|') + "'"
  }
  $fg = [MB]::GetForegroundWindow(); [uint32] $fgPid = 0; [MB]::GetWindowThreadProcessId($fg, [ref]$fgPid) | Out-Null
  $fgWho = if ($fg -eq $np) { 'notepad' } elseif ($fgPid -eq $miftahPid) { 'MIFTAH' } else { "other($fgPid)" }
  "front=$fgWho focused='$($f.Current.Name)' ($($f.Current.ControlType.ProgrammaticName)) sel=$sel text='$([MB]::Text($edit))' clip=$([MB]::GetClipboardSequenceNumber()) kb=0x$('{0:X}' -f [MB]::LayoutOf($np))"
}

function Test-Style([string] $style, [int] $try) {
  $tag = "[$style #$try]"
  if ([MB]::GetForegroundWindow() -ne $np) { Write-Log "$tag Notepad not in front: skipped"; return $false }
  if (-not (Reset-EditorFocus $np)) { Write-Log "$tag text box not focused after Esc: skipped ($(Get-FocusName))"; return $false }
  [MB]::RequestLayout($np, $en); Start-Sleep -Milliseconds 150
  [MB]::SetTextSelected($edit, 'lvpfh'); Start-Sleep -Milliseconds 100
  [MB]::Chord([uint16[]]@(0x11), 0x41) | Out-Null; Start-Sleep -Milliseconds 300
  Write-Log "$tag before: $(Get-State)"
  if ([MB]::GetForegroundWindow() -ne $np) { Write-Log "$tag Notepad not in front: skipped"; return $false }
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $t = Send-Shortcut $style $sw
  Write-Log ("$tag Space down at {0:N1} ms, all keys up at {1:N1} ms" -f $t[0], $t[1])
  $last = ''
  while ($sw.ElapsedMilliseconds -lt 3000) {
    $cur = Get-State
    if ($cur -ne $last) { Write-Log ("$tag {0,7:N1} ms  {1}" -f $sw.Elapsed.TotalMilliseconds, $cur); $last = $cur }
    Start-Sleep -Milliseconds 15
  }
  [bool] $ok = ([MB]::Text($edit)).TrimEnd() -eq 'مرحبا'
  Write-Log "$tag converted=$ok"
  # A notice window from Miftah (a failure) would sit in front: close it so Notepad returns.
  $fg = [MB]::GetForegroundWindow(); [uint32] $fgPid = 0; [MB]::GetWindowThreadProcessId($fg, [ref]$fgPid) | Out-Null
  if ($fgPid -eq $miftahPid) { Write-Log "$tag closing Miftah's window"; [MB]::Close($fg); Start-Sleep -Seconds 1 }
  Start-Sleep -Milliseconds 1200
  return $ok
}

$styles = @('paced-scan', 'paced', 'paced-scan-alt-first', 'burst')
$wins = @{}
foreach ($style in $styles) {
  $wins[$style] = 0
  foreach ($try in 1, 2) { if ((Test-Style $style $try) -eq $true) { $wins[$style]++ } }
}
[MB]::SetTextSelected($edit, '')
Reset-EditorFocus $np | Out-Null
Stop-OurMiftah
Write-Log ('results: ' + (($styles | ForEach-Object { "$_=$($wins[$_])/2" }) -join ' '))
$choice = @('paced-scan', 'paced', 'paced-scan-alt-first') | Where-Object { $wins[$_] -eq 2 } | Select-Object -First 1
if ($choice) { Set-Content -Path (Join-Path $Raw 'probe-choice.txt') -Value $choice -Encoding ASCII; Write-Log "choice: $choice"; exit 0 }
Write-Log 'no paced style converted both times'
exit 2

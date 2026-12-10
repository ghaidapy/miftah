# Typing tests for the Miftah benchmark, in a Notepad window opened on a scratch file.
# Every key the script sends goes only to that Notepad: before each send it checks that Notepad is
# in front, and stops otherwise. Text is synthetic. Manual mode pastes through the clipboard and
# puts the previous contents back (Miftah's own behaviour); this script never touches the clipboard.
# Phase 'all' runs manual-latency then hook-overhead in the same Notepad window, so the user only
# has to bring it to the front once.
# -ChordStyle: how Ctrl+Alt+Space is pressed. 'burst' sends all six key events at once (Miftah then
# found nothing selected: Notepad was still handling the burst); 'paced' and 'paced-scan' press
# like a person, 30 ms between keys and Space held 80 ms, the latter with real scan codes.
# -PollUs: how often (microseconds) the text is read while waiting for it to change. 0 reads it in
# a tight loop (run 5; that flooded Notepad with WM_GETTEXT, which it answers before keyboard
# input). -Label names the sampler's rows; -FrontWaitS is how long to wait for a click on Notepad.
param([Parameter(Mandatory)] [string] $Phase, [int] $Trials = 30, [string] $ChordStyle = 'paced-scan',
  [int] $PollUs = 1000, [string] $Label = 'G_manual_conversions', [int] $FrontWaitS = 300,
  # -TextEntry: 'settext' puts each trial's text in by message (WM_SETTEXT); 'typed' types it with
  # SendInput as a person would. -OnlyCases: run only these case ids (all when empty).
  [string] $TextEntry = 'settext', [string[]] $OnlyCases = @())

$ErrorActionPreference = 'Stop'
$B = Join-Path $env:TEMP 'Miftah-Benchmark-bc47c19'
$Raw = Join-Path $B 'raw'
. (Join-Path $B 'scripts\common.ps1')

$File = Join-Path $B 'notepad-test.txt'
if (-not (Test-Path $File)) { [IO.File]::WriteAllText($File, '') }

function Open-Notepad {
  # Reuse the scratch file's window if it is already open; otherwise open it.
  $found = Find-Notepad
  if ($found) { return $found }
  Start-Process notepad.exe -ArgumentList "`"$File`""
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt 15000) {
    $found = Find-Notepad
    if ($found) { return $found }
    Start-Sleep -Milliseconds 200
  }
  throw 'Notepad window with notepad-test.txt not found'
}

function Find-Notepad {
  foreach ($p in Get-Process notepad -ErrorAction SilentlyContinue) {
    if ($p.MainWindowHandle -ne 0 -and $p.MainWindowTitle -like '*notepad-test*') {
      $h = $p.MainWindowHandle
      # The active tab's text box: Notepad keeps one per tab and shows only the active one.
      $edit = [MB]::FindVisibleChild($h, 'RichEditD2DPT')
      if ($edit -ne [IntPtr]::Zero) { return @{ Hwnd = $h; Edit = $edit } }
    }
  }
  return $null
}

# No key is sent unless Notepad is in front. If Windows won't bring it forward (the foreground lock
# while the user's app has focus), wait for the user to click it, up to five minutes, then resume
# once it has stayed in front for 3 seconds.
function Assert-Front($np) {
  # Never act on another tab: the scratch file's tab must be the active one, and its text box the
  # visible one. Notepad may hold the user's own tabs in the same window.
  if ([MB]::Title($np.Hwnd) -notlike '*notepad-test*' -or -not [MB]::IsWindowVisible($np.Edit)) {
    throw "the scratch tab isn't the active tab ('$([MB]::Title($np.Hwnd))'): stopping so nothing goes to another tab"
  }
  if ([MB]::GetForegroundWindow() -eq $np.Hwnd) { return }
  # A notice window from the benchmark Miftah (a failed press) sits in front: log it, close it
  # (Miftah hides to the tray) and Notepad comes back.
  $fg = [MB]::GetForegroundWindow(); $fgPid = 0; [MB]::GetWindowThreadProcessId($fg, [ref]$fgPid) | Out-Null
  if (@(Get-OurMiftah | ForEach-Object { $_.ProcessId }) -contains $fgPid) {
    Write-Row 'focus-waits.csv' ([pscustomobject]@{ time = (Get-Date -Format o); event = "closed Miftah window '$([MB]::Title($fg))'" })
    [MB]::Close($fg); Start-Sleep -Seconds 1
    if ([MB]::GetForegroundWindow() -eq $np.Hwnd) { return }
  }
  if ([MB]::Front($np.Hwnd)) { return }
  Write-Row 'focus-waits.csv' ([pscustomobject]@{ time = (Get-Date -Format o); event = 'waiting for Notepad in front' })
  "waiting for Notepad in front"
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.Elapsed.TotalSeconds -lt $FrontWaitS) {
    Start-Sleep -Milliseconds 200
    if ([MB]::GetForegroundWindow() -eq $np.Hwnd) {
      Start-Sleep -Seconds 3
      if ([MB]::GetForegroundWindow() -eq $np.Hwnd) {
        Write-Row 'focus-waits.csv' ([pscustomobject]@{ time = (Get-Date -Format o); event = 'Notepad in front, resuming' })
        "Notepad in front, resuming"
        return
      }
    }
  }
  throw 'Notepad is not in front: stopping so no key goes elsewhere'
}

function Close-Notepad($np) {
  Assert-Front $np
  [MB]::SetTextSelected($np.Edit, '')
  [MB]::Chord([uint16[]]@(0x11), 0x53) | Out-Null   # Ctrl+S: leave the scratch file empty
  Start-Sleep -Milliseconds 500
  Assert-Front $np
  [MB]::Chord([uint16[]]@(0x11), 0x57) | Out-Null   # Ctrl+W: close this tab only
}

function Invoke-ManualLatency($np) {
  # Manual mode (the default) with update checks off. Each trial: set the text and select it,
  # set Notepad's keyboard to the side the text was typed in, press Ctrl+Alt+Space, then time
  # (a) the text changing in Notepad and (b) Notepad's keyboard switching.
  Stop-OurMiftah
  Set-Settings 'j.auto.enabled=false;j.paused=false;j.updates.automatic=false'
  $s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null; Start-Sleep -Seconds 5
  $mp = [uint32]$s.Process.Id
  $layouts = [MB]::Layouts()
  $en = $layouts | Where-Object { ($_ -band 0xFFFF) -eq 0x0409 } | Select-Object -First 1
  $ar = $layouts | Where-Object { ($_ -band 0xFF) -eq 0x01 } | Select-Object -First 1
  "layouts: en=0x{0:X} ar=0x{1:X}" -f $en, $ar
  Assert-Front $np
  $cases = @(
    @{ id = 'en2ar_short'; text = 'lvpfh'; expect = 'مرحبا'; from = $en },
    @{ id = 'ar2en_short'; text = 'اثممخ'; expect = 'hello'; from = $ar },
    @{ id = 'ar2en_lam_alef'; text = 'ىهلاف'; expect = 'night'; from = $ar },
    @{ id = 'en2ar_numbers'; text = 'lvpfh 2026'; expect = 'مرحبا 2026'; from = $en },
    @{ id = 'mixed'; text = 'lvpfh اثممخ'; expect = $null; from = $en },
    @{ id = 'en2ar_medium_95'; text = ('lvpfh hgsghl ugd;l ' * 5); expect = ('مرحبا السلام عليكم ' * 5); from = $en },
    @{ id = 'en2ar_multiline'; text = "lvpfh`rhgsghl`rugd;l"; expect = $null; from = $en },
    @{ id = 'en2ar_long_1007'; text = ('lvpfh hgsghl ugd;l ' * 53); expect = ('مرحبا السلام عليكم ' * 53); from = $en }
  )
  # powershell -File passes a list as one string: accept "a,b".
  $only = @($OnlyCases | ForEach-Object { $_ -split ',' } | Where-Object { $_ })
  if ($only.Count) { $cases = @($cases | Where-Object { $only -contains $_.id }) }
  $job = Start-SamplerJob $mp $Label 900
  $okCount = 0
  foreach ($c in $cases) {
    for ($i = 1; $i -le $Trials; $i++) {
      Assert-Front $np
      # Focus back in the text box if a released Alt left Notepad's menu bar focused.
      $focusReset = -not (Test-EditorFocused)
      if ($focusReset -and -not (Reset-EditorFocus $np.Hwnd)) { throw "Notepad's text box won't take focus: $(Get-FocusName)" }
      [MB]::RequestLayout($np.Hwnd, $c.from); Start-Sleep -Milliseconds 150
      if ($TextEntry -eq 'typed') {
        # Typed as a person would: clear, type it, and wait until Notepad shows exactly that.
        [MB]::SetTextSelected($np.Edit, ''); Start-Sleep -Milliseconds 100
        Assert-Front $np
        [MB]::TypeUnicode($c.text) | Out-Null
        $tw = [Diagnostics.Stopwatch]::StartNew()
        while ([MB]::Text($np.Edit) -ne $c.text -and $tw.ElapsedMilliseconds -lt 3000) { Start-Sleep -Milliseconds 20 }
        if ([MB]::Text($np.Edit) -ne $c.text) {
          Write-Row 'manual-setup-failures.csv' ([pscustomobject]@{ case = $c.id; trial = $i; got = [MB]::Text($np.Edit) })
          continue
        }
        Start-Sleep -Milliseconds 100
      } else {
        [MB]::SetTextSelected($np.Edit, $c.text); Start-Sleep -Milliseconds 100
      }
      # Select as a person does, too.
      Assert-Front $np
      [MB]::Chord([uint16[]]@(0x11), 0x41) | Out-Null   # Ctrl+A
      Start-Sleep -Milliseconds 150
      $before = [MB]::Text($np.Edit); $layoutBefore = [MB]::LayoutOf($np.Hwnd)
      Assert-Front $np
      # Ctrl+Alt+Space. Times are on $sw's clock, from the first key down; Miftah starts once all
      # keys are up, so the *_after_release columns are what Miftah itself takes.
      $clipBefore = [MB]::GetClipboardSequenceNumber()
      $sw = [Diagnostics.Stopwatch]::StartNew()
      $t = Send-Shortcut $ChordStyle $sw
      $tText = if ($PollUs -gt 0) { [MB]::WaitTextChangePaced($np.Edit, $before, 5000, $sw, $PollUs) } else { [MB]::WaitTextChange($np.Edit, $before, 5000, $sw) }
      # Same clock: up to 3 s after the text changed, or 8 s from the first key when it didn't, so
      # a press whose text never changed still shows when (and whether) the keyboard switched.
      $layoutDeadline = if ($tText -ge 0) { [int]$tText + 3000 } else { 8000 }
      $tLayout = [MB]::WaitLayoutChange($np.Hwnd, $layoutBefore, $layoutDeadline, $sw)
      Start-Sleep -Milliseconds 100
      $after = [MB]::Text($np.Edit)
      $clipAfterPress = [MB]::GetClipboardSequenceNumber()
      $ok = if ($null -ne $c.expect) { $after.TrimEnd() -eq $c.expect.TrimEnd() } else { $after -ne $before }
      Write-Row 'manual-latency.csv' ([pscustomobject]@{ case = $c.id; chars = $c.text.Length; trial = $i; chord = $ChordStyle;
        poll_us = $PollUs; text_entry = $TextEntry; clip_changes = ($clipAfterPress - $clipBefore);
        focus_reset_before = $focusReset; focus_after = (Get-FocusName);
        keys_released_ms = [math]::Round($t[1], 2);
        text_after_release_ms = $(if ($tText -ge 0) { [math]::Round($tText - $t[1], 2) } else { -1 });
        keyboard_after_release_ms = $(if ($tLayout -ge 0) { [math]::Round($tLayout - $t[1], 2) } else { -1 });
        text_changed_ms = [math]::Round($tText, 2); keyboard_switched_ms = [math]::Round($tLayout, 2);
        result_ok = $ok; layout_before = ('0x{0:X}' -f $layoutBefore); layout_after = ('0x{0:X}' -f [MB]::LayoutOf($np.Hwnd));
        result_sample = $(if ($after.Length -gt 40) { $after.Substring(0, 40) + '…' } else { $after }) })
      Start-Sleep -Milliseconds 1200   # Miftah puts the clipboard back >= 300 ms after the paste
      if ($ok) { $okCount++ }
      # Smoke check: stop early rather than spend the run on presses that don't convert.
      if ($c.id -eq $cases[0].id -and $i -eq 3 -and $okCount -eq 0) { throw 'the first 3 trials converted nothing: stopping' }
    }
    "case $($c.id) done"
  }
  Stop-Job $job -ErrorAction SilentlyContinue; Receive-Job $job -ErrorAction SilentlyContinue | Out-Null; Remove-Job $job -Force
  [MB]::SetTextSelected($np.Edit, '')
  Stop-OurMiftah
}

function Invoke-HookOverhead($np) {
  # Auto mode's hook under typing. Keys sent by a program are not followed by Auto mode (it
  # treats them as another program typing), so this measures the hook's per-key cost on that
  # path only, not word tracking or fixes. Same typing with Auto mode off for comparison.
  foreach ($auto in @($false, $true)) {
    Stop-OurMiftah
    Set-Settings "j.auto.enabled=$($auto.ToString().ToLower());j.paused=false;j.updates.automatic=false"
    $s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null; Start-Sleep -Seconds 30
    $mp = [uint32]$s.Process.Id
    Assert-Front $np
    if (-not (Reset-EditorFocus $np.Hwnd)) { throw "Notepad's text box won't take focus: $(Get-FocusName)" }
    [MB]::SetTextSelected($np.Edit, '')
    $label = if ($auto) { 'E_auto_injected_typing' } else { 'E0_manual_injected_typing' }
    $job = Start-SamplerJob $mp $label 95
    Start-Sleep -Seconds 2
    $text = 'the quick brown fox jumps over the lazy dog '
    $sw = [Diagnostics.Stopwatch]::StartNew(); $n = 0
    while ($sw.ElapsedMilliseconds -lt 90000) {
      $ch = $text[$n % $text.Length]; $n++
      Assert-Front $np
      [MB]::TypeUnicode([string]$ch) | Out-Null
      Start-Sleep -Milliseconds 120   # ~8 characters a second
    }
    Wait-Job $job -Timeout 30 | Out-Null; Remove-Job $job -Force
    Write-Row 'hook-overhead.csv' ([pscustomobject]@{ label = $label; keys_sent = $n; seconds = 90 })
    [MB]::SetTextSelected($np.Edit, '')
    "$label done"
  }
  Stop-OurMiftah
  Set-Settings 'j.auto.enabled=false'
}

$np = Open-Notepad
switch ($Phase) {
  'manual-latency' { Invoke-ManualLatency $np }
  'hook-overhead' { Invoke-HookOverhead $np }
  'all' { Invoke-ManualLatency $np; Invoke-HookOverhead $np }
  default { throw "unknown phase $Phase" }
}
Close-Notepad $np
"phase $Phase done"

# Runtime scenarios for the Miftah benchmark: startup, lifecycle, memory and CPU.
# Runs the local production build from its build folder with a scratch profile (MIFTAH_CONFIG_DIR);
# the user's own settings and My words are never read or written.
param([Parameter(Mandatory)] [string] $Phase)

$ErrorActionPreference = 'Stop'
$B = Join-Path $env:TEMP 'Miftah-Benchmark-bc47c19'
$Raw = Join-Path $B 'raw'
. (Join-Path $B 'scripts\common.ps1')

function Wait-Window([uint32] $miftahPid, [int] $timeoutMs) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
    $h = [MB]::VisibleWindow($miftahPid, 'Miftah')
    if ($h -ne [IntPtr]::Zero) { return $h }
    Start-Sleep -Milliseconds 2
  }
  return [IntPtr]::Zero
}

# "Usable": the Home tab is present in the window's accessibility tree (the page has rendered).
function Wait-Usable([IntPtr] $hwnd, [Diagnostics.Stopwatch] $sw, [int] $timeoutMs) {
  $cond = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), 'Home'
  while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
    try {
      $root = [System.Windows.Automation.AutomationElement]::FromHandle($hwnd)
      if ($root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)) { return $sw.Elapsed.TotalMilliseconds }
    } catch { }
    Start-Sleep -Milliseconds 5
  }
  return -1
}

function Wait-WebViewGone([uint32] $miftahPid, [Diagnostics.Stopwatch] $sw, [int] $timeoutMs) {
  while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
    if (-not ([MB]::Tree($miftahPid) | Where-Object { $_.Name -eq 'msedgewebview2.exe' })) { return $sw.Elapsed.TotalMilliseconds }
    Start-Sleep -Milliseconds 5
  }
  return -1
}

function Open-ViaSecondLaunch([uint32] $miftahPid) {
  $second = Start-Miftah
  $h = Wait-Window $miftahPid 15000
  $tWindow = $second.Watch.Elapsed.TotalMilliseconds
  $second.Process.WaitForExit(15000) | Out-Null
  $tSecondExit = $second.Watch.Elapsed.TotalMilliseconds
  return @{ Hwnd = $h; Watch = $second.Watch; WindowMs = $tWindow; SecondExitMs = $tSecondExit }
}

switch ($Phase) {
  'first-launch' {
    # Five fresh profiles: first run opens the window. Update checks are on (the default).
    for ($i = 1; $i -le 5; $i++) {
      Stop-OurMiftah
      if (Test-Path $ScratchProfile) { Remove-Item -Recurse -Force $ScratchProfile }
      New-Item -ItemType Directory $ScratchProfile | Out-Null
      $s = Start-Miftah
      $h = Wait-Window ([uint32]$s.Process.Id) 20000
      $tWindow = $s.Watch.Elapsed.TotalMilliseconds
      $tUsable = Wait-Usable $h $s.Watch 20000
      Write-Row 'first-launch.csv' ([pscustomobject]@{ trial = $i; window_visible_ms = [math]::Round($tWindow,1); usable_ms = [math]::Round($tUsable,1) })
      Start-Sleep -Seconds 3
    }
    Stop-OurMiftah
  }

  'normal-launch' {
    # Ten launches each with update checks off and on. "Ready" = the process's main thread first
    # waits for input with nothing pending (WaitForInputIdle): setup (settings, packs, tray,
    # shortcut, Auto mode) has run. A proxy, recorded with the window count as a second signal.
    foreach ($updates in @($false, $true)) {
      Stop-OurMiftah
      Set-Settings "j.updates.automatic=$($updates.ToString().ToLower())"
      for ($i = 1; $i -le 10; $i++) {
        $s = Start-Miftah
        $idle = $s.Process.WaitForInputIdle(15000)
        $tIdle = $s.Watch.Elapsed.TotalMilliseconds
        Start-Sleep -Milliseconds 1500
        $wins = [MB]::WindowCount([uint32]$s.Process.Id)
        $visible = [MB]::VisibleWindow([uint32]$s.Process.Id, 'Miftah') -ne [IntPtr]::Zero
        Write-Row 'normal-launch.csv' ([pscustomobject]@{ updates_automatic = $updates; trial = $i; input_idle = $idle; input_idle_ms = [math]::Round($tIdle,1); windows_after_1_5s = $wins; window_opened = $visible })
        Stop-OurMiftah
        Start-Sleep -Seconds 2
      }
    }
    Set-Settings 'j.updates.automatic=false'
  }

  'lifecycle' {
    # Ten open/close cycles of the window: second launch -> window visible -> usable (UIA),
    # then WM_CLOSE -> every WebView2 process of this Miftah gone.
    Stop-OurMiftah
    $s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null; Start-Sleep -Seconds 5
    $mp = [uint32]$s.Process.Id
    for ($i = 1; $i -le 10; $i++) {
      $o = Open-ViaSecondLaunch $mp
      $tUsable = Wait-Usable $o.Hwnd $o.Watch 20000
      Start-Sleep -Seconds 2
      $c = [Diagnostics.Stopwatch]::StartNew(); [MB]::Close($o.Hwnd)
      $tGone = Wait-WebViewGone $mp $c 20000
      Write-Row 'lifecycle.csv' ([pscustomobject]@{ trial = $i; open_window_visible_ms = [math]::Round($o.WindowMs,1); open_usable_ms = [math]::Round($tUsable,1); second_process_exit_ms = [math]::Round($o.SecondExitMs,1); close_webview_gone_ms = [math]::Round($tGone,1) })
      Start-Sleep -Seconds 3
    }
    Stop-OurMiftah
  }

  'steady-manual' {
    # A: tray only; B: window open on each tab (no UI Automation queries, which would turn on the
    # page's accessibility tree); C: tray only again after closing.
    Stop-OurMiftah
    Set-Settings 'j.auto.enabled=false;j.updates.automatic=false;j.ui.lastTab="home"'
    $s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null
    $mp = [uint32]$s.Process.Id
    $csv = Join-Path $Raw 'samples-manual.csv'
    Start-Sleep -Seconds 60
    [MB]::Sample($mp, 'A_tray_manual', 180, 1000, $csv)
    $o = Open-ViaSecondLaunch $mp
    Start-Sleep -Seconds 15
    [MB]::Sample($mp, 'B_ui_home', 120, 1000, $csv)
    foreach ($tab in @('keyboard', 'convert', 'words', 'general')) {
      # Keys go to Miftah's window only: skip the tab runs if it can't be brought to the front.
      if (-not [MB]::Front($o.Hwnd)) { Write-Row 'skipped.csv' ([pscustomobject]@{ what = "tab $tab"; why = 'window not in front' }); break }
      [MB]::Chord([uint16[]]@(0x11), 0x09) | Out-Null   # Ctrl+Tab: next tab (S55)
      Start-Sleep -Seconds 10
      [MB]::Sample($mp, "B_ui_$tab", 30, 1000, $csv)
    }
    $c = [Diagnostics.Stopwatch]::StartNew(); [MB]::Close($o.Hwnd)
    $tGone = Wait-WebViewGone $mp $c 20000
    Write-Row 'close-after-steady.csv' ([pscustomobject]@{ close_webview_gone_ms = [math]::Round($tGone,1) })
    Start-Sleep -Seconds 60
    [MB]::Sample($mp, 'C_tray_after_close', 180, 1000, $csv)
    Stop-OurMiftah
  }

  'steady-auto' {
    # D: Auto mode on, tray only; then Auto mode on with the window open (CPU state 8);
    # then paused (hook removed) for comparison.
    Stop-OurMiftah
    Set-Settings 'j.auto.enabled=true;j.paused=false;j.updates.automatic=false;j.ui.lastTab="home"'
    $s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null
    $mp = [uint32]$s.Process.Id
    $csv = Join-Path $Raw 'samples-auto.csv'
    Start-Sleep -Seconds 60
    [MB]::Sample($mp, 'D_tray_auto', 180, 1000, $csv)
    $o = Open-ViaSecondLaunch $mp
    Start-Sleep -Seconds 15
    [MB]::Sample($mp, 'H_ui_home_auto', 120, 1000, $csv)
    $c = [Diagnostics.Stopwatch]::StartNew(); [MB]::Close($o.Hwnd); Wait-WebViewGone $mp $c 20000 | Out-Null
    Stop-OurMiftah
    Set-Settings 'j.paused=true'
    $s = Start-Miftah; $s.Process.WaitForInputIdle(15000) | Out-Null
    Start-Sleep -Seconds 60
    [MB]::Sample([uint32]$s.Process.Id, 'D2_tray_auto_paused', 120, 1000, $csv)
    Stop-OurMiftah
    Set-Settings 'j.paused=false'
  }

  default { throw "unknown phase $Phase" }
}
"phase $Phase done"

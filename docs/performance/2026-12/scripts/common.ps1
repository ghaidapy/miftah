# Shared helpers for the Miftah benchmark scripts (dot-sourced).
$Exe = Join-Path $B 'target\release\miftah.exe'
$ScratchProfile = Join-Path $B 'profile'
if (-not ('MB' -as [type])) { Add-Type -Path (Join-Path $B 'scripts\MiftahBench.cs') }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

function Write-Row($file, $obj) {
  $obj | Export-Csv -Path (Join-Path $Raw $file) -Append -NoTypeInformation -Encoding UTF8
}

function Start-Miftah {
  $psi = New-Object System.Diagnostics.ProcessStartInfo $Exe
  $psi.UseShellExecute = $false
  $psi.EnvironmentVariables['MIFTAH_CONFIG_DIR'] = $ScratchProfile
  $sw = [System.Diagnostics.Stopwatch]::StartNew()
  $p = [System.Diagnostics.Process]::Start($psi)
  return @{ Process = $p; Watch = $sw }
}

# Only the benchmark build: Windows reports long paths, %TEMP% may be a short (8.3) one, so match
# on the benchmark folder's name. The user's installed Miftah never matches.
function Get-OurMiftah {
  Get-CimInstance Win32_Process -Filter "Name='miftah.exe'" |
    Where-Object { $_.ExecutablePath -like '*\Miftah-Benchmark-bc47c19\target\release\miftah.exe' }
}

function Stop-OurMiftah {
  foreach ($m in Get-OurMiftah) {
    $tree = [MB]::Tree([uint32]$m.ProcessId)
    Stop-Process -Id $m.ProcessId -Force
    # WebView2 notices its host is gone; wait for the tree to empty (up to 10 s).
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while ($sw.ElapsedMilliseconds -lt 10000 -and ($tree | Where-Object { Get-Process -Id $_.Pid -ErrorAction SilentlyContinue })) { Start-Sleep -Milliseconds 100 }
  }
}

# Patches the scratch settings.json with a JavaScript statement on j (Node keeps the JSON as is).
function Set-Settings([string] $js) {
  $env:MB_PATCH = $js
  node (Join-Path $B 'scripts\patch-settings.js') (Join-Path $ScratchProfile 'settings.json')
  if ($LASTEXITCODE -ne 0) { throw 'settings patch failed' }
}

# Presses Ctrl+Alt+Space in one of these styles and returns {ms Space went down, ms all keys up}
# on $sw's clock. 'burst': all six events at once. 'paced': like a person, 30 ms between keys and
# Space held 80 ms. 'paced-scan': the same with real scan codes. 'paced-scan-alt-first': Alt goes
# down first, so Ctrl is let go first.
function Send-Shortcut([string] $style, [Diagnostics.Stopwatch] $sw) {
  switch ($style) {
    'burst' { [MB]::Chord([uint16[]]@(0x11, 0x12), 0x20) | Out-Null; return @(0.0, $sw.Elapsed.TotalMilliseconds) }
    'paced' { return [MB]::ChordPaced([uint16[]]@(0x11, 0x12), 0x20, $false, 30, 80, $sw) }
    'paced-scan' { return [MB]::ChordPaced([uint16[]]@(0x11, 0x12), 0x20, $true, 30, 80, $sw) }
    'paced-scan-alt-first' { return [MB]::ChordPaced([uint16[]]@(0x12, 0x11), 0x20, $true, 30, 80, $sw) }
    default { throw "unknown chord style $style" }
  }
}

# What UI Automation reports as focused: 'Name (ControlType)'.
function Get-FocusName {
  $f = [Windows.Automation.AutomationElement]::FocusedElement
  "$($f.Current.Name) ($($f.Current.ControlType.ProgrammaticName))"
}

function Test-EditorFocused {
  [Windows.Automation.AutomationElement]::FocusedElement.Current.ControlType -eq [Windows.Automation.ControlType]::Document
}

# Puts keyboard focus back in Notepad's text box: Esc leaves menu mode (a released Alt can open
# Notepad's menu bar). Sends Esc only while $hwnd is in front. Returns whether the text box has it.
function Reset-EditorFocus($hwnd) {
  for ($k = 0; $k -lt 3; $k++) {
    if (Test-EditorFocused) { return $true }
    if ([MB]::GetForegroundWindow() -ne $hwnd) { return $false }
    [MB]::Tap(0x1B) | Out-Null; Start-Sleep -Milliseconds 250
  }
  return (Test-EditorFocused)
}

# Samples the Miftah tree in a separate PowerShell process while the caller drives a workload.
function Start-SamplerJob([uint32] $miftahPid, [string] $label, [int] $seconds) {
  Start-Job -ArgumentList $B, $miftahPid, $label, $seconds -ScriptBlock {
    param($bench, $mpid, $lbl, $secs)
    Add-Type -Path (Join-Path $bench 'scripts\MiftahBench.cs')
    [MB]::Sample([uint32]$mpid, $lbl, [int]$secs, 1000, (Join-Path $bench 'raw\samples-typing.csv'))
  }
}

; Miftah's additions to Tauri's NSIS installer (FR-12.1, ADR 0013). Per-user installs only
; (installMode currentUser), so everything here is under HKCU.

; Whether Miftah was in the Run key when an uninstall began.
Var MiftahWasStarting

; Start with Windows (S73, ADR 0013): the first install asks, and a Yes adds Miftah to the Run key,
; under the name the app's switch and Tauri's uninstaller use, and clears any "off" Task Manager
; left, as the app's switch does when turned on. The question also says Miftah checks for updates,
; so neither starts unannounced (ADR 0016). A silent install (/S, as winget runs it) takes Yes.
; Either answer leaves a marker saying the choice was given: an update (/UPDATE) skips this, and so
; does an install that finds the marker.
!define MIFTAH_STARTUP_QUESTION "Start Miftah when you sign in to Windows?$\r$\n$\r$\nMiftah also checks GitHub for updates. You can turn either off in Miftah's General tab."
!macro NSIS_HOOK_POSTINSTALL
  ${If} $UpdateMode <> 1
    ReadRegStr $0 HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered"
    ${If} $0 != "1"
      ${If} ${Cmd} `MessageBox MB_YESNO|MB_ICONQUESTION "${MIFTAH_STARTUP_QUESTION}" /SD IDYES IDYES`
        WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe"'
        DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
      ${EndIf}
      WriteRegStr HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered" "1"
    ${EndIf}
  ${EndIf}
!macroend

; Installing over Miftah can uninstall it first, without /UPDATE (the default for a newer or older
; version), and Tauri's uninstaller then removes the Run value. So note whether it's there before
; that; the post-uninstall hook acts on it once the uninstall has finished, so an uninstall stopped
; halfway (Miftah couldn't be closed) changes nothing.
!macro NSIS_HOOK_PREUNINSTALL
  StrCpy $MiftahWasStarting "0"
  ${If} $UpdateMode <> 1
    ClearErrors
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
    ${IfNot} ${Errors}
      StrCpy $MiftahWasStarting "1"
    ${EndIf}
  ${EndIf}
!macroend

; With Start with Windows on, forget the marker, and an install that follows asks again (Yes is
; what a silent one takes); with it off, keep the marker, and it stays off. (Turned off in Task
; Manager, the Run value is there, so the marker goes and the next install asks: a Yes clears
; Windows' "off", a No leaves it off.) "Delete the application data" removes Tauri's app.miftah
; folders and the installer's key, marker included; this also removes Miftah's own folder, where
; settings.json and my-words.json live, and Windows' "off" record (S74).
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ${If} $MiftahWasStarting = 1
      DeleteRegValue HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered"
    ${EndIf}
    ${If} $DeleteAppDataCheckboxState = 1
      SetShellVarContext current
      RmDir /r "$APPDATA\Miftah"
      DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
    ${EndIf}
  ${EndIf}
!macroend

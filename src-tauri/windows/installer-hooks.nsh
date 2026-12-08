; Miftah's additions to Tauri's NSIS installer (FR-12.1, ADR 0013). Per-user installs only
; (installMode currentUser), so everything here is under HKCU.

; Start with Windows is on by default (S73): the first install adds Miftah to the Run key, under
; the name the app's switch and Tauri's uninstaller use, and leaves a marker saying the default was
; given. An update (/UPDATE) skips this, and so does an install that finds the marker.
!macro NSIS_HOOK_POSTINSTALL
  ${If} $UpdateMode <> 1
    ReadRegStr $0 HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered"
    ${If} $0 != "1"
      WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe"'
      WriteRegStr HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered" "1"
    ${EndIf}
  ${EndIf}
!macroend

; A newer installer uninstalls the old copy first, without /UPDATE, and Tauri's uninstaller then
; removes the Run value. So, before it does: with Start with Windows on, forget the marker, and the
; install that follows adds Miftah again; with it off, keep the marker, and it stays off. (Turned
; off in Task Manager, the Run value is there but Windows' own "off" is kept, so it stays off too.)
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ClearErrors
    ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
    ${IfNot} ${Errors}
      DeleteRegValue HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered"
    ${EndIf}
  ${EndIf}
!macroend

; "Delete the application data" removes Tauri's app.miftah folders and the installer's key, marker
; included; this also removes Miftah's own folder, where settings.json and my-words.json live, and
; Windows' "off" record for it (S74).
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
  ${AndIf} $DeleteAppDataCheckboxState = 1
    SetShellVarContext current
    RmDir /r "$APPDATA\Miftah"
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" "${PRODUCTNAME}"
  ${EndIf}
!macroend

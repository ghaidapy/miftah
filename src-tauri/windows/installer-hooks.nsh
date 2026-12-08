; Miftah's additions to Tauri's NSIS installer (FR-12.1, ADR 0013).

; Start with Windows is on by default (S73): the first install adds Miftah to the Run key, under
; the name the app's switch and Tauri's uninstaller use. An update, or installing again over it,
; leaves your choice alone: the marker below says the default was already given.
!macro NSIS_HOOK_POSTINSTALL
  ${If} $UpdateMode <> 1
    ReadRegStr $0 HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered"
    ${If} $0 != "1"
      WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe"'
      WriteRegStr HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered" "1"
    ${EndIf}
  ${EndIf}
!macroend

; Tauri's uninstaller already takes Miftah out of the Run key. Uninstalling (not updating) also
; forgets the marker, so a later install turns Start with Windows on again; and "Delete the
; application data" removes Miftah's own folder, where settings.json and my-words.json live (S74).
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "StartWithWindowsOffered"
    DeleteRegKey /ifempty HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
    ${If} $DeleteAppDataCheckboxState = 1
      SetShellVarContext current
      RmDir /r "$APPDATA\Miftah"
    ${EndIf}
  ${EndIf}
!macroend

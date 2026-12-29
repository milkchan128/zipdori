; Explorer may keep the menu DLL loaded. A loaded file cannot be replaced, but it can be moved away.
!macro ZIPDORI_MOVE_MENU
  ${If} ${FileExists} "$INSTDIR\zipdori_menu.dll"
    System::Call 'kernel32::GetTickCount() i .R9'
    ClearErrors
    Rename "$INSTDIR\zipdori_menu.dll" "$TEMP\zipdori_menu.$R9.old"
    Delete "$TEMP\zipdori_menu.*.old"
    ClearErrors
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro ZIPDORI_MOVE_MENU
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\zipdori.exe" register'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; An update runs the old uninstaller first; registration is written again afterwards.
  ExecWait '"$INSTDIR\zipdori.exe" unregister'
  !insertmacro ZIPDORI_MOVE_MENU
!macroend

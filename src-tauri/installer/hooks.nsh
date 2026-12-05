; Use the executable embedded in this package for privileged maintenance.
; $INSTDIR may contain an older version, or a damaged installation.
!define MUI_CUSTOMFUNCTION_GUIINIT RelaMarkUpgrade

; At this point the template has declared its version and uninstall key.
!macro NSIS_HOOK_PREFINISHPAGE
  Function RelaMarkUpgrade
    Push $0
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $0 != ""
      nsis_tauri_utils::SemverCompare "${VERSION}" $0
      Pop $0
      ${If} $0 = 1
      ${OrIf} $0 = 0
        ; Inherited only by children of this installer. Tauri may run the
        ; previous uninstaller before copying the new version.
        System::Call 'kernel32::SetEnvironmentVariableW(w "RELA_OVERLAY_DIRECTORY", w "$INSTDIR") i .r0'
      ${EndIf}
    ${EndIf}
    Pop $0
  FunctionEnd
!macroend

!macro RelaMaintenance mode
  Push $PassiveMode
  StrCpy $PassiveMode 1
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "Rela"
  Pop $PassiveMode
  InitPluginsDir
  File "/oname=$PLUGINSDIR\rela-maintenance.exe" "${MAINBINARYSRCPATH}"
  ClearErrors
  ExecWait '"$PLUGINSDIR\rela-maintenance.exe" ${mode}' $0
  ${If} ${Errors}
    Abort "Rela network maintenance could not start."
  ${ElseIf} $0 != 0
    Abort "Rela network maintenance failed. Check the service permissions and try again."
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro RelaMaintenance "--installer-stop"
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  Push $0
  ReadEnvStr $0 "RELA_OVERLAY_DIRECTORY"
  ${If} $0 == $INSTDIR
    StrCpy $UpdateMode 1
  ${EndIf}
  Pop $0
  ${If} $UpdateMode = 1
    !insertmacro RelaMaintenance "--installer-stop"
  ${Else}
    !insertmacro RelaMaintenance '--installer-uninstall "$INSTDIR\${MAINBINARYNAME}.exe"'
  ${EndIf}
!macroend

; Windows can't replace or delete a running program, and the recorder keeps
; running after the window closes. So ask it to stop first.
!macro STOP_RECORDER
  ${If} ${FileExists} "$INSTDIR\upto.exe"
    nsExec::Exec '"$INSTDIR\upto.exe" stop'
    Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro STOP_RECORDER
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro STOP_RECORDER
!macroend

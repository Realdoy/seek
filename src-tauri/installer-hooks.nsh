; Seek's installer hooks (Tauri NSIS).
; After installing or updating: tell Windows where Seek is, so it stays
; pickable under Default apps (and keeps working if it is the default).
!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\seek.exe" --register-browser'
!macroend

; Before uninstalling: take Seek out of Windows' list of browsers.
!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\seek.exe" --unregister-browser'
!macroend

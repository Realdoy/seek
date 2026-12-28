; Seek's installer hooks (Tauri NSIS).
; After installing or updating: tell Windows where Seek is, so it stays
; pickable under Default apps (and keeps working if it is the default).
!macro NSIS_HOOK_POSTINSTALL
  ExecWait '"$INSTDIR\seek.exe" --register-browser'
!macroend

; Before uninstalling: take Seek out of Windows' list of browsers.
!macro NSIS_HOOK_PREUNINSTALL
  ExecWait '"$INSTDIR\seek.exe" --unregister-browser'
  ; Websites pinned to the taskbar have their shortcuts here (src/taskbar.rs).
  ; An update keeps them.
  ${If} $UpdateMode <> 1
    RMDir /r "$SMPROGRAMS\Seek sites"
  ${EndIf}
!macroend

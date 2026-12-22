; Windows' "Installed apps" page opens Checkpoint's own uninstall window. The plain
; uninstaller stays next to it: that window runs it, and tools that uninstall without a
; window use it directly.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString" '"$INSTDIR\${MAINBINARYNAME}.exe" --uninstall'
  WriteRegStr SHCTX "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
!macroend

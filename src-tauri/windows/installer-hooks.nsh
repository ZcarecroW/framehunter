; fabula.vision installer hooks (bundle.windows.nsis.installerHooks in tauri.conf.json).
;
; The finish page asks three things and nothing more - everything else is in the app's settings:
;   [x] Create desktop shortcut     (Tauri's own option)
;   [ ] Start with Windows          (same Run value tauri-plugin-autostart reads and writes)
;   [x] Run <app>
; Passive/silent installs (the updater) skip the page: shortcut as Tauri does, autostart unchanged.
;
; Tauri's template (tauri-bundler 2.11 installer.nsi) includes this file before its own defines and
; variables, and inserts NSIS_HOOK_PREFINISHPAGE right before MUI_PAGE_FINISH - so the functions
; live inside that macro, where PRODUCTNAME, MAINBINARYNAME and $PassiveMode already exist.

!include LogicLib.nsh
!include nsDialogs.nsh

!define FABULA_RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define FABULA_APPROVED_KEY "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

!macro NSIS_HOOK_PREFINISHPAGE
  ; MUI's two checkboxes carry our first two options; our LEAVE function acts on all three.
  !undef MUI_FINISHPAGE_SHOWREADME_TEXT
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
  !undef MUI_FINISHPAGE_RUN_FUNCTION
  !define MUI_FINISHPAGE_RUN_TEXT "$(createDesktop)"
  !define MUI_FINISHPAGE_RUN_FUNCTION fabula.Nothing
  !define MUI_FINISHPAGE_SHOWREADME_TEXT "$fabula.AutostartText"
  !define MUI_FINISHPAGE_SHOWREADME_FUNCTION fabula.Nothing
  !define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
  !undef MUI_PAGE_CUSTOMFUNCTION_PRE
  !define MUI_PAGE_CUSTOMFUNCTION_PRE fabula.FinishPre
  !define MUI_PAGE_CUSTOMFUNCTION_SHOW fabula.FinishShow
  !define MUI_PAGE_CUSTOMFUNCTION_LEAVE fabula.FinishLeave

  Var fabula.AutostartText
  Var fabula.ShortcutBox
  Var fabula.AutostartBox
  Var fabula.RunBox

  Function fabula.Nothing
  FunctionEnd

  Function fabula.FinishPre
    ; = Tauri's SkipIfPassive
    ${If} $PassiveMode = 1
    ${OrIf} ${Silent}
      Abort
    ${EndIf}
    ${If} $LANGUAGE = 1031
      StrCpy $fabula.AutostartText "Mit Windows starten"
    ${Else}
      StrCpy $fabula.AutostartText "Start with Windows"
    ${EndIf}
  FunctionEnd

  Function fabula.FinishShow
    ; Third checkbox below MUI's two, same size and spacing (MUI sets no variables we can reach
    ; from here, so find the two boxes as the first Button children of the page dialog).
    ${NSD_CreateCheckbox} 0 0 10 10 "$(MUI_TEXT_FINISH_RUN)"
    Pop $fabula.RunBox
    System::Call "user32::GetParent(p $fabula.RunBox) p.R0"
    FindWindow $fabula.ShortcutBox "Button" "" $R0
    FindWindow $fabula.AutostartBox "Button" "" $R0 $fabula.ShortcutBox
    System::Call "*(i, i, i, i) p.R1"
    System::Call "user32::GetWindowRect(p $fabula.ShortcutBox, p R1)"
    System::Call "user32::MapWindowPoints(p 0, p R0, p R1, i 2)"
    System::Call "*$R1(i .R2, i .R3, i .R4, i .R5)"
    System::Call "user32::GetWindowRect(p $fabula.AutostartBox, p R1)"
    System::Call "user32::MapWindowPoints(p 0, p R0, p R1, i 2)"
    System::Call "*$R1(i, i .R6)"
    System::Free $R1
    IntOp $R7 $R6 - $R3 ; spacing
    IntOp $R7 $R6 + $R7 ; top of the third box
    IntOp $R4 $R4 - $R2 ; width
    IntOp $R5 $R5 - $R3 ; height
    System::Call "user32::SetWindowPos(p $fabula.RunBox, p 0, i R2, i R7, i R4, i R5, i 0x14)" ; NOZORDER|NOACTIVATE
    SetCtlColors $fabula.RunBox "${MUI_TEXTCOLOR}" "${MUI_BGCOLOR}"
    ${NSD_Check} $fabula.RunBox
    ; Reinstall: show the current autostart state.
    ReadRegStr $R0 HKCU "${FABULA_RUN_KEY}" "${PRODUCTNAME}"
    ${If} $R0 != ""
      ${NSD_Check} $fabula.AutostartBox
    ${EndIf}
  FunctionEnd

  Function fabula.FinishLeave
    ${NSD_GetState} $fabula.ShortcutBox $R0
    ${If} $R0 = ${BST_CHECKED}
      Call CreateOrUpdateDesktopShortcut
    ${EndIf}
    ${NSD_GetState} $fabula.AutostartBox $R0
    ${If} $R0 = ${BST_CHECKED}
      ; Exactly what tauri-plugin-autostart writes (auto-launch: value = product name, quoted exe +
      ; the plugin's args: lib.rs passes --autostart - tray apps start hidden with it, others ignore it)
      WriteRegStr HKCU "${FABULA_RUN_KEY}" "${PRODUCTNAME}" '"$INSTDIR\${MAINBINARYNAME}.exe" --autostart'
    ${Else}
      DeleteRegValue HKCU "${FABULA_RUN_KEY}" "${PRODUCTNAME}"
      DeleteRegValue HKCU "${FABULA_APPROVED_KEY}" "${PRODUCTNAME}"
    ${EndIf}
    ${NSD_GetState} $fabula.RunBox $R0
    ${If} $R0 = ${BST_CHECKED}
      Call RunMainBinary
    ${EndIf}
  FunctionEnd
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  ; A real uninstall removes the autostart entry; an update (/UPDATE) keeps it.
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "${FABULA_RUN_KEY}" "${PRODUCTNAME}"
    DeleteRegValue HKCU "${FABULA_APPROVED_KEY}" "${PRODUCTNAME}"
  ${EndIf}
!macroend

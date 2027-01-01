; Copyright 2026 Contextual, Inc. https://agentrq.com
; This notice may not be modified or removed.
; SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

; The setup program names its folder and uninstall entry after the product, so
; an install made while the app was called "AgentRQ Tauri" would stay beside
; this one. Removed first, before this install registers the link scheme its
; uninstaller would otherwise take with it. Its data is shared with this app
; and kept: the uninstaller deletes data only when passed /DELETEAPPDATA.
!macro NSIS_HOOK_PREINSTALL
  Push $R0
  Push $R1
  ReadRegStr $R0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\AgentRQ Tauri" "InstallLocation"
  ; InstallLocation is written quoted.
  StrCpy $R1 $R0 1
  ${If} $R1 == '"'
    StrCpy $R0 $R0 -1 1
  ${EndIf}
  ${If} $R0 != ""
  ${AndIf} ${FileExists} "$R0\uninstall.exe"
    ; _?= runs the uninstaller in place, so ExecWait waits for it.
    ExecWait '"$R0\uninstall.exe" /S _?=$R0'
    Delete "$R0\uninstall.exe"
    RMDir "$R0"
  ${EndIf}
  Pop $R1
  Pop $R0
!macroend

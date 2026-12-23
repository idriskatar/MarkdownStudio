; Markdown Studio - NSIS setup installer (single-file, per-user)
!define APP_NAME "Markdown Studio"
!define APP_EXE "markdown-studio.exe"
!ifndef APP_VERSION
!define APP_VERSION "1.5.0"
!endif
!define APP_PUBLISHER "Idris Katar"
!define APP_UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
!define APP_ICON "icon.ico"

Icon "..\assets\icons\${APP_ICON}"
UninstallIcon "..\assets\icons\${APP_ICON}"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "markdown-studio-${APP_VERSION}-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\${APP_NAME}"
InstallDirRegKey HKCU "${APP_UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user
ShowInstDetails show
ShowUnInstDetails show

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Install (required)" SEC_INSTALL
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "..\target\release\${APP_EXE}"
  File "..\assets\icons\${APP_ICON}"

  ; Start menu + desktop shortcuts (with explicit icon)
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_ICON}" 0
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_ICON}" 0

  ; Registry: Add/Remove Programs + file associations
  WriteRegStr HKCU "${APP_UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${APP_UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_ICON}"
  WriteRegStr HKCU "${APP_UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${APP_UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${APP_UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APP_UNINST_KEY}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegDWORD HKCU "${APP_UNINST_KEY}" "NoModificationWnd" 1

  WriteRegStr HKCU "Software\Classes\.md" "" "MarkdownStudio.Document"
  WriteRegStr HKCU "Software\Classes\.markdown" "" "MarkdownStudio.Document"
  WriteRegStr HKCU "Software\Classes\.mdown" "" "MarkdownStudio.Document"
  WriteRegStr HKCU "Software\Classes\.mkd" "" "MarkdownStudio.Document"
  WriteRegStr HKCU "Software\Classes\MarkdownStudio.Document" "" "Markdown Document"
  WriteRegStr HKCU "Software\Classes\MarkdownStudio.Document\DefaultIcon" "" "$INSTDIR\${APP_ICON},0"
  WriteRegStr HKCU "Software\Classes\MarkdownStudio.Document\shell\open\command" "" "$\"$INSTDIR\${APP_EXE}$\" $\"%1$\""

  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${APP_ICON}"
  Delete "$INSTDIR\Uninstall.exe"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${APP_UNINST_KEY}"
  DeleteRegKey HKCU "Software\Classes\MarkdownStudio.Document"
SectionEnd

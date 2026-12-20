Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
!define APP "FolioQuest"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\FolioQuest"
!define SOURCE "..\dist\FolioQuest"
Name "${APP}"
OutFile "..\dist\folioquest-windows-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\FolioQuest"
SetCompressor /SOLID lzma
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "FolioQuest installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "FolioQuest contributors"
!define MUI_ICON "..\assets\folioquest.ico"
!define MUI_UNICON "..\assets\folioquest.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\FolioQuest.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP "FolioQuest requires 64-bit Windows."
    Abort
  ${EndIf}
FunctionEnd

Section "FolioQuest"
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File "${SOURCE}\FolioQuest.exe"
  File "${SOURCE}\pdfium.dll"
  File "${SOURCE}\Cargo.lock"
  File "${SOURCE}\README.md"
  File "${SOURCE}\LICENSE.txt"
  File "${SOURCE}\CHECKS.md"
  File "${SOURCE}\NOTICE.txt"
  File "${SOURCE}\Google-Sans-OFL.txt"
  File "${SOURCE}\Lucide-LICENSE.txt"
  SetOutPath "$INSTDIR\Phone Library"
  File "${SOURCE}\Phone Library\*.cmd"
  File "${SOURCE}\Phone Library\*.md"
  File "${SOURCE}\Phone Library\library.py"
  File "${SOURCE}\Phone Library\opentunnel.mjs"
  SetOutPath "$INSTDIR\PDFium-licenses"
  File "${SOURCE}\PDFium-licenses\pypdfium2-*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\FolioQuest.lnk" "$INSTDIR\FolioQuest.exe"
  CreateShortcut "$DESKTOP\FolioQuest.lnk" "$INSTDIR\FolioQuest.exe"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\FolioQuest.exe"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\FolioQuest.lnk"
  Delete "$DESKTOP\FolioQuest.lnk"
  Delete "$INSTDIR\FolioQuest.exe"
  Delete "$INSTDIR\pdfium.dll"
  Delete "$INSTDIR\Cargo.lock"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\CHECKS.md"
  Delete "$INSTDIR\NOTICE.txt"
  Delete "$INSTDIR\Google-Sans-OFL.txt"
  Delete "$INSTDIR\Lucide-LICENSE.txt"
  Delete "$INSTDIR\Phone Library\Start Library.cmd"
  Delete "$INSTDIR\Phone Library\Stop Library.cmd"
  Delete "$INSTDIR\Phone Library\Start OpenTunnel.cmd"
  Delete "$INSTDIR\Phone Library\library.py"
  Delete "$INSTDIR\Phone Library\opentunnel.mjs"
  Delete "$INSTDIR\Phone Library\README.md"
  Delete "$INSTDIR\Phone Library\Android.md"
  RMDir "$INSTDIR\Phone Library"
  Delete "$INSTDIR\PDFium-licenses\pypdfium2-*.txt"
  RMDir "$INSTDIR\PDFium-licenses"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd

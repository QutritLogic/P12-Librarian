; Windows installer for P12 Librarian (the app drawn with egui), built by packaging/windows/build.sh
; with makensis -DVERSION=... -DSTAGE=... -DICON=... -DOUTFILE=...
;
; It installs for the current user only, without administrator rights, in the same folder and under
; the same uninstall entry as the earlier installers, so it replaces an installed earlier version.
; Settings, tags and backups are kept, both when installing over an earlier version and when
; uninstalling.

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma
RequestExecutionLevel user

!define PRODUCT "P12 Librarian"
!define EXE "p12-librarian.exe"
!define PUBLISHER "Daniel Sandberg"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${PRODUCT}"
; Written by the earlier (Tauri) installers.
!define OLDKEY "Software\${PUBLISHER}\${PRODUCT}"

Name "${PRODUCT}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\${PRODUCT}"
BrandingText "${PRODUCT} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${PRODUCT} installer"
VIAddVersionKey "CompanyName" "${PUBLISHER}"
VIAddVersionKey "LegalCopyright" "Copyright (c) 2026 ${PUBLISHER}. MIT License."

!include "MUI2.nsh"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${STAGE}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\${EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Start ${PRODUCT}"
!insertmacro MUI_PAGE_FINISH

!define MUI_UNCONFIRMPAGE_TEXT_TOP "${PRODUCT} will be removed from the folder below. Your settings, tags and backups are kept."
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; Install over an installed version, in its folder: this installer's, or the earlier one's.
Function .onInit
  ReadRegStr $0 HKCU "${UNINSTKEY}" ""
  StrCmp $0 "" 0 found
  ReadRegStr $0 HKCU "${OLDKEY}" ""
  StrCmp $0 "" done
  found:
  StrCpy $INSTDIR $0
  done:
FunctionEnd

Section "Install"
  SetOutPath "$INSTDIR"

  ; The app can't be replaced while it's running.
  running:
  IfFileExists "$INSTDIR\${EXE}" 0 install
  Delete "$INSTDIR\${EXE}"
  IfFileExists "$INSTDIR\${EXE}" 0 install
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "${PRODUCT} is running. Close it, then choose Retry." /SD IDCANCEL IDRETRY running
  Abort "${PRODUCT} is running."
  install:

  File "${STAGE}\${EXE}"
  File "${STAGE}\LICENSE"
  File "${STAGE}\DISCLAIMER.md"
  File "${STAGE}\THIRD-PARTY-NOTICES.md"
  SetOutPath "$INSTDIR\licenses"
  File "${STAGE}\licenses\rust.md"
  Delete "$INSTDIR\licenses\javascript.md"
  SetOutPath "$INSTDIR\fonts"
  File "${STAGE}\fonts\*.*"
  SetOutPath "$INSTDIR"

  ; The earlier version kept the user guide here; this one has it built in.
  Delete "$INSTDIR\resources\user-guide.pdf"
  RMDir "$INSTDIR\resources"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${PRODUCT}.lnk" "$INSTDIR\${EXE}"

  WriteRegStr HKCU "${UNINSTKEY}" "" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTKEY}" "URLInfoAbout" "https://qutrit.se/p12-librarian/"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "${UNINSTKEY}" "MainBinaryName" "${EXE}"
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  SectionGetSize 0 $0
  WriteRegDWORD HKCU "${UNINSTKEY}" "EstimatedSize" $0
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\DISCLAIMER.md"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.md"
  Delete "$INSTDIR\licenses\rust.md"
  Delete "$INSTDIR\licenses\javascript.md"
  RMDir "$INSTDIR\licenses"
  Delete "$INSTDIR\fonts\FiraCode-OFL.txt"
  Delete "$INSTDIR\fonts\JetBrainsMono-OFL.txt"
  Delete "$INSTDIR\fonts\Hack-LICENSE.md"
  RMDir "$INSTDIR\fonts"
  Delete "$INSTDIR\resources\user-guide.pdf"
  RMDir "$INSTDIR\resources"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\${PRODUCT}.lnk"
  Delete "$DESKTOP\${PRODUCT}.lnk"

  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "${OLDKEY}"
  DeleteRegKey /ifempty HKCU "Software\${PUBLISHER}"
SectionEnd

Unicode true
!include "MUI2.nsh"

!ifndef VERSION
  !error "Pass -DVERSION=<major.minor.patch>"
!endif
!ifndef BINARY
  !error "Pass -DBINARY=<path-to-x64-exe>"
!endif
!ifndef ICON
  !error "Pass -DICON=<path-to-icon.ico>"
!endif
!ifndef OUTPUT
  !error "Pass -DOUTPUT=<path-to-installer.exe>"
!endif

!define PRODUCT_NAME "Grunt Bone"
!define PRODUCT_PUBLISHER "Grunt Bone"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\GruntBone"

Name "${PRODUCT_NAME} ${VERSION}"
Caption "${PRODUCT_NAME} ${VERSION} Setup"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Grunt Bone"
InstallDirRegKey HKCU "Software\GruntBone" "InstallDir"
RequestExecutionLevel user
SilentInstall normal
SilentUninstall normal
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${PRODUCT_NAME}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "FileDescription" "${PRODUCT_NAME} installer"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "CompanyName" "${PRODUCT_PUBLISHER}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "Copyright Grunt Bone contributors"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\grunt-bone-rs.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Grunt Bone"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Grunt Bone" SecMain
  SectionIn RO
  SetShellVarContext current
  SetOutPath "$INSTDIR"
  File /oname=grunt-bone-rs.exe "${BINARY}"
  File "../../LICENSE-MIT"
  File "../../LICENSE-APACHE"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Grunt Bone"
  CreateShortcut "$SMPROGRAMS\Grunt Bone\Grunt Bone.lnk" "$INSTDIR\grunt-bone-rs.exe" "" "$INSTDIR\grunt-bone-rs.exe" 0
  CreateShortcut "$SMPROGRAMS\Grunt Bone\Uninstall Grunt Bone.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\GruntBone" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${PRODUCT_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PRODUCT_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\grunt-bone-rs.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  Delete "$SMPROGRAMS\Grunt Bone\Grunt Bone.lnk"
  Delete "$SMPROGRAMS\Grunt Bone\Uninstall Grunt Bone.lnk"
  RMDir "$SMPROGRAMS\Grunt Bone"

  Delete "$INSTDIR\grunt-bone-rs.exe"
  Delete "$INSTDIR\LICENSE-MIT"
  Delete "$INSTDIR\LICENSE-APACHE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\GruntBone"
SectionEnd

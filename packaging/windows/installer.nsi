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
!ifndef ORT_LIB_DIR
  !error "Pass -DORT_LIB_DIR=<path-to-onnxruntime-lib-directory>"
!endif
!ifndef LICENSE_DIR
  !error "Pass -DLICENSE_DIR=<path-to-project-licenses>"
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
  File "${ORT_LIB_DIR}\onnxruntime.dll"
  File "${ORT_LIB_DIR}\onnxruntime_providers_shared.dll"
  File /oname=LICENSE-ONNXRUNTIME "${ORT_LIB_DIR}\..\LICENSE"
  File /oname=ThirdPartyNotices-ONNXRUNTIME.txt "${ORT_LIB_DIR}\..\ThirdPartyNotices.txt"
  File "${LICENSE_DIR}\LICENSE-MIT"
  File "${LICENSE_DIR}\LICENSE-APACHE"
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
  Delete "$INSTDIR\onnxruntime.dll"
  Delete "$INSTDIR\onnxruntime_providers_shared.dll"
  Delete "$INSTDIR\LICENSE-ONNXRUNTIME"
  Delete "$INSTDIR\ThirdPartyNotices-ONNXRUNTIME.txt"
  Delete "$INSTDIR\LICENSE-MIT"
  Delete "$INSTDIR\LICENSE-APACHE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\GruntBone"
SectionEnd

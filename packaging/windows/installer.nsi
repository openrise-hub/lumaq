!include "MUI2.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "0.2.0"
!endif

Name "Lumaq"
OutFile "..\..\release-artifacts\Lumaq_${APP_VERSION}_windows_x64_setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Lumaq"
InstallDirRegKey HKCU "Software\Lumaq" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!define MUI_ICON "..\..\assets\icons\icon.ico"
!define MUI_UNICON "..\..\assets\icons\icon.ico"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\lumaq.exe"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Lumaq" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "..\..\target\release\lumaq.exe"
  File "..\..\assets\icons\icon.ico"

  WriteRegStr HKCU "Software\Lumaq" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumaq" "DisplayName" "Lumaq"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumaq" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumaq" "Publisher" "OpenRise Hub"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumaq" "DisplayIcon" "$INSTDIR\icon.ico"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumaq" "UninstallString" '"$INSTDIR\uninstall.exe"'

  CreateDirectory "$SMPROGRAMS\Lumaq"
  CreateShortcut "$SMPROGRAMS\Lumaq\Lumaq.lnk" "$INSTDIR\lumaq.exe" "" "$INSTDIR\icon.ico"
  CreateShortcut "$DESKTOP\Lumaq.lnk" "$INSTDIR\lumaq.exe" "" "$INSTDIR\icon.ico"

  WriteUninstaller "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Lumaq\Lumaq.lnk"
  RMDir "$SMPROGRAMS\Lumaq"
  Delete "$DESKTOP\Lumaq.lnk"
  Delete "$INSTDIR\lumaq.exe"
  Delete "$INSTDIR\icon.ico"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lumaq"
  DeleteRegKey HKCU "Software\Lumaq"
SectionEnd

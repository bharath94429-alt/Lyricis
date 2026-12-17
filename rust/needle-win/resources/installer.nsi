Unicode True
!include "MUI2.nsh"
!include "x64.nsh"

!ifndef EXE_PATH
  !define EXE_PATH "Lyricis.exe"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "Lyricis-Windows-Setup.exe"
!endif

Name "Lyricis"
OutFile "${OUT_FILE}"
InstallDir "$PROGRAMFILES64\Lyricis"
InstallDirRegKey HKCU "Software\Lyricis" "InstallDir"
RequestExecutionLevel admin
ShowInstDetails show
ShowUnInstDetails show

VIProductVersion "1.7.0.0"
VIAddVersionKey "ProductName" "Lyricis"
VIAddVersionKey "CompanyName" "Lyricis"
VIAddVersionKey "FileDescription" "Lyricis Setup Installer"
VIAddVersionKey "FileVersion" "1.7.0.0"
VIAddVersionKey "ProductVersion" "1.7.0.0"

!define MUI_ABORTWARNING
!define MUI_ICON "Lyricis.ico"
!define MUI_UNICON "Lyricis.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Lyricis.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch Lyricis now"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Function .onInit
  ${If} ${RunningX64}
    SetRegView 64
  ${EndIf}
FunctionEnd

Section "Lyricis (Core Application)" SecCore
  SectionIn RO
  SetOutPath "$INSTDIR"
  File /oname=Lyricis.exe "${EXE_PATH}"

  WriteRegStr HKCU "Software\Lyricis" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis" "DisplayName" "Lyricis"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis" "DisplayVersion" "1.7.0"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis" "Publisher" "Lyricis"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis" "DisplayIcon" "$INSTDIR\Lyricis.exe"
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis" "NoRepair" 1

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Lyricis"
  CreateShortcut "$SMPROGRAMS\Lyricis\Lyricis.lnk" "$INSTDIR\Lyricis.exe"
  CreateShortcut "$SMPROGRAMS\Lyricis\Uninstall Lyricis.lnk" "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Desktop Shortcut" SecDesktop
  CreateShortcut "$DESKTOP\Lyricis.lnk" "$INSTDIR\Lyricis.exe"
SectionEnd

Section /o "Start Automatically with Windows" SecStartup
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Lyricis" '"$INSTDIR\Lyricis.exe"'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "Installs the pure-Rust Lyricis executable (Direct3D 11, DirectComposition, SMTC, and WASAPI)."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Adds a Lyricis shortcut on your Windows Desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecStartup} "Registers Lyricis to start automatically when you sign in to Windows."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

Section "Uninstall"
  SetRegView 64
  Delete "$DESKTOP\Lyricis.lnk"
  Delete "$SMPROGRAMS\Lyricis\Lyricis.lnk"
  Delete "$SMPROGRAMS\Lyricis\Uninstall Lyricis.lnk"
  RMDir "$SMPROGRAMS\Lyricis"

  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Lyricis"
  DeleteRegKey HKCU "Software\Lyricis"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Lyricis"

  Delete "$INSTDIR\Lyricis.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd

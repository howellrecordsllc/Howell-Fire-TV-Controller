Target amd64-unicode
Unicode True
!include "MUI2.nsh"
Name "Howell Fire TV Controller"
OutFile "../../Howell-Fire-TV-Controller-1.0.0-x64-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Howell Fire TV Controller"
RequestExecutionLevel user
SetCompressor /SOLID lzma
SetCompressorDictSize 24
ManifestDPIAware true
BrandingText "Howell Family  /  Version 1.0.0"
ShowInstDetails nevershow
ShowUninstDetails nevershow
VIProductVersion "1.0.0.0"
VIAddVersionKey /LANG=1033 "ProductName" "Howell Fire TV Controller"
VIAddVersionKey /LANG=1033 "CompanyName" "Howell Family"
VIAddVersionKey /LANG=1033 "FileDescription" "Howell Fire TV Controller 1.0.0 Setup"
VIAddVersionKey /LANG=1033 "FileVersion" "1.0.0"
VIAddVersionKey /LANG=1033 "ProductVersion" "1.0.0"
VIAddVersionKey /LANG=1033 "LegalCopyright" "© Howell Family 2026"
!define APP "Howell Fire TV Controller"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\HowellFireTVController"
!define PAYLOAD "..\src-tauri\target\x86_64-pc-windows-gnu\release"
!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "welcome.bmp"
!define MUI_WELCOMEPAGE_TITLE "Howell Fire TV Controller"
!define MUI_WELCOMEPAGE_TEXT "Install Howell Fire TV Controller 1.0.0 for Windows 11 x64 on this account.$\r$\n$\r$\nClose any previous copy before installing. Open Themes to customize your colors and room names.$\r$\n$\r$\nAfter setup, choose a room and verify the TV. Nothing is installed on your Fire TV."
!define MUI_WELCOMEPAGE_BUTTON "Install"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\HowellFireTV.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open the controller"
!define MUI_FINISHPAGE_TEXT "Your remote is ready to set up. Check the current IP address on the selected Fire TV before connecting."
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH
!insertmacro MUI_LANGUAGE "English"

Section "Controller"
 SetShellVarContext current
 SetRegView 64
 SetOutPath "$INSTDIR"
 SetOverwrite on
 File /oname=HowellFireTV.exe "${PAYLOAD}\howell-fire-tv.exe"
 File "${PAYLOAD}\WebView2Loader.dll"
 File "..\THIRD-PARTY.txt"
 File "..\Quick-Start.txt"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
 CreateShortcut "$DESKTOP\${APP}.lnk" "$INSTDIR\HowellFireTV.exe"
 CreateShortcut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\HowellFireTV.exe"
 WriteRegStr HKCU "${APPKEY}" "DisplayName" "${APP}"
 WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "1.0.0"
 WriteRegStr HKCU "${APPKEY}" "Publisher" "Howell Family"
 WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
 WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\HowellFireTV.exe"
 WriteRegStr HKCU "${APPKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
 WriteRegStr HKCU "${APPKEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
 WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
 WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
 WriteRegDWORD HKCU "${APPKEY}" "EstimatedSize" 14500
SectionEnd

Section "Uninstall"
 SetShellVarContext current
 SetRegView 64
 Delete "$DESKTOP\${APP}.lnk"
 Delete "$SMPROGRAMS\${APP}.lnk"
 Delete "$INSTDIR\HowellFireTV.exe"
 Delete "$INSTDIR\WebView2Loader.dll"
 Delete "$INSTDIR\THIRD-PARTY.txt"
 Delete "$INSTDIR\Quick-Start.txt"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
 DeleteRegKey HKCU "${APPKEY}"
SectionEnd

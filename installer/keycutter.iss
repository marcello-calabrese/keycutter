; Inno Setup script for Key Cutter. It needs a release build first: cargo build --release
; Build the installer with Inno Setup's command-line compiler (ISCC.exe), for example:
;   ISCC.exe installer\keycutter.iss
; If your release build is somewhere else, pass its folder:
;   ISCC.exe /DBuildFolder="D:\path\to\release" installer\keycutter.iss

#define MyAppName "Key Cutter"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "Marcello Dichiera"
#define MyAppExe "keycutter.exe"
; Where cargo puts the release build. The default is the project's own target folder.
#ifndef BuildFolder
  #define BuildFolder "..\target\release"
#endif

[Setup]
; Keeps the same identity across versions, so an update replaces the old one.
AppId={{5DA5D270-A9A2-4FF4-86CB-1FBED1EB2956}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
OutputDir=output
OutputBaseFilename=KeyCutter-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
UninstallDisplayIcon={app}\{#MyAppExe}
CloseApplications=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#BuildFolder}\{#MyAppExe}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExe}"; Description: "Start {#MyAppName}"; Flags: nowait postinstall skipifsilent

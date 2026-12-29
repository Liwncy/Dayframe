#define MyAppName "Dayframe"
#define MyAppPublisher "Dayframe"
#define MyAppExeName "Dayframe.exe"

#ifndef MyAppVersion
  #define MyAppVersion "0.4.0"
#endif

[Setup]
AppId={{2D7EBD1A-5D02-4AA8-9A16-B2A1D8B42DB5}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\Dayframe
DefaultGroupName={#MyAppName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Dayframe-{#MyAppVersion}-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\assets\dayframe.ico
PrivilegesRequired=lowest
UninstallDisplayIcon={app}\{#MyAppExeName}

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\dayframe.exe"; DestDir: "{app}"; DestName: "Dayframe.exe"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\SECURITY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\widgets.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "..\docs\release-notes-{#MyAppVersion}.md"; DestDir: "{app}\docs"; Flags: ignoreversion

[Icons]
Name: "{group}\Dayframe"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\Dayframe"; Filename: "{app}\{#MyAppExeName}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "启动 Dayframe"; Flags: nowait postinstall skipifsilent

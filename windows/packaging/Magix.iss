; Magix Windows Installer Script (Inno Setup 6)
; Targets: releases/windows/Magix-Setup-1.0.0.exe

#define MyAppName "Magix"
#ifndef MyAppVersion
  #define MyAppVersion "1.0.0"
#endif
#define MyAppPublisher "Magix"
#define MyAppExeName "freefall-windows.exe"
#ifndef ExeSource
  #define ExeSource "..\target\x86_64-pc-windows-gnullvm\release\freefall-windows.exe"
#endif

[Setup]
AppId={{B8E4A7D2-5C3F-4F9A-9D1E-6C4A2F8B1001}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
SetupIconFile=..\..\assets\brand\windows\magix.ico
UninstallDisplayIcon={app}\magix.ico
UninstallDisplayName={#MyAppName} {#MyAppVersion}
OutputDir=..\..\releases\windows
OutputBaseFilename=Magix-Setup-{#MyAppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#ExeSource}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\..\assets\brand\windows\magix.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\brain\*"; DestDir: "{app}\brain"; Flags: ignoreversion recursesubdirs createallsubdirs; Excludes: "__pycache__,__pycache__\*,*.pyc,*.pyo,.pytest_cache,.pytest_cache\*,.mypy_cache,.mypy_cache\*,.ruff_cache,.ruff_cache\*,.scratch,.scratch\*,.venv,.venv\*"

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\magix.ico"; Comment: "Launch {#MyAppName} HUD Assistant"
Name: "{group}\{#MyAppName} Diagnostics"; Filename: "cmd.exe"; Parameters: "/k """"{app}\{#MyAppExeName}"" doctor"""; IconFilename: "{app}\magix.ico"; Comment: "Run {#MyAppName} diagnostics"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"; IconFilename: "{app}\magix.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\magix.ico"; Tasks: desktopicon; Comment: "Launch {#MyAppName} HUD Assistant"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\brain"

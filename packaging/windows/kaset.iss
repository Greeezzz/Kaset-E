; Installer Windows Kaset (Inno Setup 6)
; Penggunaan CLI:
;   iscc /DMyAppVersion=1.0.1 /DMyAppExePath=..\..\target\release\kaset-desktop.exe packaging/windows/kaset.iss

#ifndef MyAppVersion
  #define MyAppVersion "1.1.1"
#endif

#ifndef MyAppExePath
  #define MyAppExePath "..\..\target\release\kaset-desktop.exe"
#endif

#define MyAppName "Kaset"
#define MyAppPublisher "Kaset"
#define MyAppURL "https://github.com/Greeezzz/Kaset-E"
#define MyAppExeName "kaset-desktop.exe"

[Setup]
AppId={{7C8A9F42-5E1B-4A3D-9B6C-2F4E8D1A3C50}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
; Per-user install ke %LocalAppData%\Programs\Kaset tanpa prompt UAC Admin.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
OutputDir=dist
OutputBaseFilename=Kaset-Setup-{#MyAppVersion}-x64
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
CloseApplications=yes
DisableProgramGroupPage=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MyAppExePath}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{autoprograms}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

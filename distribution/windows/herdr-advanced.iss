; Herdr Advanced for one Windows user, beside the official Herdr.
; Build: scripts\installer-windows.ps1
#ifndef AppVersion
  #error Pass /DAppVersion, /DExe and /DOut (scripts\installer-windows.ps1 does)
#endif

[Setup]
AppId={{7D0C2B4E-5B0B-4F0B-9C55-0A3E6B8B6F21}
AppName=Herdr Advanced
AppVersion={#AppVersion}
AppPublisher=jund-fauz
AppPublisherURL=https://github.com/jund-fauz/herdr-app
DefaultDirName={localappdata}\Programs\herdr-advanced
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
LicenseFile=..\..\LICENSE
SetupIconFile=..\..\assets\icons\herdr-app.ico
UninstallDisplayIcon={app}\herdr-advanced.exe
OutputDir={#Out}
OutputBaseFilename=HerdrAdvanced-Setup-{#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: desktopicon; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "herdr-advanced.exe"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\THIRD-PARTY-NOTICES"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Herdr Advanced"; Filename: "{app}\herdr-advanced.exe"; WorkingDir: "{%USERPROFILE}"; AppUserModelID: "dev.jundfauz.herdr-advanced"
Name: "{userdesktop}\Herdr Advanced"; Filename: "{app}\herdr-advanced.exe"; WorkingDir: "{%USERPROFILE}"; AppUserModelID: "dev.jundfauz.herdr-advanced"; Tasks: desktopicon

[Run]
Filename: "{app}\herdr-advanced.exe"; Description: "{cm:LaunchProgram,Herdr Advanced}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Claude Code and Codex must not keep calling a hook that's gone.
Filename: "{app}\herdr-advanced.exe"; Parameters: "resume-hook --remove"; Flags: runhidden; RunOnceId: "RemoveAgentHooks"
; AuroraMP Windows installer (Inno Setup 6)
; Compile with: ISCC.exe /DAppVersion=<version> /O<output-dir> packaging\windows\auroramp.iss

#ifndef AppVersion
  #error AppVersion must be supplied via /DAppVersion=<version>
#endif

#ifndef IconFile
  #define IconFile AddBackslash(SourcePath) + "..\..\dist\auroramp.ico"
#endif

[Setup]
AppId={{c1e7a4b2-6f3d-4d9a-8e51-2b7c9f0a6d34}
AppName=AuroraMP
AppVersion={#AppVersion}
AppVerName=AuroraMP {#AppVersion}
AppPublisher=m1nem
AppPublisherURL=https://github.com/m1nem/aurora-desktop
AppSupportURL=https://github.com/m1nem/aurora-desktop/issues
DefaultDirName={autopf}\AuroraMP
DefaultGroupName=AuroraMP
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\..\dist
OutputBaseFilename=auroramp-{#AppVersion}-windows-x86_64-setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\auroramp.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\..\dist\auroramp\auroramp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\AuroraMP"; Filename: "{app}\auroramp.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\AuroraMP"; Filename: "{app}\auroramp.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\auroramp.exe"; Description: "{cm:LaunchProgram,AuroraMP}"; Flags: nowait postinstall skipifsilent

; AuroraMP Windows installer (Inno Setup 6)
; Compile with: ISCC.exe /DAppVersion=<version> /O<output-dir> packaging\windows\auroramp.iss

#ifndef AppVersion
  #error AppVersion must be supplied via /DAppVersion=<version>
#endif

#ifndef IconFile
  #define IconFile AddBackslash(SourcePath) + "auroramp.ico"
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
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\..\dist\auroramp\auroramp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\AuroraMP"; Filename: "{app}\auroramp.exe"; WorkingDir: "{app}"; IconFilename: "{app}\auroramp.exe"; AppUserModelID: "app.auroramp.desktop"
Name: "{autodesktop}\AuroraMP"; Filename: "{app}\auroramp.exe"; WorkingDir: "{app}"; IconFilename: "{app}\auroramp.exe"; AppUserModelID: "app.auroramp.desktop"; Tasks: desktopicon

[Run]
Filename: "{app}\auroramp.exe"; Description: "{cm:LaunchProgram,AuroraMP}"; Flags: nowait postinstall skipifsilent

[Code]
const
  LegacyUninstallSubKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall';
  CurrentInnoUninstallKey = '{c1e7a4b2-6f3d-4d9a-8e51-2b7c9f0a6d34}_is1';

var
  LegacyCleanupDone: Boolean;
  LegacyBackupRoot: String;

function NormalizeDir(const Path: String): String;
var
  Value: String;
begin
  Value := Trim(Path);
  if (Length(Value) >= 2) and (Value[1] = '"') and (Value[Length(Value)] = '"') then
    Value := Copy(Value, 2, Length(Value) - 2);
  while (Length(Value) > 1) and (Value[Length(Value)] = '\') do
    Value := Copy(Value, 1, Length(Value) - 1);
  Result := Value;
end;

function ExtractGuid(const Value: String): String;
var
  StartPos, EndPos: Integer;
begin
  Result := '';
  StartPos := Pos('{', Value);
  if StartPos = 0 then
    Exit;
  EndPos := Pos('}', Copy(Value, StartPos, Length(Value)));
  if EndPos = 0 then
    Exit;
  Result := Copy(Value, StartPos, EndPos);
end;

function ExtractCommandExe(const Command: String): String;
var
  Value: String;
  QuotePos, SpacePos: Integer;
begin
  Value := Trim(Command);
  if Length(Value) = 0 then
  begin
    Result := '';
    Exit;
  end;
  if Value[1] = '"' then
  begin
    QuotePos := Pos('"', Copy(Value, 2, Length(Value)));
    if QuotePos > 1 then
      Result := Copy(Value, 2, QuotePos - 1)
    else
      Result := NormalizeDir(Value);
  end
  else
  begin
    SpacePos := Pos(' /', Value);
    if SpacePos > 0 then
      Value := Copy(Value, 1, SpacePos - 1);
    Result := NormalizeDir(Value);
  end;
end;

function IsCurrentInnoEntry(const KeyName, UninstallString, QuietUninstallString: String): Boolean;
var
  Commands: String;
begin
  Commands := Lowercase(UninstallString + ' ' + QuietUninstallString);
  Result := (CompareText(KeyName, CurrentInnoUninstallKey) = 0)
    or (Pos('unins000.exe', Commands) > 0);
end;

function IsLegacyTauriEntry(const KeyName, DisplayName, Publisher, InstallLocation, DisplayIcon, UninstallString, QuietUninstallString: String): Boolean;
var
  Blob: String;
begin
  Result := False;
  if IsCurrentInnoEntry(KeyName, UninstallString, QuietUninstallString) then
    Exit;
  Blob := Lowercase(DisplayName + '|' + Publisher + '|' + InstallLocation + '|' + DisplayIcon + '|' + UninstallString + '|' + QuietUninstallString);
  if (CompareText(Trim(DisplayName), 'AuroraMP') = 0)
    or (Pos('auroramp', Blob) > 0)
    or (Pos('aurora-desktop', Blob) > 0)
    or (Pos('app.auroramp', Blob) > 0)
    or (CompareText(Trim(Publisher), 'auroramp') = 0)
    or (Pos('\aurora.exe', Blob) > 0) then
    Result := True;
end;

procedure StopAuroraProcesses();
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM aurora.exe /T', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM auroramp.exe /T', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(400);
end;

function CopyTree(const SourceDir, DestDir: String): Boolean;
var
  Params: String;
  Code: Integer;
begin
  Result := True;
  if (SourceDir = '') or (DestDir = '') or (not DirExists(SourceDir)) then
    Exit;
  Params := '"' + NormalizeDir(SourceDir) + '" "' + NormalizeDir(DestDir) + '" /E /COPY:DAT /R:1 /W:1 /NFL /NDL /NJH /NJS /NP';
  Exec(ExpandConstant('{sys}\robocopy.exe'), Params, '', SW_HIDE, ewWaitUntilTerminated, Code);
  if Code >= 8 then
    Result := False;
end;

procedure BackupLegacyUserData();
begin
  LegacyBackupRoot := ExpandConstant('{tmp}\auroramp-legacy-userdata-backup');
  if DirExists(LegacyBackupRoot) then
    DelTree(LegacyBackupRoot, True, True, True);
  ForceDirectories(LegacyBackupRoot);
  CopyTree(ExpandConstant('{userappdata}\aurora-desktop'), LegacyBackupRoot + '\roaming-aurora-desktop');
  CopyTree(ExpandConstant('{localappdata}\aurora-desktop'), LegacyBackupRoot + '\local-aurora-desktop');
  CopyTree(ExpandConstant('{localappdata}\app.auroramp.desktop'), LegacyBackupRoot + '\local-app.auroramp.desktop');
  CopyTree(ExpandConstant('{userappdata}\aurora'), LegacyBackupRoot + '\roaming-aurora');
  CopyTree(ExpandConstant('{localappdata}\aurora'), LegacyBackupRoot + '\local-aurora');
end;

procedure RestoreLegacyUserData();
begin
  if (LegacyBackupRoot = '') or (not DirExists(LegacyBackupRoot)) then
    Exit;
  CopyTree(LegacyBackupRoot + '\roaming-aurora-desktop', ExpandConstant('{userappdata}\aurora-desktop'));
  CopyTree(LegacyBackupRoot + '\local-aurora-desktop', ExpandConstant('{localappdata}\aurora-desktop'));
  CopyTree(LegacyBackupRoot + '\local-app.auroramp.desktop', ExpandConstant('{localappdata}\app.auroramp.desktop'));
  CopyTree(LegacyBackupRoot + '\roaming-aurora', ExpandConstant('{userappdata}\aurora'));
  CopyTree(LegacyBackupRoot + '\local-aurora', ExpandConstant('{localappdata}\aurora'));
  DelTree(LegacyBackupRoot, True, True, True);
  LegacyBackupRoot := '';
end;

procedure UninstallLegacyNsis(const UninstallExe, InstallDir: String);
var
  Code: Integer;
  ExePath, Dir, Params: String;
begin
  Dir := NormalizeDir(InstallDir);
  ExePath := NormalizeDir(UninstallExe);
  if (ExePath = '') and (Dir <> '') then
    ExePath := Dir + '\uninstall.exe';
  if ExePath = '' then
    Exit;
  if Dir = '' then
    Dir := ExtractFileDir(ExePath);

  if FileExists(ExePath) then
  begin
    { _?= must be the final argument so NSIS runs the uninstaller in place and
      waits synchronously instead of re-launching itself from a temp folder. }
    Params := '/S _?=' + Dir;
    Exec(ExePath, Params, Dir, SW_HIDE, ewWaitUntilTerminated, Code);
    Sleep(500);
    if FileExists(ExePath) then
      DeleteFile(ExePath);
  end;

  { Remove only known legacy binaries and the now-empty install directory.
    User data lives elsewhere and is never touched here. }
  if Dir <> '' then
  begin
    if FileExists(Dir + '\uninstall.exe') then
      DeleteFile(Dir + '\uninstall.exe');
    if FileExists(Dir + '\aurora.exe') then
      DeleteFile(Dir + '\aurora.exe');
    RemoveDir(Dir);
  end;
end;

procedure UninstallLegacyMsi(const KeyName, UninstallString, InstallLocation: String);
var
  ProductCode, Dir: String;
  Code: Integer;
begin
  ProductCode := '';
  if (Length(KeyName) > 0) and (KeyName[1] = '{') then
    ProductCode := KeyName
  else
    ProductCode := ExtractGuid(UninstallString);
  if ProductCode <> '' then
  begin
    Exec(ExpandConstant('{sys}\msiexec.exe'), '/x ' + ProductCode + ' /qn /norestart', '', SW_HIDE, ewWaitUntilTerminated, Code);
    Sleep(500);
  end;
  Dir := NormalizeDir(InstallLocation);
  if Dir <> '' then
    RemoveDir(Dir);
end;

procedure DeleteLegacyRegistryEntry(RootKey: Integer; const KeyName: String);
begin
  if RegKeyExists(RootKey, LegacyUninstallSubKey + '\' + KeyName) then
    RegDeleteKeyIncludingSubkeys(RootKey, LegacyUninstallSubKey + '\' + KeyName);
end;

function LegacyEntryMatches(RootKey: Integer; const KeyName: String): Boolean;
var
  KeyPath, DisplayName, Publisher, InstallLocation, DisplayIcon, UninstallString, QuietUninstallString: String;
begin
  KeyPath := LegacyUninstallSubKey + '\' + KeyName;
  DisplayName := ''; Publisher := ''; InstallLocation := ''; DisplayIcon := '';
  UninstallString := ''; QuietUninstallString := '';
  RegQueryStringValue(RootKey, KeyPath, 'DisplayName', DisplayName);
  RegQueryStringValue(RootKey, KeyPath, 'Publisher', Publisher);
  RegQueryStringValue(RootKey, KeyPath, 'InstallLocation', InstallLocation);
  RegQueryStringValue(RootKey, KeyPath, 'DisplayIcon', DisplayIcon);
  RegQueryStringValue(RootKey, KeyPath, 'UninstallString', UninstallString);
  RegQueryStringValue(RootKey, KeyPath, 'QuietUninstallString', QuietUninstallString);
  Result := IsLegacyTauriEntry(KeyName, DisplayName, Publisher, InstallLocation, DisplayIcon, UninstallString, QuietUninstallString);
end;

procedure CleanupLegacyTauri();
var
  Roots: array[0..5] of Integer;
  RootNames: array[0..5] of String;
  RootIndex, Index: Integer;
  Names: TArrayOfString;
  KeyName, KeyPath, DisplayName, InstallLocation, DisplayIcon, UninstallString, QuietUninstallString, LegacyDir, UninstallExe: String;
  WindowsInstaller: DWORD;
  FoundAny: Boolean;
begin
  if LegacyCleanupDone then
    Exit;
  LegacyCleanupDone := True;

  StopAuroraProcesses();

  Roots[0] := HKCU;   RootNames[0] := 'HKCU';
  Roots[1] := HKCU32; RootNames[1] := 'HKCU32';
  Roots[2] := HKCU64; RootNames[2] := 'HKCU64';
  Roots[3] := HKLM;   RootNames[3] := 'HKLM';
  Roots[4] := HKLM32; RootNames[4] := 'HKLM32';
  Roots[5] := HKLM64; RootNames[5] := 'HKLM64';

  FoundAny := False;
  for RootIndex := 0 to 5 do
  begin
    if RegGetSubkeyNames(Roots[RootIndex], LegacyUninstallSubKey, Names) then
    begin
      for Index := 0 to GetArrayLength(Names) - 1 do
      begin
        if LegacyEntryMatches(Roots[RootIndex], Names[Index]) then
          FoundAny := True;
      end;
    end;
  end;

  if not FoundAny then
    Exit;

  Log('AuroraMP: legacy Tauri install found; backing up user data before uninstall');
  BackupLegacyUserData();

  for RootIndex := 0 to 5 do
  begin
    if RegGetSubkeyNames(Roots[RootIndex], LegacyUninstallSubKey, Names) then
    begin
      for Index := 0 to GetArrayLength(Names) - 1 do
      begin
        KeyName := Names[Index];
        if LegacyEntryMatches(Roots[RootIndex], KeyName) then
        begin
          KeyPath := LegacyUninstallSubKey + '\' + KeyName;
          DisplayName := ''; InstallLocation := ''; DisplayIcon := '';
          UninstallString := ''; QuietUninstallString := ''; WindowsInstaller := 0;
          RegQueryStringValue(Roots[RootIndex], KeyPath, 'DisplayName', DisplayName);
          RegQueryStringValue(Roots[RootIndex], KeyPath, 'InstallLocation', InstallLocation);
          RegQueryStringValue(Roots[RootIndex], KeyPath, 'DisplayIcon', DisplayIcon);
          RegQueryStringValue(Roots[RootIndex], KeyPath, 'UninstallString', UninstallString);
          RegQueryStringValue(Roots[RootIndex], KeyPath, 'QuietUninstallString', QuietUninstallString);
          RegQueryDWordValue(Roots[RootIndex], KeyPath, 'WindowsInstaller', WindowsInstaller);
          Log('AuroraMP: removing legacy entry [' + RootNames[RootIndex] + '] ' + KeyName + ' (' + DisplayName + ')');
          if WindowsInstaller <> 0 then
          begin
            UninstallLegacyMsi(KeyName, UninstallString, InstallLocation);
          end
          else
          begin
            LegacyDir := NormalizeDir(InstallLocation);
            if (LegacyDir = '') and (DisplayIcon <> '') then
              LegacyDir := ExtractFileDir(NormalizeDir(DisplayIcon));
            UninstallExe := '';
            if UninstallString <> '' then
              UninstallExe := ExtractCommandExe(UninstallString)
            else if QuietUninstallString <> '' then
              UninstallExe := ExtractCommandExe(QuietUninstallString);
            if (UninstallExe = '') and (LegacyDir <> '') then
              UninstallExe := LegacyDir + '\uninstall.exe';
            if LegacyDir = '' then
              LegacyDir := ExtractFileDir(UninstallExe);
            UninstallLegacyNsis(UninstallExe, LegacyDir);
          end;
          DeleteLegacyRegistryEntry(Roots[RootIndex], KeyName);
        end;
      end;
    end;
  end;

  RestoreLegacyUserData();

  { Remove stale legacy shortcuts; the new [Icons] entries recreate the
    correct Start Menu and Desktop shortcuts right after installation. }
  DeleteFile(ExpandConstant('{userprograms}\AuroraMP.lnk'));
  DeleteFile(ExpandConstant('{autodesktop}\AuroraMP.lnk'));
  DeleteFile(ExpandConstant('{commonprograms}\AuroraMP.lnk'));
  DeleteFile(ExpandConstant('{commondesktop}\AuroraMP.lnk'));
  RemoveDir(ExpandConstant('{userprograms}\AuroraMP'));
  RemoveDir(ExpandConstant('{commonprograms}\AuroraMP'));

  { Legacy Tauri NSIS installer state (install dir + language), not app data. }
  if RegKeyExists(HKCU, 'Software\auroramp') then
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\auroramp');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopAuroraProcesses();
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    CleanupLegacyTauri();
end;

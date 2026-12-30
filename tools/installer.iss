; The installer, that tools/installer.ps1 makes from dist: Version, Number and Out come from there.
; It is for one user, and not in Program Files: the programs keep their settings in conf, next to them, and Studio changes itself for a later version.

#ifndef Version
  #error Use tools\installer.ps1
#endif

[Setup]
; It never changes: with it Windows knows that a later version takes the place of this one.
AppId={{02E12C39-92B4-483C-ABFA-E4C39CD36C6C}
AppName=OpenGUITest
AppVersion={#Version}
AppVerName=OpenGUITest {#Version}
AppPublisher=Julio Climent
AppPublisherURL=https://github.com/juliocliment/OpenGUITest
AppSupportURL=https://github.com/juliocliment/OpenGUITest/issues
AppUpdatesURL=https://github.com/juliocliment/OpenGUITest/releases
VersionInfoVersion={#Number}
VersionInfoProductTextVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={autopf}\OpenGUITest
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=..\studio\icon.ico
UninstallDisplayIcon={app}\OpenGUITestStudio.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
OutputDir={#Out}
OutputBaseFilename=OpenGUITest-{#Version}-windows-x64-setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[CustomMessages]
en.Older=OpenGUITest %1 is already installed, and it is later than this one, %2.%n%nDo you want to go back to %2? Your settings stay.
es.Older=Ya está instalado OpenGUITest %1, que es posterior a este, %2.%n%n¿Quieres volver a la versión %2? Tu configuración se conserva.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

; Only what a version has: dist may also have the settings of whoever builds it, and what running the examples has left.
[Files]
Source: "..\dist\OpenGUITestStudio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\OpenGUITestRunner.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\OpenGUITestMcp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\conf\*.example.ini"; DestDir: "{app}\conf"; Flags: ignoreversion
Source: "..\dist\docs\*"; DestDir: "{app}\docs"; Excludes: "*.old"; Flags: ignoreversion
Source: "..\dist\lang\*.tsv"; DestDir: "{app}\lang"; Flags: ignoreversion
Source: "..\dist\libs\*"; DestDir: "{app}\libs"; Excludes: "*.old"; Flags: ignoreversion
Source: "..\dist\examples\*"; DestDir: "{app}\examples"; Excludes: "Log,*.tcLogs"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\OpenGUITest Studio"; Filename: "{app}\OpenGUITestStudio.exe"
Name: "{autodesktop}\OpenGUITest Studio"; Filename: "{app}\OpenGUITestStudio.exe"; Tasks: desktopicon; Check: IconIsWanted

; Where it is, which version and since when, for whoever looks for it: only here, nothing is sent. Uninstalling takes it away. The zip does not write any of it.
[Registry]
Root: HKCU; Subkey: "Software\OpenGUITest"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\OpenGUITest"; ValueType: string; ValueName: "InstallLocation"; ValueData: "{app}"
Root: HKCU; Subkey: "Software\OpenGUITest"; ValueType: string; ValueName: "Version"; ValueData: "{#Version}"
Root: HKCU; Subkey: "Software\OpenGUITest"; ValueType: string; ValueName: "FirstInstalled"; ValueData: "{code:Now}"; Flags: createvalueifdoesntexist
Root: HKCU; Subkey: "Software\OpenGUITest"; ValueType: string; ValueName: "LastInstalled"; ValueData: "{code:Now}"

; An update that Studio had left waiting is not for this version.
[InstallDelete]
Type: filesandordirs; Name: "{app}\.update"
; The runner, as it was called before.
Type: files; Name: "{app}\runner.exe"

; The settings, in conf, stay.
[UninstallDelete]
Type: filesandordirs; Name: "{app}\.update"

[Run]
Filename: "{app}\OpenGUITestStudio.exe"; Description: "{cm:LaunchProgram,OpenGUITest Studio}"; Flags: nowait postinstall skipifsilent

[Code]
var
  Updating: Boolean;

{ Takes from a text what there is before a separator, or all of it. }
function Cut(var S: String; Separator: String): String;
var
  At: Integer;
begin
  At := Pos(Separator, S);
  if At = 0 then
    At := Length(S) + 1;
  Result := Copy(S, 1, At - 1);
  Delete(S, 1, At);
end;

{ A number that puts the versions in order, as updates.rs of Studio does: 0.4.0-dev.3.1a2b3c4 goes before 0.4.0, and after 0.4.0-dev.2.d8e8052. }
function OrderOf(Version: String): Int64;
var
  Numbers: String;
  I: Integer;
begin
  Numbers := Cut(Version, '-');
  Result := 0;
  for I := 1 to 3 do
    Result := Result * 10000 + StrToIntDef(Cut(Numbers, '.'), 0);
  Result := Result * 100000;
  if Version = '' then
    Result := Result + 99999
  else begin
    Cut(Version, '.');
    { The first ones only had the commit. }
    if Pos('.', Version) > 0 then
      Result := Result + StrToIntDef(Cut(Version, '.'), 0);
  end;
end;

{ Before anything is written: whether there was already one, and a later one. Without windows nothing is asked: whoever runs it has chosen the version. }
function InitializeSetup: Boolean;
var
  Key, Now: String;
begin
  Result := True;
  Key := ExpandConstant('Software\Microsoft\Windows\CurrentVersion\Uninstall\{#SetupSetting("AppId")}_is1');
  Updating := RegKeyExists(HKCU, Key);
  if Updating and not WizardSilent and RegQueryStringValue(HKCU, Key, 'DisplayVersion', Now) and (Now <> '') then
    if OrderOf(Now) > OrderOf('{#Version}') then
      Result := MsgBox(FmtMessage(CustomMessage('Older'), [Now, '{#Version}']), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
end;

{ An update without windows, as those of Studio, does not bring back an icon that somebody has taken away. The one that is there stays. }
function IconIsWanted: Boolean;
begin
  Result := not (Updating and WizardSilent);
end;

{ As 2026-12-30 14:05:00, of this computer. }
function Now(Param: String): String;
begin
  Result := GetDateTimeString('yyyy-mm-dd hh:nn:ss', '-', ':');
end;

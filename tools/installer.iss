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

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

; Only what a version has: dist may also have the settings of whoever builds it, and what running the examples has left.
[Files]
Source: "..\dist\OpenGUITestStudio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\runner.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\conf\*.example.ini"; DestDir: "{app}\conf"; Flags: ignoreversion
Source: "..\dist\docs\*"; DestDir: "{app}\docs"; Excludes: "*.old"; Flags: ignoreversion
Source: "..\dist\lang\*.tsv"; DestDir: "{app}\lang"; Flags: ignoreversion
Source: "..\dist\libs\*"; DestDir: "{app}\libs"; Excludes: "*.old"; Flags: ignoreversion
Source: "..\dist\examples\*"; DestDir: "{app}\examples"; Excludes: "Log,*.tcLogs"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\OpenGUITest Studio"; Filename: "{app}\OpenGUITestStudio.exe"
Name: "{autodesktop}\OpenGUITest Studio"; Filename: "{app}\OpenGUITestStudio.exe"; Tasks: desktopicon

; An update that Studio had left waiting is not for this version.
[InstallDelete]
Type: filesandordirs; Name: "{app}\.update"

; The settings, in conf, stay.
[UninstallDelete]
Type: filesandordirs; Name: "{app}\.update"

[Run]
Filename: "{app}\OpenGUITestStudio.exe"; Description: "{cm:LaunchProgram,OpenGUITest Studio}"; Flags: nowait postinstall skipifsilent

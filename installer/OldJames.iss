[Setup]
AppId={{DB656425-A6DD-43CB-9B71-61C5514A534E}
AppName=Old James
AppVersion=0.20.0
AppPublisher=Ian Rastall
DefaultDirName={localappdata}\Programs\Old James Cards
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.26100
OutputDir=..\dist
OutputBaseFilename=Old-James-Setup
SetupIconFile=..\assets\OldJames.ico
Compression=lzma2/fast
SolidCompression=yes
UninstallDisplayName=Old James (Cards)
UninstallDisplayIcon={app}\OldJames.Cards.exe
CloseApplications=yes

[Files]
Source: "..\.build\publish\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{userprograms}\Old James\Old James"; Filename: "{app}\OldJames.Cards.exe"; WorkingDir: "{app}"; IconFilename: "{app}\OldJames.ico"

[InstallDelete]
; Earlier versions bundled a local model runtime and a saved model path.
Type: filesandordirs; Name: "{app}\runtime"
Type: files; Name: "{app}\model-path.txt"

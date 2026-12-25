; Installateur Windows : par utilisateur, sans droits d'administrateur.
; usage : iscc /DVersion=1.0.3 outils\paquets\fanal.iss
; Les mondes vivent dans {app}\mondes : ni une mise à jour ni la désinstallation n'y touchent.
#ifndef Version
  #error Version manquante : iscc /DVersion=x.y.z
#endif
[Setup]
AppId={{7C2E0B5A-3D0F-4C55-9B0E-FA0A11E2B1C4}
AppName=FANAL
AppVersion={#Version}
AppPublisher=FANAL
DefaultDirName={localappdata}\Programs\Fanal
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\target\paquets
OutputBaseFilename=Fanal-Windows
SetupIconFile=icone.ico
UninstallDisplayIcon={app}\icone.ico
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "bureau"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "..\..\target\release\fanal.exe"; DestDir: "{app}"; DestName: "Fanal.exe"; Flags: ignoreversion
Source: "icone.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\FANAL"; Filename: "{app}\Fanal.exe"; IconFilename: "{app}\icone.ico"
Name: "{autodesktop}\FANAL"; Filename: "{app}\Fanal.exe"; IconFilename: "{app}\icone.ico"; Tasks: bureau

[Run]
Filename: "{app}\Fanal.exe"; Description: "{cm:LaunchProgram,FANAL}"; Flags: nowait postinstall skipifsilent

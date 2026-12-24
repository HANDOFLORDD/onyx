#ifndef AppVersion
  #define AppVersion "4.3.1"
#endif
#ifndef BuildRoot
  #define BuildRoot "..\target\release"
#endif
#ifndef ArtifactsDir
  #define ArtifactsDir "..\artifacts"
#endif

[Setup]
AppId={{8F4B9B3C-6A72-4A9E-9D1C-5E7B8C3F92A4}
AppName=Onyx
AppVersion={#AppVersion}
AppVerName=Onyx {#AppVersion}
AppPublisher=HANDOFLORDD
AppPublisherURL=https://github.com/HANDOFLORDD/onyx
AppSupportURL=https://github.com/HANDOFLORDD/onyx/issues
AppUpdatesURL=https://github.com/HANDOFLORDD/onyx/releases
DefaultDirName={localappdata}\Programs\Onyx
DefaultGroupName=Onyx
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#ArtifactsDir}
OutputBaseFilename=OnyxSetup-v{#AppVersion}-x64
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Start Onyx automatically when Windows starts"; GroupDescription: "Startup:"
Name: "desktopicon"; Description: "Create a Desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "{#BuildRoot}\onyx.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Onyx\Onyx"; Filename: "{app}\onyx.exe"
Name: "{userprograms}\Onyx\Uninstall Onyx"; Filename: "{uninstallexe}"
Name: "{userdesktop}\Onyx"; Filename: "{app}\onyx.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Onyx"; ValueData: """{app}\onyx.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\onyx.exe"; Description: "Launch Onyx"; Flags: nowait postinstall skipifsilent

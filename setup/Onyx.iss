#ifndef AppVersion
  #define AppVersion "5.0.0"
#endif
#ifndef BuildRoot
  #define BuildRoot "..\target\release"
#endif
#ifndef ArtifactsDir
  #define ArtifactsDir "..\artifacts"
#endif

[Setup]
AppId={{8F4B9B3C-6A72-4A9E-9D1C-5E7B8C3F92A4}
AppName=RustyNotch
AppVersion={#AppVersion}
AppVerName=RustyNotch {#AppVersion} (Beta)
AppPublisher=HANDOFLORDD
AppPublisherURL=https://github.com/HANDOFLORDD/rustynotch
AppSupportURL=https://github.com/HANDOFLORDD/rustynotch/issues
AppUpdatesURL=https://github.com/HANDOFLORDD/rustynotch/releases
DefaultDirName={localappdata}\Programs\Onyx
DefaultGroupName=RustyNotch
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#ArtifactsDir}
OutputBaseFilename=RustyNotchSetup-v{#AppVersion}-x64
SetupIconFile=..\assets\rustynotch.ico
UninstallDisplayIcon={app}\onyx.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Start RustyNotch automatically when Windows starts"; GroupDescription: "Startup:"
Name: "desktopicon"; Description: "Create a Desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "{#BuildRoot}\onyx.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\RustyNotch\RustyNotch"; Filename: "{app}\onyx.exe"
Name: "{userprograms}\RustyNotch\Uninstall RustyNotch"; Filename: "{uninstallexe}"
Name: "{userdesktop}\RustyNotch"; Filename: "{app}\onyx.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Onyx"; ValueData: """{app}\onyx.exe"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\onyx.exe"; Description: "Launch RustyNotch"; Flags: nowait postinstall skipifsilent

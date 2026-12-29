; TuneUnseal Windows installer (Inno Setup 5.5+ and 6.x compatible).
; AppVersion, NumericVersion, ProjectRoot and BinaryPath are supplied by packaging/build-windows.ps1:
;   ISCC.exe /DAppVersion=0.2.0-beta.1 /DNumericVersion=0.2.0 /DProjectRoot=<repo root> /DBinaryPath=<release exe> packaging\windows\tuneunseal.iss
; AppVersion is the full workspace version (used in display name and filenames);
; NumericVersion is the numeric core version required by Windows version resources
; (VersionInfoVersion / VersionInfoProductVersion / VersionInfoTextVersion). For
; stable releases both are identical.

#ifndef AppVersion
  #error AppVersion must be passed by build-windows.ps1 (/DAppVersion=<version>)
#endif
#ifndef NumericVersion
  #define NumericVersion AppVersion
#endif
#ifndef ProjectRoot
  #define ProjectRoot "..\.."
#endif
#ifndef BinaryPath
  #define BinaryPath ProjectRoot + "\target\release\tuneunseal.exe"
#endif
#ifndef SbomPath
  #define SbomPath ProjectRoot + "\dist\tuneunseal-sbom-" + AppVersion + ".cdx.json"
#endif

#define AppName "TuneUnseal"
#define AppExeName "tuneunseal.exe"
#define AppPublisher "TuneUnseal"
#define AppURL "https://github.com/yyn0210/tuneunseal"
#define AppVersionQuad NumericVersion + ".0"

[Setup]
; Stable AppId: upgrades replace the same installation and reuse one uninstall entry.
AppId={{8F5C2D3A-6B7E-4A1D-9C0F-2E4B7A6D1C93}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
AppUpdatesURL={#AppURL}
VersionInfoVersion={#AppVersionQuad}
VersionInfoProductVersion={#NumericVersion}
VersionInfoTextVersion={#NumericVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} Setup
VersionInfoCompany={#AppPublisher}
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
; Per-user install: no administrator rights / UAC prompt.
PrivilegesRequired=lowest
OutputDir={#ProjectRoot}\dist
OutputBaseFilename=TuneUnseal-{#AppVersion}-Setup
SetupIconFile={#ProjectRoot}\packaging\assets\tuneunseal.ico
UninstallDisplayIcon={app}\tuneunseal.ico
UninstallDisplayName={#AppName}
Compression=lzma
SolidCompression=yes
ArchitecturesAllowed=x64
MinVersion=10.0
DisableReadyPage=yes
CloseApplications=yes
RestartApplications=no
SetupLogging=yes

[Languages]
Name: "default"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#BinaryPath}"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion
Source: "{#ProjectRoot}\packaging\assets\tuneunseal.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#ProjectRoot}\README.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\LICENSE"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\NOTICE"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\THIRD_PARTY_NOTICES.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\PRIVACY.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\TERMS.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\COPYRIGHT.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\TAKEDOWN.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#ProjectRoot}\SECURITY.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#SbomPath}"; DestDir: "{app}\docs"; DestName: "tuneunseal-sbom-{#AppVersion}.cdx.json"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\tuneunseal.ico"; Comment: "{#AppName}"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\tuneunseal.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

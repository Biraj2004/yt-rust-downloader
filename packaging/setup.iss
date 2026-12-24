#ifndef AppVersion
  #error AppVersion must be passed by package.ps1
#endif
#define AppName "YT Rust Downloader"
#define AppExe "yt-rust-downloader.exe"
#define AppModel "Biraj2004.YTRustDownloader"

[Setup]
AppId=Biraj2004.YTRustDownloader
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Biraj Sarkar
AppPublisherURL=https://biraj2004.github.io/yt-rust-downloader/
AppSupportURL=https://biraj2004.github.io/yt-rust-downloader/
AppUpdatesURL=https://github.com/Biraj2004/yt-rust-downloader/releases
AppComments=Native Windows YouTube music and video downloader with media-only folders
DefaultDirName={localappdata}\Programs\{#AppName}
DisableDirPage=no
AlwaysShowDirOnReadyPage=yes
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
Uninstallable=yes
UninstallFilesDir={app}
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe},0
VersionInfoVersion={#AppVersion}
VersionInfoCompany=Biraj Sarkar
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
PrivilegesRequired=lowest
ChangesAssociations=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes
CloseApplicationsFilter=*.exe
RestartApplications=no
WizardStyle=modern
OutputDir=..\dist
OutputBaseFilename=yt-rust-downloader-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
SetupIconFile=..\docs\assets\icon.ico
LicenseFile=..\LICENSE

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "uninstallicon"; Description: "Create a Start Menu shortcut for the uninstaller"; Flags: unchecked

[Files]
Source: "{#AppBinary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "yt-rust-downloader.VisualElementsManifest.xml"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\tile_70x70.png"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "assets\tile_150x150.png"; DestDir: "{app}\assets"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Notice}"; DestDir: "{app}"; Flags: ignoreversion

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExe}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExe}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExe}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExe}"; ValueType: string; ValueName: "NoOpenWith"; ValueData: ""; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExe}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe},0"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExe}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""; Flags: uninsdeletekey

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\{#AppExe}"; IconIndex: 0; AppUserModelID: "{#AppModel}"
Name: "{autoprograms}\Uninstall {#AppName}"; Filename: "{uninstallexe}"; IconFilename: "{app}\unins000.exe"; IconIndex: 0; Tasks: uninstallicon
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\{#AppExe}"; IconIndex: 0; Tasks: desktopicon; AppUserModelID: "{#AppModel}"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\YT Rust Downloader\locks"
Type: filesandordirs; Name: "{localappdata}\YT Rust Downloader\work"
Type: filesandordirs; Name: "{localappdata}\YT Rust Downloader\update"

[Messages]
SelectDirDesc=Where should {#AppName} be installed?
SelectDirLabel3=Setup will install {#AppName} into the following default folder (full path shown below). Keeping this default location is recommended for seamless in-app auto-updates and companion tool compatibility.

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppName}"; Flags: nowait postinstall

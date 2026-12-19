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
AppPublisher=Biraj Sarkar
AppPublisherURL=https://github.com/Biraj2004/yt-rust-downloader
AppSupportURL=https://github.com/Biraj2004/yt-rust-downloader/issues
AppUpdatesURL=https://github.com/Biraj2004/yt-rust-downloader/releases
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\{#AppExe}
PrivilegesRequired=lowest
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

[Files]
Source: "{#AppBinary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

Source: "{#Notice}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\{#AppExe}"; IconIndex: 0; AppUserModelID: "{#AppModel}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\{#AppExe}"; IconIndex: 0; Tasks: desktopicon; AppUserModelID: "{#AppModel}"

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch {#AppName}"; Flags: nowait postinstall

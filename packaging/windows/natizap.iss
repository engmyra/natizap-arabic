; The Windows installer. Built by the release workflow:
;   iscc /DVersion=0.1.0 /DArch=x86_64 packaging\windows\natizap.iss
; Installs for the current user only, so YAYAChats can update itself
; without asking for an administrator.

#ifndef Version
  #error Pass the version: iscc /DVersion=x.y.z
#endif
#ifndef Arch
  #error Pass the architecture: iscc /DArch=x86_64 or /DArch=arm64
#endif
#if Arch == "arm64"
  #define Allowed "arm64"
#else
  #define Allowed "x64compatible"
#endif

[Setup]
AppId={{6D355D5E-27AB-423B-8C70-B3642DABEAA1}
AppName=YAYAChats
AppVersion={#Version}
AppPublisher=YAYAChats
AppPublisherURL=https://github.com/Murilinho145SG/natizap
AppSupportURL=https://github.com/Murilinho145SG/natizap/issues
AppUpdatesURL=https://github.com/Murilinho145SG/natizap/releases
DefaultDirName={localappdata}\Programs\YAYAChats
DefaultGroupName=YAYAChats
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#Allowed}
ArchitecturesInstallIn64BitMode={#Allowed}
LicenseFile=..\..\LICENSE
OutputDir=..\..\dist
OutputBaseFilename=YAYAChats-{#Version}-{#Arch}-setup
SetupIconFile=yayachats.ico
UninstallDisplayName=YAYAChats
UninstallDisplayIcon={app}\yayachats.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; An update runs while YAYAChats is open: close it, and open it again after.
CloseApplications=force
RestartApplications=no

[InstallDelete]
; An upgrade over a pre-rename install, in the folder Inno reuses for it,
; must not leave the old executable and icon beside the new ones.
Type: files; Name: "{app}\natizap.exe"
Type: files; Name: "{app}\natizap.ico"

[Files]
; Cargo still builds natizap.exe; it is installed under the brand name.
; The data folder, config files and AppUserModelID stay natizap, so
; existing logins, settings and taskbar pinning survive the rename.
Source: "..\..\target\release\natizap.exe"; DestDir: "{app}"; DestName: "YAYAChats.exe"; Flags: ignoreversion
Source: "yayachats.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"

[Icons]
Name: "{autoprograms}\YAYAChats"; Filename: "{app}\YAYAChats.exe"; IconFilename: "{app}\yayachats.ico"; AppUserModelID: "natizap"
Name: "{autodesktop}\YAYAChats"; Filename: "{app}\YAYAChats.exe"; IconFilename: "{app}\yayachats.ico"; AppUserModelID: "natizap"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Run]
; Without `skipifsilent`, so an update installed silently opens YAYAChats again.
Filename: "{app}\YAYAChats.exe"; Description: "{cm:LaunchProgram,YAYAChats}"; Flags: nowait postinstall

; Inno Setup script for Agent Usage Monitor (per-user install, no administrator rights).
; Build: iscc /DAppVersion=0.9.0 /DSourceExe=..\target\release\agent-usage-monitor.exe installer\agent-usage-monitor.iss
; The CI release workflow does this on a Windows runner.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceExe
  #define SourceExe "..\target\release\agent-usage-monitor.exe"
#endif

[Setup]
AppId={{441C2F18-5B58-4B7C-A95D-68D18A524F2C}
AppName=Agent Usage Monitor
AppVersion={#AppVersion}
AppPublisher=Agent Usage Monitor contributors
AppPublisherURL=https://github.com/VVVNL/agent-usage-monitor
DefaultDirName={localappdata}\Programs\AgentUsageMonitor
DefaultGroupName=Agent Usage Monitor
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputBaseFilename=agent-usage-monitor-{#AppVersion}-setup
OutputDir=..\dist
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName=Agent Usage Monitor
LicenseFile=..\LICENSE
SetupIconFile=..\packaging\windows\app.ico
UninstallDisplayIcon={app}\app.ico
; Replace a running copy instead of failing on a locked file.
CloseApplications=force
RestartApplications=no
; Inno Setup 6 enables Windows' RedirectionGuard by default and passes it on to the programs it starts
; (fixed in Inno Setup 7), including the app relaunched after an update. That app then cannot follow
; junctions made by a normal user, e.g. the ones the Codex app installs codex.exe behind, and shows
; "Codex CLI not found" until restarted by hand. This setup never runs elevated (PrivilegesRequired=lowest),
; so the guard protects no privilege boundary here. See docs/DECISIONS.md D-010.
RedirectionGuard=no

[Tasks]
Name: "autostart"; Description: "Start Agent Usage Monitor when I sign in to Windows"; Flags: unchecked
Name: "desktopicon"; Description: "Create a &desktop shortcut"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "agent-usage-monitor.exe"; Flags: ignoreversion
Source: "..\packaging\windows\app.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\THIRD_PARTY.md"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
; The AppUserModelID lets Windows attribute notifications to this app by name.
Name: "{userprograms}\Agent Usage Monitor"; Filename: "{app}\agent-usage-monitor.exe"; IconFilename: "{app}\app.ico"; AppUserModelID: "AgentUsageMonitor.App"
Name: "{userdesktop}\Agent Usage Monitor"; Filename: "{app}\agent-usage-monitor.exe"; IconFilename: "{app}\app.ico"; Tasks: desktopicon

[Registry]
; Same per-user value the app itself manages from Settings > Launch at login.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "AgentUsageMonitor"; ValueData: """{app}\agent-usage-monitor.exe"""; Tasks: autostart; Flags: uninsdeletevalue
; Remove the login entry on uninstall even if it was enabled later from Settings.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "AgentUsageMonitor"; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\agent-usage-monitor.exe"; Description: "Start Agent Usage Monitor now"; Flags: nowait postinstall skipifsilent
; The app updates itself by running this setup with /SILENT /aumupdate=1 and then exiting; start the new
; version afterwards (a plain silent install by an administrator does not start it).
Filename: "{app}\agent-usage-monitor.exe"; Flags: nowait runasoriginaluser; Check: IsSelfUpdate

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/IM agent-usage-monitor.exe /F"; Flags: runhidden skipifdoesntexist; RunOnceId: "StopApp"

; Settings and cached values live in %APPDATA%\AgentUsageMonitor and are kept on uninstall
; (they contain no credentials). Delete that folder to remove them.

[Code]
// True when the app started this setup to update itself (see INSTALLER_ARGS in crates/update).
function IsSelfUpdate: Boolean;
begin
  Result := ExpandConstant('{param:aumupdate|0}') = '1';
end;

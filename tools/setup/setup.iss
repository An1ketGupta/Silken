; The setup program. tools\setup.ps1 builds it and fills in Name, Version, Author, Source, From, To, Made, Id and Lock.
; It installs for one user and never asks for administrator rights.
#ifndef Args
  #define Args ""
#endif

[Setup]
AppId={#Id}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher={#Author}
AppPublisherURL={#Source}
AppSupportURL={#Source}/issues
AppUpdatesURL={#Source}/releases/latest
VersionInfoVersion={#Version}
DefaultDirName={autopf}\{#Name}
PrivilegesRequired=lowest
DisableDirPage=yes
DisableProgramGroupPage=yes
; Windows 11 22H2, on Intel and AMD.
MinVersion=10.0.22621
ArchitecturesAllowed=x64os
ArchitecturesInstallIn64BitMode=x64os
; We close our own program ourselves, so that it puts the desktop back first.
CloseApplications=no
SetupIconFile=app.ico
UninstallDisplayIcon={app}\shell-layer.exe
UninstallDisplayName={#Name}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
SourceDir={#From}
OutputDir={#To}
OutputBaseFilename={#Made}

[Files]
Source: "shell-layer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "licences.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\shell-layer.exe"; Parameters: "{#Args}"

[Run]
Filename: "{app}\shell-layer.exe"; Parameters: "{#Args}"; Description: "Start {#Name}"; Flags: nowait postinstall skipifsilent
; After a quiet update, only if it ran before.
Filename: "{app}\shell-layer.exe"; Parameters: "{#Args}"; Flags: nowait skipifnotsilent; Check: Ran

[Code]
var
  WasRunning: Boolean;

function Ran: Boolean;
begin
  Result := WasRunning;
end;

{ Closes a copy that runs, wherever it was started from. The new program does that, as an old one may not know how. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  WasRunning := CheckForMutexes('{#Lock}');
  if not WasRunning then exit;
  ExtractTemporaryFile('shell-layer.exe');
  if (not Exec(ExpandConstant('{tmp}\shell-layer.exe'), '--close', '', SW_HIDE, ewWaitUntilTerminated, Code)) or (Code <> 0) then
    Result := '{#Name} is still running and couldn''t be closed. Choose Exit from its menu, then try again.';
end;

{ Before any file goes: the program puts the desktop back and deletes what it stored. The codes are in crates\app\src\leave.rs. }
procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Code: Integer;
  Left: String;
begin
  if Step <> usUninstall then exit;
  if not Exec(ExpandConstant('{app}\shell-layer.exe'), Trim('--uninstall {#Args}'), '', SW_HIDE, ewWaitUntilTerminated, Code) then begin
    { The program is missing or damaged, so it can't undo anything. }
    if SuppressibleMsgBox('{#Name} can''t put your desktop back, because its program is missing or damaged. Install it again and then uninstall it, and everything goes back.' + #13#10#13#10 + 'Remove it anyway?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDNO then Abort;
    exit;
  end;
  if Code = 1 then begin
    SuppressibleMsgBox('{#Name} is still running and couldn''t be closed. Choose Exit from its menu, then uninstall it again. Nothing was removed.', mbError, MB_OK, IDOK);
    Abort;
  end;
  Left := '';
  if (Code and 2) <> 0 then Left := Left + #13#10#13#10 + 'The taskbar: open Windows Settings, Personalisation, Taskbar, Taskbar behaviours, and clear "Automatically hide the taskbar".';
  if (Code and 4) <> 0 then Left := Left + #13#10#13#10 + 'The wallpaper: choose yours again in Windows Settings, Personalisation, Background.';
  if (Code and 8) <> 0 then Left := Left + #13#10#13#10 + 'Claude Code and Codex: delete the entries with --agent-hook from .claude\settings.json and .codex\hooks.json in your user folder.';
  if (Code and 16) <> 0 then Left := Left + #13#10#13#10 + 'Some files are in use. You can delete the folder ShellLayer in %LOCALAPPDATA% later.';
  if Left <> '' then SuppressibleMsgBox('{#Name} is being removed, but this couldn''t be put back by itself:' + Left, mbInformation, MB_OK, IDOK);
end;

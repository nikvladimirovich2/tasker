; Inno Setup script: per-user install (no admin), Start-menu shortcut with AppUserModelID so
; Windows toasts show "Tasker" as the sender. Built by CI: iscc /DAppVersion=x.y.z tasker.iss
#ifndef AppVersion
  #define AppVersion "1.0.0"
#endif

[Setup]
AppId={{8E4C3A52-5B1F-4C55-9D3E-2B1F7A6C9D10}
AppName=Tasker
AppVersion={#AppVersion}
AppPublisher=nikvladimirovic
DefaultDirName={localappdata}\Programs\Tasker
DefaultGroupName=Tasker
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\dist
OutputBaseFilename=Tasker-{#AppVersion}-setup
Compression=lzma2/max
SolidCompression=yes
SetupIconFile=..\icons\tasker.ico
UninstallDisplayIcon={app}\tasker.exe
WizardStyle=modern
LicenseFile=..\..\LICENSE
CloseApplications=force
ShowLanguageDialog=auto

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "..\..\target\release\tasker.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\THIRD_PARTY_LICENSES.html"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Tasker"; Filename: "{app}\tasker.exe"; AppUserModelID: "Nikvladimirovic.Tasker"

[Run]
Filename: "{app}\tasker.exe"; Description: "{cm:LaunchProgram,Tasker}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{cmd}"; Parameters: "/C taskkill /IM tasker.exe /F"; Flags: runhidden; RunOnceId: "KillTasker"

[Registry]
; autostart entry written by the app itself; remove it on uninstall
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "Tasker"; Flags: uninsdeletevalue dontcreatekey

[Messages]
en.FinishedLabel=Tasker is installed. Your tasks are stored in %APPDATA%\Tasker and are NOT removed when you uninstall.
ru.FinishedLabel=Tasker установлен. Задачи хранятся в %APPDATA%\Tasker и НЕ удаляются при удалении программы.

[CustomMessages]
en.DataKept=Your tasks in %APPDATA%\Tasker are kept. Delete that folder by hand if you no longer need them.
ru.DataKept=Ваши задачи в %APPDATA%\Tasker сохранены. Удалите эту папку вручную, если они больше не нужны.

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    MsgBox(CustomMessage('DataKept'), mbInformation, MB_OK);
end;

[Setup]
AppId={{7C1E5B0A-3F4D-4E8B-9C2A-5D6F1A2B3C4D}
AppName=What Next?
AppVersion=0.5.0
AppPublisher=OrewaTokyo
DefaultDirName={autopf}\What Next
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=WhatNext-Setup
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\whatnext.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "..\target\release\whatnext.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "music.wav"; Flags: dontcopy

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"

[Icons]
Name: "{autoprograms}\What Next"; Filename: "{app}\whatnext.exe"
Name: "{autodesktop}\What Next"; Filename: "{app}\whatnext.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\whatnext.exe"; Description: "Start What Next?"; Flags: nowait postinstall skipifsilent

[Code]
function PlaySound(Name: String; Module: Integer; Flags: Cardinal): Boolean;
  external 'PlaySoundW@winmm.dll stdcall';
function StopSound(Name: Integer; Module: Integer; Flags: Cardinal): Boolean;
  external 'PlaySoundW@winmm.dll stdcall';

var
  MuteButton: TNewButton;
  Playing: Boolean;

procedure StartMusic;
begin
  { file name + loop + play in the background }
  PlaySound(ExpandConstant('{tmp}\music.wav'), 0, $00020000 or $0008 or $0001);
  Playing := True;
  MuteButton.Caption := 'Mute';
end;

procedure ToggleMusic(Sender: TObject);
begin
  if Playing then begin
    StopSound(0, 0, 0);
    Playing := False;
    MuteButton.Caption := 'Play music';
  end else
    StartMusic;
end;

procedure InitializeWizard;
begin
  ExtractTemporaryFile('music.wav');
  MuteButton := TNewButton.Create(WizardForm);
  MuteButton.Parent := WizardForm;
  MuteButton.Left := ScaleX(12);
  MuteButton.Top := WizardForm.CancelButton.Top;
  MuteButton.Width := ScaleX(90);
  MuteButton.Height := WizardForm.CancelButton.Height;
  MuteButton.Anchors := [akLeft, akBottom];
  MuteButton.OnClick := @ToggleMusic;
  if not WizardSilent then
    StartMusic;
end;

procedure DeinitializeSetup;
begin
  if Playing then
    StopSound(0, 0, 0);
end;

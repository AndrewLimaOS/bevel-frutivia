; Bevel95's installer (Inno Setup 6). decisions.md, "The installer is Inno Setup".
;
; Inno only unpacks. Bevel95 does everything else in its own code:
;   - before any file is copied, the NEW bevel95.exe (extracted to Inno's temporary folder, with
;     its bevel95.dat) runs `--prepare-install`: it closes the installed copy's open programs after
;     asking, closes the running bar (Windows' taskbar given back) and sets the art file aside;
;     its exit code decides whether the install goes on;
;   - after every file is in place, the installed bevel95.exe runs `--finish-install`: the desktop
;     shortcuts, the installed-apps entry (Bevel95's own, `...\Uninstall\Bevel95`, whose Uninstall
;     runs this installer's uninstaller, unins000.exe /SILENT), and the bar started again through
;     Explorer when the install closed it. It asks nothing: since 2026-12-04 the bar's first start
;     shows its welcome window.
; Inno's Finished page is the only closing page, with "Start Bevel95" ticked (through Explorer,
; never as the installer's child). Inno writes no registry value of its own, closes no program
; (Windows' Restart Manager would end the bar without giving Windows' taskbar back), and never
; touches settings.txt or any other data file: they are not in its list.
; Its uninstaller (unins000.exe) runs `bevel95.exe --prepare-uninstall` before it deletes anything:
; Remove's questions, the open programs, the bar (Windows' taskbar given back), the data files,
; shortcuts and Start with Windows; then it deletes the program files and Bevel95's entry.
;
; Built by tools\release.ps1:
;   ISCC.exe /DAppVersion=<version> /DSourceDir=<folder of the built programs> /DOutputDir=<folder>
;            /DOutputBase=<file name without .exe> /DSetupIcon=<bevel95-setup.ico> tools\installer\bevel95.iss
; Trials on a scratch place (never the person's own copy): BEVEL95_SETUP_TEST and a scratch
; LOCALAPPDATA in the environment, then
;   Bevel95-<version>.exe /VERYSILENT /SUPPRESSMSGBOXES /DIR="<scratch LOCALAPPDATA>\Bevel95"
; (/VERYSILENT, or /SILENT with /SUPPRESSMSGBOXES, makes Bevel95's own steps silent too.)

#ifndef AppVersion
  #error Pass the version: ISCC /DAppVersion=0.1.12 bevel95.iss (tools\release.ps1 does)
#endif
#ifndef SourceDir
  #define SourceDir "..\..\target\release"
#endif
#ifndef OutputDir
  ; (relative to SourceDir, as Inno reads it)
  #define OutputDir "..\installer"
#endif
#ifndef OutputBase
  #define OutputBase "Bevel95-" + AppVersion
#endif

[Setup]
AppId={{6E0B5C2A-95B5-4E1D-9A57-BE7E1950A95A}
AppName=Bevel95
AppVersion={#AppVersion}
AppVerName=Bevel95 {#AppVersion}
AppPublisher=madkmedia
AppPublisherURL=https://github.com/madkmedia/Bevel95
; The installer's own version information, as every program's (tools\build\program_icon.rs).
VersionInfoVersion={#AppVersion}.0
VersionInfoTextVersion={#AppVersion}.0
VersionInfoCompany=madkmedia
VersionInfoDescription=Bevel95 Setup
VersionInfoProductName=Bevel95
VersionInfoProductVersion={#AppVersion}.0
VersionInfoProductTextVersion={#AppVersion}.0
SourceDir={#SourceDir}
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBase}
#ifdef SetupIcon
; Bevel95's own silver B (core/examples/setup_icon.rs, from the project's own picture).
SetupIconFile={#SetupIcon}
#endif
; For the person's own account only. An elevated start of the person signed in (User Account Control
; off, the built-in Administrator, their own "Run as administrator") installs for them as ever; one
; running as another user than the signed-in shell's is refused by --prepare-install (the review of
; 2026-12-05, W2).
PrivilegesRequired=lowest
; Always Bevel95's own folder: %LOCALAPPDATA%\Bevel95 as Bevel95's programs find it (the
; environment's LOCALAPPDATA, else Windows' own folder for it).
DefaultDirName={%LOCALAPPDATA|{localappdata}}\Bevel95
UsePreviousAppDir=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
; The first page (2026-12-11, the person's decision): "Before you install", a short honest note about the
; internet, antivirus programs and the licence. Its words are core/src/before_note.rs's (a test compares
; this file with them). With the welcome page off it is the first page; an update over an installed copy
; skips it (ShouldSkipPage), and its Cancel ends Setup at once, without Inno's "Exit Setup?" question
; (CancelButtonClick). Silent installs show no page at all, this one included.
InfoBeforeFile={#SourcePath}before-you-install.txt
DisableReadyPage=no
DisableFinishedPage=no
; Inno's own uninstaller (unins000.exe and unins000.dat in {app}), but no entry of Inno's own (it would be
; ...\Uninstall\{AppId}_is1, a second line in Windows' list): Bevel95's --finish-install keeps its one entry,
; ...\Uninstall\Bevel95, whose Uninstall runs this uninstaller. The uninstaller runs Bevel95's
; --prepare-uninstall first (its questions; everything but the program files), then deletes the program
; files ([UninstallDelete]) and the entry ([Code]).
Uninstallable=yes
CreateUninstallRegKey=no
; Inno closes nothing: Bevel95's --prepare-install does, its own way.
CloseApplications=no
RestartApplications=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Files]
; The art file first, then the bar (Setup's order: an old bar beside a new art file still finds its own,
; renamed aside by --prepare-install, by its fingerprint), the companions last. Never taken away by
; Inno's roll-back of a failed install (uninsneveruninstall): what was put in place stays a fitting pair.
; The uninstaller deletes them all the same, by [UninstallDelete] below, which only the uninstaller does.
Source: "bevel95.dat"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; BeforeInstall: WaitForFile('bevel95.dat')
Source: "bevel95.exe"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; BeforeInstall: WaitForFile('bevel95.exe')
; The way back to Windows' taskbar that needs no other file of Bevel95's: the desktop's exit shortcut
; starts it. Open (its message box up), it is among the open programs of --prepare-install and, left
; open, keeps its old file like them: the installer never meets it in use.
Source: "restore-taskbar.exe"; DestDir: "{app}"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('restore-taskbar.exe'); BeforeInstall: WaitForFile('restore-taskbar.exe')
; A program the person left open keeps its old file (and its old version, which still opens).
Source: "bevel-help.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('bevel-help.exe'); BeforeInstall: WaitForFile('programs\bevel-help.exe')
Source: "folders.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('folders.exe'); BeforeInstall: WaitForFile('programs\folders.exe')
Source: "progman.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('progman.exe'); BeforeInstall: WaitForFile('programs\progman.exe')
Source: "minefield.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('minefield.exe'); BeforeInstall: WaitForFile('programs\minefield.exe')
Source: "solitaire.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('solitaire.exe'); BeforeInstall: WaitForFile('programs\solitaire.exe')
Source: "hearts.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('hearts.exe'); BeforeInstall: WaitForFile('programs\hearts.exe')
Source: "calculator.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('calculator.exe'); BeforeInstall: WaitForFile('programs\calculator.exe')
Source: "explorer-web.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('explorer-web.exe'); BeforeInstall: WaitForFile('programs\explorer-web.exe')
Source: "paint.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('paint.exe'); BeforeInstall: WaitForFile('programs\paint.exe')
Source: "notepad.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('notepad.exe'); BeforeInstall: WaitForFile('programs\notepad.exe')
Source: "mail.exe"; DestDir: "{app}\programs"; Flags: ignoreversion uninsneveruninstall; Check: NotLeftOpen('mail.exe'); BeforeInstall: WaitForFile('programs\mail.exe')

[UninstallDelete]
; The program files, by name (the [Files] above carry uninsneveruninstall, for the roll-back), and the two
; folders when empty. Never a data file: --prepare-uninstall removed Bevel95's own by name, and kept what
; the person chose to keep (then the folder stays). The old art files an update kept for a program left
; open (bevel95.old.<fingerprint>.dat) go before these, by the [Code]'s DeleteOldArtFiles: only the names
; Bevel95 makes, never a wildcard (an outside review of 2026-12-12, finding 15: a copy the person kept as
; bevel95.old.before-upgrade.dat went with them).
Type: files; Name: "{app}\bevel95.exe"
Type: files; Name: "{app}\bevel95.dat"
Type: files; Name: "{app}\restore-taskbar.exe"
Type: files; Name: "{app}\programs\bevel-help.exe"
Type: files; Name: "{app}\programs\folders.exe"
Type: files; Name: "{app}\programs\progman.exe"
Type: files; Name: "{app}\programs\minefield.exe"
Type: files; Name: "{app}\programs\solitaire.exe"
Type: files; Name: "{app}\programs\hearts.exe"
Type: files; Name: "{app}\programs\calculator.exe"
Type: files; Name: "{app}\programs\explorer-web.exe"
Type: files; Name: "{app}\programs\mail.exe"
Type: files; Name: "{app}\programs\notepad.exe"
Type: files; Name: "{app}\programs\paint.exe"
Type: dirifempty; Name: "{app}\programs"
Type: dirifempty; Name: "{app}"

[Run]
; The Finished page's "Start Bevel95", ticked: through Explorer, so the bar is an ordinary program of
; the person's and not the installer's child (directly in Bevel95's test mode, which keeps its scratch
; place). Not offered when the finish step started the bar again or failed.
Filename: "{code:StartFile}"; Parameters: "{code:StartParams}"; WorkingDir: "{app}"; Description: "Start Bevel95"; Flags: postinstall nowait skipifsilent; Check: StartOffered

[Messages]
; A file that could not be replaced and the install given up: nothing of the person's is lost (the
; settings are not in the list), and every program left old still finds its own pictures
; (bevel95.old.<fingerprint>.dat); running the installer again repairs it.
SetupAborted=Bevel95 was not installed completely.%n%nRun this installer again to repair it. Your settings are kept.
; The first page's title (core/src/before_note.rs: INSTALL_TITLE).
WizardInfoBefore=Before you install
; Its two lines above the note, as plain as possible (the person, 2026-12-11).
InfoBeforeLabel=A few things to know first.
InfoBeforeClickLabel=

[Code]
const
  { --prepare-install's and --finish-install's exit codes (platform/win/src/install.rs: PREPARED and
    the others) }
  Prepared = 0;
  PreparedBarClosed = 10;
  PrepareCancelled = 1;
  PrepareCannot = 2;
  PrepareRefused = 3;
  FinishFailedCode = 4;
  FinishNotDone = 5;
  { The installer's own exit code when the finish step failed (GetCustomSetupExitCode). }
  ExitFinishFailed = 9;
  { --prepare-uninstall's exit codes (platform/win/src/install.rs: UNINSTALL_PREPARED and the others).
    Every one but 0 is a number no older bevel95.exe gives for this argument, and 0 counts only with
    the answer file's "prepared" line (the review of 2026-12-06, S1, S5). }
  UninstallPrepared = 0;
  UninstallCancelled = 21;
  UninstallStopped = 22;
  UninstallRefused = 23;
  UninstallNoArguments = 24;
  UninstallNoAnswerFile = 25;
  UninstallPreparedUnsaid = 26;
  { What an older bevel95.exe, which does not know --prepare-uninstall, answers to an argument it does
    not know (every version's main.rs). }
  OlderProgram = 2;
  { The bar's window class (platform/win/src/bar.rs: BAR_CLASS). }
  BarClass = 'Bevel95Bar';
  { The one lock that lets only one install, update or removal of Bevel95 run at a time for the person
    (platform/win/src/install.rs: BUSY_MUTEX; Bevel95's own Setup takes it too). }
  BusyMutex = 'Bevel95.InstallOrRemove';
  ErrorAlreadyExists = 183;
  { Windows' shortcut object (ShObjIdl.h), to read a desktop shortcut's target and arguments when
    Bevel95's own program is gone (M1). }
  CLSID_ShellLink = '{00021401-0000-0000-C000-000000000046}';
  { The Start with Windows value's name (platform/win/src/autostart.rs: VALUE). }
  RunValue = 'Bevel95';
  { Windows' errors that have a plain meaning when Windows refuses to start Bevel95's program (Exec
    returns False and its ResultCode is Windows' error, not an exit code: Inno's help, Exec; WinError.h).
    225: an antivirus blocked it. 2 and 5 on a file the installer has just written: an antivirus may
    have removed or be holding it. }
  ErrorFileNotFound = 2;
  ErrorAccessDenied = 5;
  ErrorVirusInfected = 225;

type
  TWin32FindDataW = record
    dwFileAttributes: DWORD;
    ftCreationTime: TFileTime;
    ftLastAccessTime: TFileTime;
    ftLastWriteTime: TFileTime;
    nFileSizeHigh: DWORD;
    nFileSizeLow: DWORD;
    dwReserved0: DWORD;
    dwReserved1: DWORD;
    cFileName: array[0..259] of Char;
    cAlternateFileName: array[0..13] of Char;
  end;

  IShellLinkW = interface(IUnknown)
    '{000214F9-0000-0000-C000-000000000046}'
    function GetPath(pszFile: String; cchMaxPath: Integer; var FindData: TWin32FindDataW; fFlags: DWORD): HResult;
    function GetIDList(var ppidl: DWORD): HResult;
    function SetIDList(pidl: DWORD): HResult;
    function GetDescription(pszName: String; cchMaxName: Integer): HResult;
    function SetDescription(pszName: String): HResult;
    function GetWorkingDirectory(pszDir: String; cchMaxPath: Integer): HResult;
    function SetWorkingDirectory(pszDir: String): HResult;
    function GetArguments(pszArgs: String; cchMaxPath: Integer): HResult;
    function SetArguments(pszArgs: String): HResult;
    function GetHotkey(var pwHotkey: Word): HResult;
    function SetHotkey(wHotkey: Word): HResult;
    function GetShowCmd(out piShowCmd: Integer): HResult;
    function SetShowCmd(iShowCmd: Integer): HResult;
    function GetIconLocation(pszIconPath: String; cchIconPath: Integer; out piIcon: Integer): HResult;
    function SetIconLocation(pszIconPath: String; iIcon: Integer): HResult;
    function SetRelativePath(pszPathRel: String; dwReserved: DWORD): HResult;
    function Resolve(Wnd: HWND; fFlags: DWORD): HResult;
    function SetPath(pszFile: String): HResult;
  end;

  IPersist = interface(IUnknown)
    '{0000010C-0000-0000-C000-000000000046}'
    function GetClassID(var classID: TGUID): HResult;
  end;

  IPersistFile = interface(IPersist)
    '{0000010B-0000-0000-C000-000000000046}'
    function IsDirty: HResult;
    function Load(pszFileName: String; dwMode: Longint): HResult;
    function Save(pszFileName: String; fRemember: BOOL): HResult;
    function SaveCompleted(pszFileName: String): HResult;
    function GetCurFile(out pszFileName: String): HResult;
  end;

var
  Answer: TArrayOfString;
  WasInstalled: Boolean;
  BarWasClosed: Boolean;
  FinishRan: Boolean;
  FinishFailed: Boolean;
  { The finish step got as far as the bar and decided about it itself (0 or FinishFailedCode). }
  FinishHandledBar: Boolean;
  { --prepare-uninstall's answer file: the closing words ("done", "say" and "warn" lines). }
  UninstallAnswer: TArrayOfString;
  { Bevel95's own program could not be run, and the person chose to remove what the uninstaller can
    remove without it (M1): the program files, Bevel95's desktop shortcuts, its Start with Windows
    entry and its installed-apps entry, never a data file. }
  FilesOnly: Boolean;
  { After FilesOnly's removal: what of the shortcuts and the Start with Windows entry could not be
    removed (the closing words name it), one a line; empty when everything went. }
  FilesOnlyLeft: String;
  { The lock BusyMutex, held while this installer or uninstaller runs. }
  BusyHandle: THandle;

function CreateMutexW(Attributes: Longint; InitialOwner: Longint; Name: String): THandle;
  external 'CreateMutexW@kernel32 stdcall';

function HasParam(Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
      Result := True;
end;

{ Bevel95's own steps ask nothing and show nothing under /VERYSILENT, and under /SILENT with
  /SUPPRESSMSGBOXES (the review of 2026-12-04, S1: an unattended install waited for a person). A
  first install then takes the defaults; open programs are left open. /SILENT alone still shows
  Bevel95's own question about open programs. }
function BevelSilent: Boolean;
begin
  Result := HasParam('/VERYSILENT') or (HasParam('/SILENT') and HasParam('/SUPPRESSMSGBOXES'));
end;

{ Runs Bevel95's program File with Params and waits for it (Exec). False when Windows refused to start
  it: Code is then Windows' error, written into Setup's log. The trials' seam, in Bevel95's test mode
  only (BEVEL95_SETUP_TEST, as every other seam): BEVEL95_TEST_START_FAILS = "<first argument>=<error>"
  makes that step's start fail with that error, as an antivirus would. }
function RunBevel(File, Params, Dir: String; Show: Integer; var Code: Integer): Boolean;
var
  Fake, Step: String;
  N: Integer;
begin
  Fake := '';
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Fake := GetEnv('BEVEL95_TEST_START_FAILS');
  N := Pos('=', Fake);
  Step := Copy(Fake, 1, N - 1);
  if (N > 1) and (Pos(Step + ' ', Params + ' ') = 1) then
  begin
    Log('test mode: the start of bevel95.exe ' + Step + ' fails on purpose (BEVEL95_TEST_START_FAILS)');
    Code := StrToIntDef(Copy(Fake, N + 1, Length(Fake)), 0);
    Result := False;
  end
  else
    Result := Exec(File, Params, Dir, Show, ewWaitUntilTerminated, Code);
  if not Result then
    Log('Windows did not start bevel95.exe ' + Copy(Params, 1, Pos(' ', Params + ' ') - 1) + ': Windows error ' + IntToStr(Code) + ' (' + SysErrorMessage(Code) + ')');
end;

{ The words when Windows refused to start Bevel95's program (RunBevel False). Kept out of them:
  Windows' own sentence for 225, which frightens and adds nothing (the log has the code). }
function VirusWords: String;
begin
  Result := 'Windows blocked Bevel95''s program as a possible virus. This is a false alarm from your antivirus program: Bevel95 is open source and contains nothing harmful.';
end;

function ProtectionHistory: String;
begin
  Result := '(for Windows'' own: Windows Security > Virus & threat protection > Protection history)';
end;

function MaybeRemoved(Code: Integer): Boolean;
begin
  Result := (Code = ErrorFileNotFound) or (Code = ErrorAccessDenied);
end;

{ One install, update or removal at a time (the review of 2026-12-06): the lock BusyMutex is taken by
  CreateMutex itself, so two runs started at the same moment cannot both take it. False when another
  holds it. When Windows refuses the lock itself, it goes on as before the lock existed (logged). }
function TakeBusy: Boolean;
begin
  BusyHandle := CreateMutexW(0, 0, BusyMutex);
  if BusyHandle = 0 then
  begin
    Log('the install-or-remove lock could not be made (' + SysErrorMessage(DLLGetLastError) + '); going on without it');
    Result := True;
  end
  else
    Result := DLLGetLastError <> ErrorAlreadyExists;
end;

{ (platform/win/src/install.rs: BUSY, the same words) }
function BusyWords: String;
begin
  Result := 'Another installation or removal of Bevel95 is running just now. Let it finish, then try again.' + #13#10#13#10 + 'Nothing was changed.';
end;

function InitializeSetup: Boolean;
begin
  Result := TakeBusy;
  if not Result then
  begin
    Log('another install or removal of Bevel95 is running; this installer ends');
    if not BevelSilent then
      MsgBox(BusyWords, mbInformation, MB_OK);
  end;
end;

{ "Before you install" has no "click Next" line (InfoBeforeClickLabel is empty): the note's box takes
  the line's place, so no empty band stands between the page's heading and the note. }
procedure InitializeWizard;
var
  Gap: Integer;
begin
  Gap := WizardForm.InfoBeforeMemo.Top - WizardForm.InfoBeforeClickLabel.Top;
  if Gap > 0 then
  begin
    WizardForm.InfoBeforeClickLabel.Visible := False;
    WizardForm.InfoBeforeMemo.Top := WizardForm.InfoBeforeClickLabel.Top;
    WizardForm.InfoBeforeMemo.Height := WizardForm.InfoBeforeMemo.Height + Gap;
  end;
end;

{ "Before you install" (the first page, InfoBeforeFile) is for a first install only: over an
  installed copy (its bevel95.exe in the folder, as PrepareToInstall tells an update) the person has
  read it already. (WizardDirValue: the folder, /DIR included; the app constant is not known yet
  here.) }
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpInfoBefore) and FileExists(AddBackslash(WizardDirValue) + 'bevel95.exe');
end;

{ Cancel on "Before you install" ends Setup at once: nothing has been done yet, so Inno's own
  "Exit Setup?" question is left out there (it stays on the later pages). }
procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  if CurPageID = wpInfoBefore then
  begin
    Log('the person chose Cancel on "Before you install": nothing was installed');
    Confirm := False;
  end;
end;

{ Starts the installed bar through Explorer, as the desktop shortcut starts it (directly in
  Bevel95's test mode, so that its scratch place is kept). }
procedure StartBar;
var
  Code: Integer;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Exec(ExpandConstant('{app}\bevel95.exe'), '', ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, Code)
  else
    Exec(ExpandConstant('{win}\explorer.exe'), '"' + ExpandConstant('{app}\bevel95.exe') + '"', '', SW_SHOWNORMAL, ewNoWait, Code);
end;

function BarRuns: Boolean;
begin
  Result := FindWindowByClassName(BarClass) <> 0;
end;

{ Asks the installed bar whether its art file fits it, as its own start would find it (S5, W8):
  bevel95.exe --art-fits answers 0 then. It starts nothing; an older bar that does not know the
  question answers 2, and is not started. }
function InstalledBarFits: Boolean;
var
  Code: Integer;
begin
  Result := Exec(ExpandConstant('{app}\bevel95.exe'), '--art-fits', ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);
  if not Result then
    Log('the installed bar does not say its pictures fit it; it is not started');
end;

{ The only way the script starts the bar after files may have changed: when its art file fits it. }
procedure StartBarIfItFits;
begin
  if InstalledBarFits then
    StartBar;
end;

{ A file to be replaced that something holds for a moment (an antivirus scan) is waited for, up to
  3 seconds, before Inno replaces it; still held, Inno's own error follows (Try again, Skip, Cancel). }
procedure WaitForFile(Name: String);
var
  Path: String;
  I: Integer;
  Stream: TFileStream;
  Free: Boolean;
begin
  Path := ExpandConstant('{app}\' + Name);
  if not FileExists(Path) then
    Exit;
  for I := 1 to 12 do
  begin
    Free := True;
    try
      Stream := TFileStream.Create(Path, fmOpenReadWrite or fmShareExclusive);
      Stream.Free;
    except
      Free := False;
    end;
    if Free then
      Exit;
    Sleep(250);
  end;
  Log('still held after 3 seconds: ' + Name);
end;

function NotLeftOpen(FileName: String): Boolean;
var
  I: Integer;
begin
  Result := True;
  for I := 0 to GetArrayLength(Answer) - 1 do
    if CompareText(Trim(Answer[I]), 'left ' + FileName) = 0 then
      Result := False;
end;

{ The words of --prepare-install's answer file ("say" lines), one paragraph a line. }
function Said: String;
var
  I: Integer;
  Line: String;
begin
  Result := '';
  for I := 0 to GetArrayLength(Answer) - 1 do
  begin
    Line := Answer[I];
    if (Copy(Line, 1, 4) = 'say ') or (Line = 'say') then
    begin
      if Result <> '' then
        Result := Result + #13#10;
      Result := Result + Copy(Line, 5, Length(Line));
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Bar, AnswerFile, Params: String;
  Code: Integer;
  BarRanBefore: Boolean;
begin
  Result := '';
  SetArrayLength(Answer, 0);
  BarWasClosed := False;
  WasInstalled := FileExists(ExpandConstant('{app}\bevel95.exe'));
  { (Whether a bar ran before: a prepare step that crashed after closing it starts it again, S2.) }
  BarRanBefore := BarRuns;
  ExtractTemporaryFile('bevel95.exe');
  ExtractTemporaryFile('bevel95.dat');
  Bar := ExpandConstant('{tmp}\bevel95.exe');
  AnswerFile := ExpandConstant('{tmp}\prepare-answer.txt');
  DeleteFile(AnswerFile);
  Params := '--prepare-install "' + ExpandConstant('{app}') + '" "' + AnswerFile + '"';
  if BevelSilent then
    Params := Params + ' --silent';
  { Windows refused to start it (an antivirus, 2026-12-08): none of Bevel95's code ran. }
  if not RunBevel(Bar, Params, ExpandConstant('{tmp}'), SW_SHOWNORMAL, Code) then
  begin
    if Code = ErrorVirusInfected then
      Result := VirusWords + #13#10#13#10 + 'You can allow it in your antivirus ' + ProtectionHistory + ', or use the portable zip from the same download page instead.' + #13#10#13#10 + 'Nothing was changed.'
    else if MaybeRemoved(Code) then
      Result := 'Bevel95''s program could not be started: it is missing or blocked just after it was unpacked. An antivirus program may have removed it: see your antivirus''s history ' + ProtectionHistory + ', or use the portable zip from the same download page.' + #13#10#13#10 + 'Nothing was changed.'
    else
      Result := 'Bevel95 could not prepare the installation (' + SysErrorMessage(Code) + '). Nothing was changed.';
    Exit;
  end;
  if FileExists(AnswerFile) then
    LoadStringsFromFile(AnswerFile, Answer);
  case Code of
    Prepared: ;
    PreparedBarClosed: BarWasClosed := True;
    PrepareCancelled, PrepareCannot:
      begin
        Result := Said;
        if Result = '' then
          Result := 'Bevel95 cannot be installed just now. Nothing was changed.';
      end;
    PrepareRefused:
      Result := 'Bevel95 installs only into its own folder,' + #13#10 + ExpandConstant('{app}') + #13#10 + 'which must be a plain folder, not a link to another place.' + #13#10#13#10 + 'Nothing was changed.';
  else
    begin
      { It crashed or was ended: it may have closed the bar and set the art file aside already, so
        nothing is claimed about what changed; a bar that ran before and runs no more is started
        again (S2). }
      if WasInstalled and BarRanBefore and not BarRuns then
        StartBarIfItFits;
      Result := 'Bevel95 could not prepare the installation (it ended with code ' + IntToStr(Code) + ').' + #13#10#13#10 + 'Run this installer again. Your settings are kept.';
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Params: String;
  Code: Integer;
begin
  if CurStep <> ssPostInstall then
    Exit;
  if WasInstalled then
    Params := '--finish-install update'
  else
    Params := '--finish-install first';
  if BevelSilent then
    Params := Params + ' --silent';
  if BarWasClosed then
    Params := Params + ' --bar-was-running';
  { Any code but 0 is a failure (the review of 2026-12-04, M1): FinishFailedCode and FinishNotDone
    are Bevel95's own, which said what failed; any other comes from a program that did not carry the
    step out at all (an old bevel95.exe left in place by Skip answers an argument it does not know
    with 2, a crash). }
  FinishHandledBar := False;
  if RunBevel(ExpandConstant('{app}\bevel95.exe'), Params, ExpandConstant('{app}'), SW_SHOWNORMAL, Code) then
  begin
    FinishRan := True;
    FinishHandledBar := (Code = 0) or (Code = FinishFailedCode);
    if Code <> 0 then
    begin
      FinishFailed := True;
      Log('bevel95.exe --finish-install ended with code ' + IntToStr(Code));
      if (Code <> FinishFailedCode) and (Code <> FinishNotDone) then
        SuppressibleMsgBox('Bevel95''s files were copied, but its last installation step did not finish (code ' + IntToStr(Code) + ').' + #13#10#13#10 + 'Run this installer again to repair it. Your settings are kept.', mbError, MB_OK, IDOK);
    end;
  end
  else
  begin
    FinishRan := True;
    FinishFailed := True;
    { Windows refused to start the installed program (an antivirus, 2026-12-08): the files are in
      place, so "Nothing was changed" would not be true. }
    if Code = ErrorVirusInfected then
      SuppressibleMsgBox('The new files are in place, but Bevel95 could not be started.' + #13#10#13#10 + VirusWords + #13#10#13#10 + 'You can allow it in your antivirus ' + ProtectionHistory + ', then run this installer again to finish. Your settings are kept.', mbError, MB_OK, IDOK)
    else if MaybeRemoved(Code) then
      SuppressibleMsgBox('The new files are in place, but Bevel95 could not be started: its program is missing or blocked just after it was copied. An antivirus program may have removed it: see your antivirus''s history ' + ProtectionHistory + ', then run this installer again to finish. Your settings are kept.', mbError, MB_OK, IDOK)
    else
      SuppressibleMsgBox('Bevel95''s files were copied, but its last installation step could not be run (' + SysErrorMessage(Code) + ').' + #13#10#13#10 + 'Run this installer again to repair it. Your settings are kept.', mbError, MB_OK, IDOK);
  end;
  { The bar the install closed comes back only when the finish step did not get as far as deciding
    about it, and only when the installed bar says its pictures fit it (the review of 2026-12-05,
    W8; S5). After FinishFailedCode the step already started it, or knew it must not (its pictures do
    not fit), or asked Explorer for it and it was slow: never a second start. }
  if FinishFailed and not FinishHandledBar and BarWasClosed and not BarRuns then
    StartBarIfItFits;
end;

{ The Finished page never says it installed when the last step failed (M1). }
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpFinished) and FinishFailed then
  begin
    WizardForm.FinishedHeadingLabel.Caption := 'Bevel95 was not installed completely';
    WizardForm.FinishedLabel.Caption := 'Its files were copied, but its last installation step failed.' + #13#10#13#10 + 'Run this installer again to repair it. Your settings are kept.';
  end;
end;

{ The installer's exit code is not 0 when the finish step failed (M2). }
function GetCustomSetupExitCode: Integer;
begin
  if FinishFailed then
    Result := ExitFinishFailed
  else
    Result := 0;
end;

{ "Start Bevel95" on the Finished page: offered unless the finish step already started the bar again
  (the install had closed it) or failed. }
function StartOffered: Boolean;
begin
  Result := not FinishFailed and not BarWasClosed;
end;

function StartFile(Param: String): String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := ExpandConstant('{app}\bevel95.exe')
  else
    Result := ExpandConstant('{win}\explorer.exe');
end;

function StartParams(Param: String): String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := ''
  else
    Result := '"' + ExpandConstant('{app}\bevel95.exe') + '"';
end;

{ The bar was closed for the install, which then did not get as far as --finish-install (it was
  cancelled or failed while copying): the installed bar is started again. }
procedure DeinitializeSetup;
begin
  if BarWasClosed and not FinishRan then
    StartBarIfItFits;
end;

{ ---- The uninstaller (decisions.md, "Bevel95 Setup": Inno Setup's uninstaller removes the files) ----
  Bevel95's installed-apps entry runs it with /SILENT, so Inno's own "Are you sure" is skipped and
  Bevel95's own question (No the default) comes instead; Bevel95's questions are silent only under
  /VERYSILENT, or /SILENT with /SUPPRESSMSGBOXES (BevelSilent, as for the installer). The order:
  --prepare-uninstall (usUninstall, before anything is deleted; anything but 0 ends the uninstaller
  with nothing deleted by it), then Inno deletes the program files ([UninstallDelete]) and its own
  files, then the entry goes (usPostUninstall), then the closing words (usDone). }

{ A message of the uninstaller's own, never under BevelSilent. }
procedure TellUninstall(Text: String; Typ: TMsgBoxType);
begin
  if not BevelSilent then
    MsgBox(Text, Typ, MB_OK);
end;

{ Whether Path is a folder of its own: there, a folder, and not a junction or link to another place
  (FILE_ATTRIBUTE_REPARSE_POINT, $400). }
function IsPlainFolder(Path: String): Boolean;
var
  FindRec: TFindRec;
begin
  Result := False;
  if FindFirst(RemoveBackslashUnlessRoot(Path), FindRec) then
  try
    Result := ((FindRec.Attributes and $10) <> 0) and ((FindRec.Attributes and $400) = 0);
  finally
    FindClose(FindRec);
  end;
end;

function NotOwnFolderWords: String;
begin
  Result := 'This uninstaller belongs to Bevel95 in' + #13#10 + ExpandConstant('{app}') + #13#10 + 'which is not Bevel95''s own folder for this account (or not a plain folder).' + #13#10#13#10 + 'Nothing was removed.';
end;

{ The folder test --prepare-uninstall makes, as far as the uninstaller can make it without Bevel95's
  program (M1): the recorded folder is Bevel95's own folder of this account as Bevel95's programs find
  it (the environment's LOCALAPPDATA, else Windows' own folder for it), and it and its programs folder
  are plain folders, not links to another place. What cannot be checked here: that the account is the
  signed-in person's (Bevel95's program compares with the desktop's owner), and the folders' identity
  beyond their names (Bevel95's program compares the files themselves, short names and all). }
function IsOwnFolder: Boolean;
var
  App, Own: String;
begin
  App := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  Own := RemoveBackslashUnlessRoot(ExpandConstant('{%LOCALAPPDATA|{localappdata}}\Bevel95'));
  Result := (CompareText(App, Own) = 0) and IsPlainFolder(App) and (not DirExists(App + '\programs') or IsPlainFolder(App + '\programs'));
end;

{ Bevel95's own program is missing (an antivirus may have removed it) or cannot start (M1): its
  questions cannot be asked. Instead of a removal that can never happen, the person may remove what
  the uninstaller can remove without it: exactly the [UninstallDelete] list, Bevel95's own desktop
  shortcuts and Start with Windows entry when they point at this copy (OwnShortcutsOff,
  StartWithWindowsOff; the person's decision of 2026-12-06), and the entry; nothing of their data.
  No is the default; a silent uninstall answers No (and ends with a non-zero exit code). Running the
  installer again repairs the copy instead. }
procedure ProgramNotRun(Why: String);
begin
  Log('Bevel95''s program could not be run to prepare the removal: ' + Why);
  if not IsOwnFolder then
  begin
    TellUninstall(NotOwnFolderWords, mbError);
    Abort;
  end;
  if BevelSilent then
  begin
    Log('a silent uninstall removes nothing without Bevel95''s program');
    Abort;
  end;
  if MsgBox(Why + ', so its questions cannot be asked.' + #13#10#13#10 + 'Remove Bevel95''s remaining program files, its desktop shortcuts and its Start with Windows entry? Your settings and data are kept.' + #13#10#13#10 + 'To repair this copy instead, choose No and run the Bevel95 installer again: it puts the program back, and Bevel95 can then be removed as usual.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) <> IDYES then
  begin
    Log('the person answered No: nothing was removed');
    Abort;
  end;
  Log('the person answered Yes: the program files, the shortcuts, Start with Windows and the entry are removed');
  FilesOnly := True;
end;

{ Whether the answer file says that this is Bevel95's own answer (its "prepared" line). }
function SaidPrepared: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 0 to GetArrayLength(UninstallAnswer) - 1 do
    if UninstallAnswer[I] = 'prepared' then
      Result := True;
end;

function OlderProgramWords: String;
begin
  Result := 'Bevel95''s program in' + #13#10 + ExpandConstant('{app}') + #13#10 + 'is from an older version of Bevel95, which this uninstaller cannot ask to prepare its removal.' + #13#10#13#10 + 'Run the Bevel95 installer again to bring it up to date, then uninstall.' + #13#10#13#10 + 'Nothing was removed.';
end;

procedure PrepareUninstall;
var
  Bar, AnswerFile, Params: String;
  Code: Integer;
  BarRanBefore: Boolean;
begin
  SetArrayLength(UninstallAnswer, 0);
  FilesOnly := False;
  FilesOnlyLeft := '';
  Bar := ExpandConstant('{app}\bevel95.exe');
  if not FileExists(Bar) then
  begin
    ProgramNotRun('Bevel95''s own program is missing (an antivirus may have removed it)');
    Exit;
  end;
  AnswerFile := ExpandConstant('{tmp}\uninstall-answer.txt');
  DeleteFile(AnswerFile);
  BarRanBefore := BarRuns;
  Params := '--prepare-uninstall "' + ExpandConstant('{app}') + '" "' + AnswerFile + '"';
  if BevelSilent then
    Params := Params + ' --silent';
  if not RunBevel(Bar, Params, ExpandConstant('{tmp}'), SW_SHOWNORMAL, Code) then
  begin
    { (Windows refused to start it: an antivirus, 2026-12-08, where the code says so.) }
    if Code = ErrorVirusInfected then
      ProgramNotRun('Windows blocked Bevel95''s own program as a possible virus (a false alarm from your antivirus program)')
    else if MaybeRemoved(Code) then
      ProgramNotRun('Bevel95''s own program could not be started: it is missing or blocked (an antivirus program may have removed it)')
    else
      ProgramNotRun('Bevel95''s own program could not be started (' + SysErrorMessage(Code) + ')');
    Exit;
  end;
  if FileExists(AnswerFile) then
    LoadStringsFromFile(AnswerFile, UninstallAnswer);
  if (Code = UninstallPrepared) and not SaidPrepared then
  begin
    { 0 without Bevel95's "prepared" line: not this job's answer (an older program that ended
      early). Nothing is deleted. }
    Log('bevel95.exe --prepare-uninstall ended with 0 but without its answer; taken for an older program');
    Code := OlderProgram;
  end;
  case Code of
    UninstallPrepared, UninstallPreparedUnsaid: ;
    { No, Cancel, or something that stopped it: Bevel95 said so itself (unless silent). }
    UninstallCancelled, UninstallStopped:
      Abort;
    UninstallRefused:
      begin
        TellUninstall(NotOwnFolderWords, mbError);
        Abort;
      end;
    UninstallNoArguments:
      begin
        TellUninstall('This uninstaller did not give Bevel95''s program what it needs to prepare the removal (code ' + IntToStr(Code) + ').' + #13#10#13#10 + 'Run the Bevel95 installer again to repair it, then uninstall.' + #13#10#13#10 + 'Nothing was removed.', mbError);
        Abort;
      end;
    UninstallNoAnswerFile:
      begin
        TellUninstall('Bevel95''s program could not write its answer into the uninstaller''s temporary folder:' + #13#10 + AnswerFile + #13#10#13#10 + 'Try again; if it happens again, restart Windows first.' + #13#10#13#10 + 'Nothing was removed.', mbError);
        Abort;
      end;
    OlderProgram:
      begin
        Log('bevel95.exe does not know --prepare-uninstall (an older version)');
        TellUninstall(OlderProgramWords, mbError);
        Abort;
      end;
  else
    begin
      { It crashed or was ended part way: nothing is claimed about what it removed. A bar that ran
        before and runs no more is started again. }
      if BarRanBefore and not BarRuns then
        StartBarIfItFits;
      TellUninstall('Bevel95 could not prepare its removal (it ended with code ' + IntToStr(Code) + ').' + #13#10#13#10 + 'Its program files were not removed. Run the uninstaller again.', mbError);
      Abort;
    end;
  end;
end;

{ Bevel95's own installed-apps entry, as Bevel95 writes it (platform/win/src/install.rs: entry_key;
  under the scratch key in Bevel95's test mode). }
function EntryKey: String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := 'Software\' + GetEnv('BEVEL95_SETUP_TEST') + '\Uninstall\Bevel95'
  else
    Result := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Bevel95';
end;

{ The entry goes last, and only when it names this folder (as Bevel95's own remove_entry). }
procedure RemoveEntry;
var
  Location: String;
begin
  if RegQueryStringValue(HKCU, EntryKey, 'InstallLocation', Location) then
  begin
    if CompareText(RemoveBackslashUnlessRoot(Location), RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) = 0 then
    begin
      if not RegDeleteKeyIncludingSubkeys(HKCU, EntryKey) then
        Log('the installed-apps entry could not be removed');
    end
    else
      Log('the installed-apps entry names another folder; it was left');
  end;
end;

{ The program files still there after the uninstaller (held by something else), one a line. }
procedure NoteIfLeft(var List: String; Name: String);
begin
  if FileExists(ExpandConstant('{app}\' + Name)) then
    List := List + #13#10 + ExpandConstant('{app}\' + Name);
end;

function LeftFiles: String;
begin
  Result := '';
  NoteIfLeft(Result, 'bevel95.exe');
  NoteIfLeft(Result, 'bevel95.dat');
  NoteIfLeft(Result, 'restore-taskbar.exe');
  NoteIfLeft(Result, 'programs\bevel-help.exe');
  NoteIfLeft(Result, 'programs\folders.exe');
  NoteIfLeft(Result, 'programs\progman.exe');
  NoteIfLeft(Result, 'programs\minefield.exe');
  NoteIfLeft(Result, 'programs\solitaire.exe');
  NoteIfLeft(Result, 'programs\hearts.exe');
  NoteIfLeft(Result, 'programs\calculator.exe');
  NoteIfLeft(Result, 'programs\explorer-web.exe');
  NoteIfLeft(Result, 'programs\paint.exe');
  NoteIfLeft(Result, 'programs\notepad.exe');
  NoteIfLeft(Result, 'programs\mail.exe');
end;

{ When program files are left after the uninstaller (held by something: S3), the entry stays, named as
  not removed completely, with a command that can still finish the job: bevel95.exe --uninstall when
  it is among them (Remove without an uninstaller), else Explorer opening the folder, where the person
  deletes what is left (the uninstaller has deleted itself; nothing else of Bevel95's could run). Only
  when the entry names this folder; never a quiet command. }
procedure KeepEntryForLeftFiles;
var
  Location, Command: String;
begin
  if not RegQueryStringValue(HKCU, EntryKey, 'InstallLocation', Location) then
  begin
    Log('program files were left, and there is no installed-apps entry to keep');
    Exit;
  end;
  if CompareText(RemoveBackslashUnlessRoot(Location), RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) <> 0 then
  begin
    Log('the installed-apps entry names another folder; it was left');
    Exit;
  end;
  if FileExists(ExpandConstant('{app}\bevel95.exe')) then
    Command := '"' + ExpandConstant('{app}\bevel95.exe') + '" --uninstall'
  else
    Command := '"' + ExpandConstant('{win}\explorer.exe') + '" "' + ExpandConstant('{app}') + '"';
  if RegWriteStringValue(HKCU, EntryKey, 'UninstallString', Command) and RegWriteStringValue(HKCU, EntryKey, 'DisplayName', 'Bevel95 (not removed completely)') then
    Log('program files were left: the installed-apps entry was kept, its Uninstall now ' + Command)
  else
    Log('program files were left, and the installed-apps entry could not be rewritten');
  RegDeleteValue(HKCU, EntryKey, 'QuietUninstallString');
end;

{ Where Bevel95's desktop shortcuts are (platform/win/src/install.rs: desktop_dir): the person's
  desktop, or in Bevel95's test mode a Desktop folder beside the installed folder. }
function DesktopFolder: String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := ExtractFileDir(RemoveBackslashUnlessRoot(ExpandConstant('{app}'))) + '\Desktop'
  else
    Result := ExpandConstant('{userdesktop}');
end;

{ The text in Buffer up to its first null. }
function UpToNull(Buffer: String): String;
var
  N: Integer;
begin
  N := Pos(#0, Buffer);
  if N > 0 then
    Result := Copy(Buffer, 1, N - 1)
  else
    Result := Trim(Buffer);
end;

{ A shortcut file's target and arguments, read by Windows' own shortcut object (never resolved:
  nothing is searched for). False when it is not there or cannot be read. }
function ShortcutOf(Link: String; var Target, Args: String): Boolean;
var
  Obj: IUnknown;
  ShellLink: IShellLinkW;
  PersistFile: IPersistFile;
  FindData: TWin32FindDataW;
begin
  Result := False;
  if not FileExists(Link) then
    Exit;
  try
    Obj := CreateComObject(StringToGuid(CLSID_ShellLink));
    ShellLink := IShellLinkW(Obj);
    PersistFile := IPersistFile(Obj);
    OleCheck(PersistFile.Load(Link, 0));
    Target := StringOfChar(' ', 1024);
    OleCheck(ShellLink.GetPath(Target, 1024, FindData, 0));
    Target := UpToNull(Target);
    Args := StringOfChar(' ', 1024);
    OleCheck(ShellLink.GetArguments(Args, 1024));
    Args := UpToNull(Args);
    Result := True;
  except
    Log('a desktop shortcut of Bevel95''s name could not be read: ' + GetExceptionMessage);
  end;
end;

{ Removes the desktop shortcut Name when it is Bevel95's own of this copy, as Bevel95's own Remove
  judges (install.rs: own_links_on): it points at this copy's bevel95.exe (by its path: the file
  itself is gone); an exit shortcut either at this copy's restore-taskbar.exe with no arguments
  (since 2026-12-06) or at its bevel95.exe with exactly --restore (every earlier install). Anything
  else of that name is left. One that could not be deleted is added to NotRemoved. }
procedure RemoveOwnLink(var NotRemoved: String; Name: String; ExitShortcut: Boolean);
var
  Link, Target, Args: String;
  ToBar, ToRestore: Boolean;
begin
  Link := AddBackslash(DesktopFolder) + Name + '.lnk';
  if not ShortcutOf(Link, Target, Args) then
    Exit;
  ToBar := CompareText(Target, ExpandConstant('{app}\bevel95.exe')) = 0;
  ToRestore := ExitShortcut and (CompareText(Target, ExpandConstant('{app}\restore-taskbar.exe')) = 0);
  if not ToBar and not ToRestore then
  begin
    Log('the desktop shortcut "' + Name + '" points elsewhere; it was left');
    Exit;
  end;
  if (ToBar and ExitShortcut and (Trim(Args) <> '--restore')) or (ToRestore and (Trim(Args) <> '')) then
  begin
    Log('the desktop shortcut "' + Name + '" does something else; it was left');
    Exit;
  end;
  if DeleteFile(Link) then
    Log('the desktop shortcut "' + Name + '" was removed')
  else
  begin
    Log('the desktop shortcut "' + Name + '" could not be removed');
    NotRemoved := NotRemoved + #13#10 + Link;
  end;
end;

{ Bevel95's own desktop shortcuts of this copy: the start shortcut and the exit shortcut of every
  name it has had (core/src/own_shortcuts.rs: START_NAME, exit_names). Gives the ones that could not
  be removed, one a line. }
function OwnShortcutsOff: String;
begin
  Result := '';
  RemoveOwnLink(Result, 'Bevel95', False);
  RemoveOwnLink(Result, 'Exit Bevel95 - Return to Windows 11', True);
  RemoveOwnLink(Result, 'Exit Bevel95 - Return to Windows 10', True);
  RemoveOwnLink(Result, 'Restore Windows taskbar', True);
end;

{ The Start with Windows key and Task Manager's switch for it (autostart.rs: run_key, approved_key;
  under the scratch key in Bevel95's test mode). }
function RunKey: String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := 'Software\' + GetEnv('BEVEL95_SETUP_TEST') + '\Run'
  else
    Result := 'Software\Microsoft\Windows\CurrentVersion\Run';
end;

function ApprovedKey: String;
begin
  if GetEnv('BEVEL95_SETUP_TEST') <> '' then
    Result := 'Software\' + GetEnv('BEVEL95_SETUP_TEST') + '\StartupApproved'
  else
    Result := 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run';
end;

{ Start with Windows off, as Bevel95's own Remove does (autostart::points_to, then set(false)): only
  when the value "Bevel95" holds this copy's quoted bevel95.exe; then that value and Task Manager's
  switch of the same name go. Gives what could not be removed (empty when nothing was left). }
function StartWithWindowsOff: String;
var
  Value: String;
begin
  Result := '';
  if not RegQueryStringValue(HKCU, RunKey, RunValue, Value) then
    Exit;
  if CompareText(Trim(Value), '"' + ExpandConstant('{app}\bevel95.exe') + '"') <> 0 then
  begin
    Log('the Start with Windows entry belongs to another copy; it was left');
    Exit;
  end;
  if RegDeleteValue(HKCU, RunKey, RunValue) then
  begin
    Log('the Start with Windows entry was removed');
    if RegValueExists(HKCU, ApprovedKey, RunValue) and not RegDeleteValue(HKCU, ApprovedKey, RunValue) then
      Log('Task Manager''s note about the Start with Windows entry could not be removed');
  end
  else
  begin
    Log('the Start with Windows entry could not be removed');
    Result := #13#10 + 'Bevel95''s Start with Windows entry (switch it off in Task Manager''s Startup apps)';
  end;
end;

procedure AfterTheFiles;
begin
  if FilesOnly then
    FilesOnlyLeft := OwnShortcutsOff + StartWithWindowsOff;
  if LeftFiles <> '' then
    KeepEntryForLeftFiles
  else
    RemoveEntry;
end;

{ What the person reads when program files are left: Bevel95 is not removed completely, and how to
  finish (the entry kept by KeepEntryForLeftFiles). }
function LeftAdvice: String;
begin
  if FileExists(ExpandConstant('{app}\bevel95.exe')) then
    Result := 'So Bevel95 is not removed completely, and it stays in Windows'' list of installed apps. Once nothing uses these files (an antivirus scan may hold them for a moment), choose Uninstall there again.'
  else
    Result := 'So Bevel95 is not removed completely, and it stays in Windows'' list of installed apps: its Uninstall there opens this folder. Delete these files by hand once nothing uses them.';
end;

{ The closing words: what --prepare-uninstall said (or, after Bevel95's own program could not be run,
  what was removed and kept), then any program file that could not be deleted. They never claim more
  than happened (S2): Bevel95's own words of a failure stay, and the left program files come after. }
procedure ShowClosingWords;
var
  Head, Notes, Line, Left: String;
  I: Integer;
  Warn: Boolean;
begin
  Head := '';
  Notes := '';
  Warn := False;
  for I := 0 to GetArrayLength(UninstallAnswer) - 1 do
  begin
    Line := UninstallAnswer[I];
    if (Copy(Line, 1, 5) = 'done ') or (Line = 'done') then
    begin
      if Head <> '' then
        Head := Head + #13#10;
      Head := Head + Copy(Line, 6, Length(Line));
    end
    else if (Copy(Line, 1, 4) = 'say ') or (Line = 'say') then
    begin
      if Notes <> '' then
        Notes := Notes + #13#10;
      Notes := Notes + Copy(Line, 5, Length(Line));
    end
    else if Line = 'warn' then
      Warn := True;
  end;
  if FilesOnly then
  begin
    Head := 'Bevel95 was removed. Your settings and data were kept in' + #13#10 + ExpandConstant('{app}');
    Notes := '';
    if FilesOnlyLeft <> '' then
    begin
      Warn := True;
      Head := 'Bevel95 was removed, all but what is named below. Your settings and data were kept in' + #13#10 + ExpandConstant('{app}');
      Notes := 'These could not be removed: delete them by hand:' + FilesOnlyLeft;
    end;
  end;
  Left := LeftFiles;
  if Left <> '' then
  begin
    Log('program files left after the uninstaller:' + Left);
    Warn := True;
    if FilesOnly then
      Head := 'These of Bevel95''s program files could not be removed:' + Left + #13#10#13#10 + 'Your settings and data were kept in' + #13#10 + ExpandConstant('{app}')
    else if (Head = '') or (Head = 'Bevel95 was removed from this computer.') then
      Head := 'Bevel95''s settings and shortcuts were removed, but these of its program files could not be:' + Left
    else
      { Bevel95's own words of what else failed stay (S2). }
      Head := Head + #13#10#13#10 + 'These of its program files could not be removed either:' + Left;
    Head := Head + #13#10#13#10 + LeftAdvice;
  end;
  if Head = '' then
    Head := 'Bevel95 was removed from this computer.';
  if Notes <> '' then
    Head := Head + #13#10#13#10 + Notes;
  if Warn then
    TellUninstall(Head, mbError)
  else
    TellUninstall(Head, mbInformation);
end;

{ One install, update or removal at a time (BusyMutex): an uninstaller started while an installer or
  another uninstaller runs says so and ends, before anything is asked or removed. }
function InitializeUninstall: Boolean;
begin
  Result := TakeBusy;
  if not Result then
  begin
    Log('another install or removal of Bevel95 is running; this uninstaller ends');
    if not BevelSilent then
      MsgBox(BusyWords, mbInformation, MB_OK);
  end;
end;

{ Whether Name is an art file an update kept, exactly by Bevel95's own rule
  (bevel_core::art_file::is_old_file_name): bevel95.old.dat, bevel95.old.<16 hex digits>.dat,
  bevel95.old.<1 to 10 digits>.dat or bevel95.old.other.dat, case aside. Any other name, such as a
  copy the person kept, stays (an outside review of 2026-12-12, finding 15). }
function IsOldArtName(Name: String): Boolean;
var
  Lower, Middle: String;
  I: Integer;
  Hex, Digits: Boolean;
begin
  Lower := Lowercase(Name);
  Result := Lower = 'bevel95.old.dat';
  if Result then
    Exit;
  if (Length(Lower) < 17) or (Copy(Lower, 1, 12) <> 'bevel95.old.') or (Copy(Lower, Length(Lower) - 3, 4) <> '.dat') then
    Exit;
  Middle := Copy(Lower, 13, Length(Lower) - 16);
  if Middle = 'other' then
  begin
    Result := True;
    Exit;
  end;
  Hex := Length(Middle) = 16;
  Digits := (Length(Middle) >= 1) and (Length(Middle) <= 10);
  for I := 1 to Length(Middle) do
    if Pos(Middle[I], '0123456789') = 0 then
    begin
      Digits := False;
      if Pos(Middle[I], 'abcdef') = 0 then
        Hex := False;
    end;
  Result := Hex or Digits;
end;

{ The old art files an update kept in the folder (IsOldArtName), deleted before [UninstallDelete] runs, so
  that the folder can go when it is empty. }
procedure DeleteOldArtFiles;
var
  FindRec: TFindRec;
  Dir: String;
begin
  Dir := ExpandConstant('{app}');
  if FindFirst(Dir + '\bevel95.old.*', FindRec) then
  try
    repeat
      if ((FindRec.Attributes and FILE_ATTRIBUTE_DIRECTORY) = 0) and IsOldArtName(FindRec.Name) then
        if not DeleteFile(Dir + '\' + FindRec.Name) then
          Log('an old art file could not be deleted');
    until not FindNext(FindRec);
  finally
    FindClose(FindRec);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  case CurUninstallStep of
    usUninstall:
      begin
        PrepareUninstall;
        DeleteOldArtFiles;
      end;
    usPostUninstall: AfterTheFiles;
    usDone: ShowClosingWords;
  end;
end;

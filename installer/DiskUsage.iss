; Bộ cài cho người dùng hiện tại, không cần quyền quản trị.
; Chạy qua installer\build.ps1, nơi truyền vào AppVersion và Source.

#ifndef AppVersion
  #error Hãy chạy installer\build.ps1
#endif

[Setup]
; Giữ nguyên mã này mãi mãi: nhờ nó bản mới cài đè lên đúng bản cũ.
AppId={{6A0F3C52-6B0E-4C0B-9E6B-6D1E0E0C7D35}
AppName=Disk Usage
AppVersion={#AppVersion}
AppVerName=Disk Usage {#AppVersion}
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\DiskUsage
DisableProgramGroupPage=yes
DefaultGroupName=Disk Usage
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19045
; App đang mở thì yêu cầu người dùng đóng. Không tự tắt.
AppMutex=DiskUsage.App
CloseApplications=no
SetupIconFile=..\crates\app\assets\icon.ico
UninstallDisplayIcon={app}\DiskUsage.exe
UninstallDisplayName=Disk Usage
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
OutputDir=..\dist
OutputBaseFilename=DiskUsage-{#AppVersion}-setup

[Languages]
Name: "vi"; MessagesFile: "Vietnamese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
vi.DesktopIcon=Tạo lối tắt trên màn hình Desktop
en.DesktopIcon=Create a desktop shortcut
vi.Open=Mở Disk Usage
en.Open=Open Disk Usage
vi.ForgetData=Xoá luôn lịch sử quét và cài đặt của Disk Usage?%n%nKhông xoá thì lần cài sau vẫn dùng tiếp được. Tệp của bạn không bị đụng tới trong cả hai trường hợp.
en.ForgetData=Also delete the scan history and settings of Disk Usage?%n%nIf you keep them, they will be there when you install it again. Your own files are not touched either way.
vi.CleanUpFailed=Chưa gỡ được hết lịch tự quét hoặc dữ liệu của app.%n%nMở Task Scheduler và xoá tác vụ có tên bắt đầu bằng "DiskUsage-" nếu còn. Dữ liệu của app nằm ở %LOCALAPPDATA%\DiskUsage.
en.CleanUpFailed=The scan schedule or the data of the app could not be removed completely.%n%nOpen Task Scheduler and delete the task whose name starts with "DiskUsage-" if it is still there. The data of the app is in %LOCALAPPDATA%\DiskUsage.
vi.OldCaption=Máy đã có Disk Usage %1
en.OldCaption=Disk Usage %1 is already installed
vi.OldDescription=Chọn cách cài bản %1.
en.OldDescription=Choose how to install version %1.
vi.OldExplain=Cách nào cũng giữ lại lịch sử quét, cài đặt và lịch tự quét. Tệp của bạn không bị đụng tới.
en.OldExplain=Either way your scan history, settings and scan schedule are kept. Your own files are not touched.
vi.OldRemove=Gỡ bản %1 rồi cài bản %2
en.OldRemove=Uninstall version %1, then install version %2
vi.OldOver=Cài đè lên bản đang có
en.OldOver=Install over the existing version
vi.Removing=Đang gỡ Disk Usage %1...
en.Removing=Uninstalling Disk Usage %1...
vi.RemoveFailed=Chưa gỡ được Disk Usage %1.%n%nHãy đóng app nếu nó đang mở, rồi bấm Quay lại và Cài đặt để thử lại. Bạn cũng có thể quay lại và chọn cài đè.
en.RemoveFailed=Disk Usage %1 could not be uninstalled.%n%nClose the app if it is open, then go back and click Install to try again. You can also go back and choose to install over it.
vi.Older=Máy đang có Disk Usage %1, mới hơn bản %2 bạn sắp cài.%n%nBản cũ hơn có thể không đọc được lịch sử quét của bản mới. Vẫn cài bản %2?
en.Older=Disk Usage %1 is installed, which is newer than version %2 that you are about to install.%n%nThe older version may not be able to read the scan history of the newer one. Install version %2 anyway?

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Source}\DiskUsage.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\*.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\*.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Disk Usage"; Filename: "{app}\DiskUsage.exe"
Name: "{autodesktop}\Disk Usage"; Filename: "{app}\DiskUsage.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\DiskUsage.exe"; Description: "{cm:Open}"; Flags: nowait postinstall skipifsilent

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{6A0F3C52-6B0E-4C0B-9E6B-6D1E0E0C7D35}_is1';

var
  { Bản đang có trên máy. Trống nghĩa là chưa cài. }
  OldVersion, OldUninstaller: String;
  OldPage: TInputOptionWizardPage;
  Removed: Boolean;

function InitializeSetup: Boolean;
var
  Old, New: Int64;
begin
  Result := True;
  if not RegQueryStringValue(HKCU, UninstallKey, 'UninstallString', OldUninstaller) then
    exit;
  OldUninstaller := RemoveQuotes(OldUninstaller);
  { Thư mục app bị xoá tay thì không còn gì để gỡ. }
  if not FileExists(OldUninstaller) then
    exit;
  if not RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', OldVersion) then
    exit;
  if StrToVersion(OldVersion, Old) and StrToVersion('{#AppVersion}', New) and
      (ComparePackedVersion(Old, New) > 0) then
    { Cài im lặng thì không hạ phiên bản. }
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('Older'), [OldVersion, '{#AppVersion}']),
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

procedure InitializeWizard;
begin
  if OldVersion = '' then
    exit;
  OldPage := CreateInputOptionPage(wpWelcome,
    FmtMessage(CustomMessage('OldCaption'), [OldVersion]),
    FmtMessage(CustomMessage('OldDescription'), ['{#AppVersion}']),
    CustomMessage('OldExplain'), True, False);
  OldPage.Add(FmtMessage(CustomMessage('OldRemove'), [OldVersion, '{#AppVersion}']));
  OldPage.Add(CustomMessage('OldOver'));
  OldPage.SelectedValueIndex := 0;
end;

{ Cài im lặng thì cài đè, trừ khi có /REPLACE=1. }
function WantsRemoval: Boolean;
begin
  if OldVersion = '' then
    Result := False
  else if WizardSilent then
    Result := ExpandConstant('{param:REPLACE|0}') = '1'
  else
    Result := OldPage.SelectedValueIndex = 0;
end;

{ Chạy sau khi người dùng bấm Cài đặt. Trả về chữ thì dừng và cho thử lại. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode, Waited: Integer;
begin
  Result := '';
  if Removed or not WantsRemoval then
    exit;
  WizardForm.PreparingLabel.Caption := FmtMessage(CustomMessage('Removing'), [OldVersion]);
  WizardForm.PreparingLabel.Visible := True;
  WizardForm.Update;
  { Im lặng thì bộ gỡ giữ lịch sử và cài đặt. }
  if Exec(OldUninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART', '', SW_HIDE,
      ewWaitUntilTerminated, ResultCode) and (ResultCode = 0) then
  begin
    { Bộ gỡ tự xoá mình sau cùng. Cài sớm hơn thì file mới có thể bị xoá theo. }
    Waited := 0;
    while (FileExists(OldUninstaller) or RegKeyExists(HKCU, UninstallKey)) and (Waited < 30000) do
    begin
      Sleep(100);
      Waited := Waited + 100;
    end;
    Removed := not FileExists(OldUninstaller) and not RegKeyExists(HKCU, UninstallKey);
  end;
  if not Removed then
    Result := FmtMessage(CustomMessage('RemoveFailed'), [OldVersion]);
end;

{ Bộ gỡ đã xoá lịch tự quét, app đăng ký lại theo cài đặt còn giữ. Không được
  thì app tự làm khi mở lần tới. }
procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if (CurStep = ssPostInstall) and Removed then
    Exec(ExpandConstant('{app}\DiskUsage.exe'), '--restore-schedule', '', SW_HIDE,
      ewWaitUntilTerminated, ResultCode);
end;

{ Lịch và dữ liệu do chính app gỡ, vì chỉ app biết nó đã tạo những gì. }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Parameters: String;
  ResultCode: Integer;
begin
  if CurUninstallStep <> usUninstall then
    exit;
  Parameters := '--uninstall';
  { Gỡ im lặng thì giữ dữ liệu. }
  if SuppressibleMsgBox(CustomMessage('ForgetData'), mbConfirmation,
      MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    Parameters := Parameters + ' --forget';
  if not Exec(ExpandConstant('{app}\DiskUsage.exe'), Parameters, '', SW_HIDE,
      ewWaitUntilTerminated, ResultCode) or (ResultCode <> 0) then
    SuppressibleMsgBox(CustomMessage('CleanUpFailed'), mbInformation, MB_OK, IDOK);
end;

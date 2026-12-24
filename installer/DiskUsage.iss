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

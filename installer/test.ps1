# Thử bộ cài trên máy của GitHub. KHÔNG chạy trên máy đang dùng: nó cài, gỡ và
# ghi đè cài đặt thật của Disk Usage.
param(
    [Parameter(Mandatory)][string]$Setup,
    # Bộ cài của bản đã phát hành. Không có file thì thử với chính bản này.
    [string]$Previous,
    [Parameter(Mandatory)][string]$Version,
    # Nơi để ảnh chụp các màn của bộ cài.
    [Parameter(Mandatory)][string]$Pictures
)
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Chỉ chạy trên GitHub Actions' }

$app = Join-Path $env:LOCALAPPDATA 'Programs\DiskUsage'
$exe = Join-Path $app 'DiskUsage.exe'
$data = Join-Path $env:LOCALAPPDATA 'DiskUsage'
$settings = Join-Path $data 'settings.json'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6A0F3C52-6B0E-4C0B-9E6B-6D1E0E0C7D35}_is1'
$Setup = (Resolve-Path $Setup).Path
$old = if ($Previous -and (Test-Path $Previous)) { (Resolve-Path $Previous).Path } else { $Setup }

function Invoke-Silently([string]$Program, [string[]]$More) {
    $arguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $More
    (Start-Process $Program -ArgumentList $arguments -Wait -PassThru).ExitCode
}
function Assert([bool]$Condition, [string]$What) {
    if (-not $Condition) { throw "Sai: $What" }
    "Đúng: $What"
}
function Get-Tasks { @(Get-ScheduledTask | Where-Object TaskName -like 'DiskUsage-*') }
function Assert-Installed([string]$How) {
    Assert ((Get-Item $exe).VersionInfo.ProductVersion -eq $Version) "$How`: file là bản $Version"
    Assert ((Get-ItemProperty $key).DisplayVersion -eq $Version) "$How`: Windows ghi bản $Version"
    Assert (Test-Path (Join-Path $app 'unins000.exe')) "$How`: còn bộ gỡ"
    Assert ((Get-FileHash $settings).Hash -eq $before) "$How`: cài đặt còn nguyên"
    Assert ((Get-Content (Join-Path $data 'history.db') -Raw) -eq 'history') "$How`: lịch sử còn nguyên"
}

Assert ((Invoke-Silently $old) -eq 0) 'cài bản trước'
"Bản trước: $((Get-Item $exe).VersionInfo.ProductVersion)"
New-Item -ItemType Directory -Force $data | Out-Null
$place = $env:USERPROFILE.Replace('\', '\\')
[IO.File]::WriteAllText($settings, "{`"version`":1,`"places`":[`"$place`"],`"schedule`":{`"enabled`":true,`"hours`":[9,21],`"places`":[`"$place`"],`"skip_on_battery`":true}}")
[IO.File]::WriteAllText((Join-Path $data 'history.db'), 'history')
$before = (Get-FileHash $settings).Hash

# Như người dùng: mở bộ cài, để nguyên lựa chọn có sẵn và bấm qua từng màn.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = (Resolve-Path $Pictures).Path
function Save-Picture([string]$Name) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bitmap = [System.Drawing.Bitmap]::new($area.Width, $area.Height)
    [System.Drawing.Graphics]::FromImage($bitmap).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $bitmap.Save((Join-Path $Pictures "$Name.png"))
}
$log = Join-Path $Pictures 'setup.log'
Start-Process $Setup -ArgumentList '/LANG=vi', "/LOG=`"$log`""
Start-Sleep 8
$shell = New-Object -ComObject WScript.Shell
foreach ($page in '1-ban-cu', '2-loi-tat', '3-san-sang') {
    [void]$shell.AppActivate('Cài đặt - Disk Usage')
    Start-Sleep 1
    Save-Picture $page
    $shell.SendKeys('{ENTER}')
    Start-Sleep 1
}
foreach ($i in 1..60) {
    Start-Sleep 1
    if ((Get-Content $log -Raw) -match 'Installation process succeeded') { break }
}
Start-Sleep 3
Save-Picture '4-xong'
Get-Process | Where-Object ProcessName -like 'DiskUsage-setup*' | Stop-Process -Force
Assert ((Get-Content $log -Raw) -match 'Installation process succeeded') 'bấm qua bộ cài'
Assert-Installed 'bấm qua bộ cài'
Assert ((Get-Tasks).Count -eq 1) 'bấm qua bộ cài: có lịch tự quét'

Assert ((Invoke-Silently $Setup '/REPLACE=1') -eq 0) 'gỡ rồi cài, im lặng'
Assert-Installed 'gỡ rồi cài'
Assert ((Get-Tasks).Count -eq 1) 'gỡ rồi cài: có lịch tự quét'

Assert ((Invoke-Silently $Setup) -eq 0) 'cài đè'
Assert-Installed 'cài đè'
Assert ((Get-Tasks).Count -eq 1) 'cài đè: lịch tự quét còn nguyên'

Set-ItemProperty $key DisplayVersion '99.0.0'
Assert ((Invoke-Silently $Setup) -ne 0) 'không tự hạ phiên bản'
Set-ItemProperty $key DisplayVersion $Version

Assert ((Invoke-Silently (Join-Path $app 'unins000.exe')) -eq 0) 'gỡ'
Assert (-not (Test-Path $exe)) 'gỡ: hết file của app'
Assert ((Get-Tasks).Count -eq 0) 'gỡ: hết lịch tự quét'
Assert (Test-Path $settings) 'gỡ im lặng: giữ cài đặt'

# Tạo dist\DiskUsage-<phiên bản>-setup.exe, bản zip và mã SHA-256 của cả hai.
#
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1
#
# Cần Rust và Inno Setup 7. Đóng app trước nếu đang chạy bản trong target\release.
param(
    # ISCC.exe của Inno Setup. Bỏ trống thì tự tìm.
    [string]$Iscc,
    # Dùng DiskUsage.exe đã build sẵn trong target\release.
    [switch]$SkipBuild
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$dist = Join-Path $root 'dist'

function Invoke-Tool([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program thất bại với mã $LASTEXITCODE" }
}

if (-not $Iscc) {
    $keys = 'HKCU:', 'HKLM:', 'HKLM:\SOFTWARE\WOW6432Node' | ForEach-Object {
        $base = if ($_ -like '*WOW*') { $_ } else { "$_\SOFTWARE" }
        "$base\Microsoft\Windows\CurrentVersion\Uninstall\Inno Setup*"
    }
    $Iscc = Get-ItemProperty $keys -ErrorAction SilentlyContinue |
        ForEach-Object { Join-Path $_.InstallLocation 'ISCC.exe' } |
        Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $Iscc) { throw 'Không tìm thấy Inno Setup. Cài nó hoặc truyền -Iscc <đường dẫn ISCC.exe>.' }

Push-Location $root
try {
    if (-not $SkipBuild) {
        Invoke-Tool cargo @('build', '--release', '--locked', '--workspace')
    }
    # --locked in lỗi khi Cargo.lock không khớp, nên phiên bản ở đây luôn đúng.
    $metadata = (Invoke-Tool cargo @('metadata', '--format-version', '1', '--locked',
            '--filter-platform', 'x86_64-pc-windows-msvc')) | ConvertFrom-Json
    $app = $metadata.packages | Where-Object name -eq 'diskusage-app'
    $version = $app.version
    $exe = Join-Path $root 'target\release\DiskUsage.exe'
    $built = (Get-Item $exe).VersionInfo.ProductVersion
    if ($built -ne $version) { throw "DiskUsage.exe là bản $built, không phải $version" }

    # Thư mục này do script tạo ra, làm lại từ đầu mỗi lần.
    $stage = Join-Path $dist 'stage'
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -ItemType Directory -Force $stage | Out-Null
    Copy-Item $exe, (Join-Path $root 'THIRD_PARTY.md') $stage
    & (Join-Path $PSScriptRoot 'licenses.ps1') -Metadata $metadata -Out (Join-Path $stage 'LICENSES.txt')

    $setup = Join-Path $dist "DiskUsage-$version-setup.exe"
    $zip = Join-Path $dist "DiskUsage-$version-x64.zip"
    foreach ($old in $setup, $zip) { if (Test-Path $old) { Remove-Item $old } }
    Invoke-Tool $Iscc @('/Qp', "/DAppVersion=$version", "/DSource=$stage",
        (Join-Path $PSScriptRoot 'DiskUsage.iss'))
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip

    foreach ($file in $setup, $zip) {
        $hash = (Get-FileHash $file -Algorithm SHA256).Hash.ToLower()
        $name = Split-Path $file -Leaf
        # Cùng định dạng với sha256sum, để kiểm bằng công cụ nào cũng được.
        [IO.File]::WriteAllText("$file.sha256", "$hash  $name`n")
        '{0}  {1}  {2:N1} MB' -f $hash, $name, ((Get-Item $file).Length / 1MB)
    }
} finally {
    Pop-Location
}

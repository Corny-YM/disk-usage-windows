# Gom giấy phép của mọi thư viện nằm trong DiskUsage.exe vào một file, vì phần
# lớn giấy phép đòi gửi kèm nguyên văn. build.ps1 gọi file này.
param([Parameter(Mandatory)]$Metadata, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'

$packages = @{}
foreach ($package in $Metadata.packages) { $packages[$package.id] = $package }
$nodes = @{}
foreach ($node in $Metadata.resolve.nodes) { $nodes[$node.id] = $node }

# Đi theo các phụ thuộc thường, bỏ qua thứ chỉ dùng khi build hoặc test.
$seen = @{}
$queue = New-Object System.Collections.Queue
$Metadata.packages | Where-Object name -eq 'diskusage-app' | ForEach-Object { $queue.Enqueue($_.id) }
while ($queue.Count -gt 0) {
    $id = $queue.Dequeue()
    if ($seen[$id]) { continue }
    $seen[$id] = $true
    foreach ($dependency in $nodes[$id].deps) {
        if ($dependency.dep_kinds | Where-Object { -not $_.kind }) { $queue.Enqueue($dependency.pkg) }
    }
}

$text = New-Object System.Text.StringBuilder
[void]$text.AppendLine('Disk Usage is built with the libraries below. Each is followed by its license.')
# Nhiều thư viện dùng chung một văn bản, chỉ in một lần.
$groups = [ordered]@{}
$used = $seen.Keys | ForEach-Object { $packages[$_] } | Where-Object source | Sort-Object name, version
foreach ($package in $used) {
    $folder = Split-Path $package.manifest_path -Parent
    $files = @(Get-ChildItem -LiteralPath $folder -File |
        Where-Object Name -match '^(LICEN[SC]E|COPYING|NOTICE|UNLICENSE)' | Sort-Object Name)
    $body = ($files | ForEach-Object { [IO.File]::ReadAllText($_.FullName).Trim() }) -join "`r`n`r`n"
    if (-not $body) { $body = "(No license file in the package. Declared license: $($package.license). $($package.repository))" }
    if (-not $groups.Contains($body)) { $groups[$body] = @() }
    $groups[$body] += "$($package.name) $($package.version) ($($package.license))"
}
foreach ($body in $groups.Keys) {
    [void]$text.AppendLine("`r`n" + ('=' * 78))
    foreach ($name in $groups[$body]) { [void]$text.AppendLine($name) }
    [void]$text.AppendLine(('-' * 78))
    [void]$text.AppendLine($body)
}
[IO.File]::WriteAllText($Out, $text.ToString())
Write-Output "$($used.Count) libraries, $($groups.Count) license texts"

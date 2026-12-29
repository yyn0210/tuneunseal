[CmdletBinding()]
param(
    [switch]$Install,
    [switch]$SmokeGui,
    [switch]$RequireSigned
)

$ErrorActionPreference = 'Stop'
$RepoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
. (Join-Path $PSScriptRoot 'pe-subsystem.ps1')

function Fail([string]$Message) {
    Write-Host "错误：$Message" -ForegroundColor Red
    exit 1
}

$checkScript = Join-Path $PSScriptRoot 'check-version.ps1'
$version = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $checkScript -Root $RepoRoot -PrintVersionOnly
if ($LASTEXITCODE -ne 0) {
    Fail "版本一致性校验失败（退出码 $LASTEXITCODE）"
}
$version = ($version | Out-String).Trim()
if ($version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$') {
    Fail "无法读取 workspace 版本号（得到 `"$version`"）"
}
$numericVersion = ($version -split '-', 2)[0]

$distDir = Join-Path $RepoRoot 'dist'
$setupName = "TuneUnseal-$version-Setup.exe"
$setupPath = Join-Path $distDir $setupName
$sumsPath = Join-Path $distDir 'SHA256SUMS-windows.txt'

echo "== 版本：$version =="

# 0a. Required legal/compliance files exist in the repository and are referenced by the installer script.
$legalFiles = @('LICENSE', 'NOTICE', 'THIRD_PARTY_NOTICES.md', 'PRIVACY.md', 'TERMS.md', 'COPYRIGHT.md', 'TAKEDOWN.md', 'SECURITY.md')
foreach ($legal in $legalFiles) {
    $legalPath = Join-Path $RepoRoot $legal
    if (-not (Test-Path -LiteralPath $legalPath -PathType Leaf) -or (Get-Item -LiteralPath $legalPath).Length -le 0) {
        Fail "仓库缺少法务/合规文件：$legalPath"
    }
}
$licenseText = Get-Content -LiteralPath (Join-Path $RepoRoot 'LICENSE') -Raw
if ($licenseText -notmatch 'LicenseRef-NCL-1\.0') {
    Fail "仓库 LICENSE 缺少 LicenseRef-NCL-1.0 标识"
}
$noticeText = Get-Content -LiteralPath (Join-Path $RepoRoot 'NOTICE') -Raw
if ($noticeText -notmatch 'NO CLAUDE License 1\.0 \(NCL-1\.0\)') {
    Fail "仓库 NOTICE 缺少 NCL-1.0 声明"
}
$issText = Get-Content -LiteralPath (Join-Path $RepoRoot 'packaging\windows\tuneunseal.iss') -Raw
foreach ($legal in $legalFiles) {
    if ($issText -notmatch [regex]::Escape("{#ProjectRoot}\$legal")) {
        Fail "packaging\windows\tuneunseal.iss 的 [Files] 未包含 $legal"
    }
}
if ($issText -notmatch [regex]::Escape('{#SbomPath}')) {
    Fail "packaging\windows\tuneunseal.iss 的 [Files] 未包含 SBOM（{#SbomPath}）"
}

# 0. When present, the release binary must be a Windows GUI subsystem executable.
$releaseExe = Join-Path $RepoRoot 'target\release\tuneunseal.exe'
if (Test-Path -LiteralPath $releaseExe -PathType Leaf) {
    try {
        $releaseSubsystem = Read-PeSubsystem -Path $releaseExe
    } catch {
        Fail $_.Exception.Message
    }
    if ($releaseSubsystem -ne 2) {
        Fail "release 二进制不是 Windows GUI 子系统（PE Subsystem=$releaseSubsystem，期望 2）：$releaseExe"
    }
    echo "release PE Subsystem：$releaseSubsystem（Windows GUI）"
} else {
    echo "未找到 release 二进制，跳过 release PE 子系统检查：$releaseExe"
}

# 1. Artifact structure and metadata.
if (-not (Test-Path -LiteralPath $setupPath -PathType Leaf)) {
    Fail "未找到安装包：$setupPath（请先运行 packaging/build-windows.ps1）"
}
$setupInfo = Get-Item -LiteralPath $setupPath
if ($setupInfo.Length -lt 1MB) {
    Fail "安装包体积异常（$($setupInfo.Length) 字节）：$setupPath"
}
echo "== 安装包文件 =="
echo "路径：$setupPath"
echo "大小：$([math]::Round($setupInfo.Length / 1MB, 2)) MiB"

$vi = $setupInfo.VersionInfo
$productVersion = "$($vi.ProductVersion)".Trim()
$productName = "$($vi.ProductName)".Trim()
$fileDescription = "$($vi.FileDescription)".Trim()
$fileVersion = "$($vi.FileVersion)".Trim()
echo "== 版本资源 =="
echo "FileDescription：$fileDescription"
echo "ProductName：$productName"
echo "ProductVersion：$productVersion"
echo "FileVersion：$fileVersion"
$isPrereleaseVersion = $version.Contains('-')
if ($isPrereleaseVersion) {
    # Windows version resources are numeric; the installer records the numeric
    # core version and keeps the full prerelease string in its display name.
    if ($productVersion -ne $numericVersion) {
        Fail "预发布安装包 ProductVersion 应为数值核心版本 `"$numericVersion`"，实际为 `"$productVersion`""
    }
    if ($fileVersion -ne $numericVersion -and $fileVersion -ne "$numericVersion.0") {
        Fail "预发布安装包 FileVersion 应为 `"$numericVersion`" 或 `"$numericVersion.0`"，实际为 `"$fileVersion`""
    }
} else {
    if ($productVersion -ne $version) {
        Fail "安装包 ProductVersion 为 `"$productVersion`"，与 workspace 版本 $version 不一致"
    }
    if ($fileVersion -ne $version) {
        Fail "安装包 FileVersion 为 `"$fileVersion`"，与 workspace 版本 $version 不一致"
    }
}
if ([string]::IsNullOrWhiteSpace($productName) -or $productName -notmatch 'TuneUnseal') {
    Fail "安装包 ProductName 未包含 TuneUnseal：`"$productName`""
}
if ([string]::IsNullOrWhiteSpace($fileDescription) -or $fileDescription -notmatch 'TuneUnseal') {
    Fail "安装包 FileDescription 未包含 TuneUnseal：`"$fileDescription`""
}

try {
    Add-Type -AssemblyName System.Drawing
    $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($setupPath)
    if ($null -eq $icon) { Fail "无法从安装包提取图标资源" }
    echo "安装包图标尺寸：$($icon.Width)x$($icon.Height)"
} catch {
    Fail "提取安装包图标失败：$($_.Exception.Message)"
}

$signature = Get-AuthenticodeSignature -LiteralPath $setupPath
$requireSigned = $RequireSigned.IsPresent -or ($env:TUNEUNSEAL_REQUIRE_SIGNING -eq '1')
if ($signature.Status -eq 'Valid') {
    $signer = if ($null -ne $signature.SignerCertificate) { $signature.SignerCertificate.Subject } else { '' }
    echo "Authenticode 状态：Valid（$signer）"
} elseif ($signature.Status -eq 'NotSigned') {
    if ($requireSigned) {
        Fail "安装包未签名（Authenticode=NotSigned），但已要求必须签名（-RequireSigned / TUNEUNSEAL_REQUIRE_SIGNING=1）"
    }
    echo 'SIGNING_STATUS: blocked（Authenticode=NotSigned；证书未配置，过渡版本关闭自动安装更新）'
} else {
    Fail "安装包 Authenticode 状态异常：$($signature.Status)（$($signature.StatusMessage)）"
}

$sbomPath = Join-Path $distDir "tuneunseal-sbom-$version.cdx.json"
if (-not (Test-Path -LiteralPath $sbomPath -PathType Leaf) -or (Get-Item -LiteralPath $sbomPath).Length -le 0) {
    Fail "缺少 CycloneDX SBOM：$sbomPath（请先运行 packaging/build-windows.ps1 或 tools/generate_sbom.py）"
}
try {
    $sbomJson = Get-Content -LiteralPath $sbomPath -Raw | ConvertFrom-Json
} catch {
    Fail "SBOM 不是有效 JSON：$($_.Exception.Message)"
}
if ($sbomJson.bomFormat -ne 'CycloneDX' -or $sbomJson.metadata.component.version -ne $version) {
    Fail "SBOM 格式或版本不正确：$sbomPath"
}
echo "SBOM：$sbomPath（$($sbomJson.components.Count) 个组件）"

if (-not (Test-Path -LiteralPath $sumsPath -PathType Leaf)) {
    Fail "未找到校验和文件：$sumsPath"
}
$expectedHash = (Get-FileHash -LiteralPath $setupPath -Algorithm SHA256).Hash.ToLowerInvariant()
$sumsContent = [System.IO.File]::ReadAllText($sumsPath, [System.Text.Encoding]::UTF8)
if ($sumsContent -notmatch [regex]::Escape($expectedHash)) {
    Fail "SHA256SUMS-windows.txt 中的摘要与安装包不一致"
}
echo "SHA-256：$expectedHash（与 SHA256SUMS-windows.txt 一致）"

if (-not $Install) {
    echo "Windows 安装包结构与元数据校验通过（未指定 -Install，跳过静默安装/卸载验证）"
    exit 0
}

# 2. Silent install / CLI / shortcuts / registry / uninstall checks.
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\TuneUnseal'
$startMenuDir = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\TuneUnseal'
$startMenuShortcut = Join-Path $startMenuDir 'TuneUnseal.lnk'
$startMenuUninstall = Join-Path $startMenuDir 'Uninstall TuneUnseal.lnk'
$desktopShortcut = Join-Path ([Environment]::GetFolderPath('Desktop')) 'TuneUnseal.lnk'
$registryKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8F5C2D3A-6B7E-4A1D-9C0F-2E4B7A6D1C93}_is1'
$guid = '{8F5C2D3A-6B7E-4A1D-9C0F-2E4B7A6D1C93}'

# A leftover uninstaller would allow an idempotent rerun.
$existingUnins = Join-Path $installDir 'unins000.exe'
if (Test-Path -LiteralPath $existingUnins -PathType Leaf) {
    echo "检测到既有安装，先静默卸载：$existingUnins"
    Start-Process -FilePath $existingUnins -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait | Out-Null
    $deadline = (Get-Date).AddSeconds(60)
    while ((Test-Path -LiteralPath $installDir) -and ((Get-Date) -lt $deadline)) {
        Start-Sleep -Milliseconds 300
    }
}
if (Test-Path -LiteralPath $installDir) {
    Fail "安装目录已存在且无法自动清理：$installDir"
}

# Create user-data sentinels in the real application directories outside the
# install directory to prove uninstall keeps them:
#   %LOCALAPPDATA%\TuneUnseal\TuneUnseal\data  (settings/library)
#   %LOCALAPPDATA%\TuneUnseal\TuneUnseal\cache (covers/updates)
$dataDir = Join-Path $env:LOCALAPPDATA 'TuneUnseal\TuneUnseal\data'
$cacheDir = Join-Path $env:LOCALAPPDATA 'TuneUnseal\TuneUnseal\cache'
$userDataDirs = @($dataDir, $cacheDir)
$markers = @()
$createdDataDirs = New-Object System.Collections.Generic.List[string]
foreach ($dir in $userDataDirs) {
    if (-not (Test-Path -LiteralPath $dir -PathType Container)) {
        $missing = New-Object System.Collections.Generic.List[string]
        $cursor = $dir
        while (-not [string]::IsNullOrEmpty($cursor) -and -not (Test-Path -LiteralPath $cursor)) {
            $missing.Insert(0, $cursor)
            $parent = Split-Path -Parent $cursor
            if ([string]::IsNullOrEmpty($parent) -or $parent -eq $cursor) { break }
            $cursor = $parent
        }
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
        foreach ($created in $missing) {
            if (-not $createdDataDirs.Contains($created)) { $createdDataDirs.Add($created) }
        }
    }
    $marker = Join-Path $dir ('packaging-verify-marker-' + [guid]::NewGuid().ToString('N') + '.txt')
    [System.IO.File]::WriteAllText($marker, "preserve-$version")
    $markers += $marker
}

try {
    echo "== 静默安装 =="
    $setupProc = Start-Process -FilePath $setupPath -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/TASKS=desktopicon' -Wait -PassThru
    if ($setupProc.ExitCode -ne 0) {
        Fail "静默安装失败，退出码 $($setupProc.ExitCode)"
    }
    $installedExe = Join-Path $installDir 'tuneunseal.exe'
    $installedIco = Join-Path $installDir 'tuneunseal.ico'
    $installedReadme = Join-Path $installDir 'docs\README.md'
    $installedLicense = Join-Path $installDir 'docs\LICENSE'
    $installedNotice = Join-Path $installDir 'docs\NOTICE'
    $installedNotices = Join-Path $installDir 'docs\THIRD_PARTY_NOTICES.md'
    $installedSbom = Join-Path $installDir "docs\tuneunseal-sbom-$version.cdx.json"
    $installedUnins = Join-Path $installDir 'unins000.exe'
    $installedDocs = @($installedReadme, $installedLicense, $installedNotice, $installedNotices, $installedSbom)
    foreach ($legal in @('PRIVACY.md', 'TERMS.md', 'COPYRIGHT.md', 'TAKEDOWN.md', 'SECURITY.md')) {
        $installedDocs += (Join-Path $installDir "docs\$legal")
    }
    foreach ($file in (@($installedExe, $installedIco, $installedUnins) + $installedDocs)) {
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
            Fail "安装后缺少文件：$file"
        }
        if ((Get-Item -LiteralPath $file).Length -le 0) {
            Fail "安装后的文件为空：$file"
        }
    }
    if (-not (Select-String -LiteralPath $installedLicense -Pattern 'LicenseRef-NCL-1\.0' -Quiet)) {
        Fail "安装后的 docs\LICENSE 缺少 LicenseRef-NCL-1.0 标识"
    }
    if (-not (Select-String -LiteralPath $installedNotice -Pattern 'NO CLAUDE License 1\.0 \(NCL-1\.0\)' -Quiet)) {
        Fail "安装后的 docs\NOTICE 缺少 NCL-1.0 声明"
    }
    if (-not (Select-String -LiteralPath $installedNotices -Pattern 'MPL-2\.0' -Quiet)) {
        Fail "安装后的 docs\THIRD_PARTY_NOTICES.md 缺少 MPL-2.0 声明"
    }
    foreach ($legal in @('PRIVACY.md', 'TERMS.md', 'COPYRIGHT.md')) {
        if (-not (Select-String -LiteralPath (Join-Path $installDir "docs\$legal") -Pattern '与各音乐平台无任何关联、未获授权或认可' -Quiet)) {
            Fail "安装后的 docs\$legal 缺少平台免责声明"
        }
    }
    if (-not (Select-String -LiteralPath (Join-Path $installDir 'docs\TAKEDOWN.md') -Pattern '投诉' -Quiet)) {
        Fail "安装后的 docs\TAKEDOWN.md 缺少投诉指引内容"
    }
    if (-not (Select-String -LiteralPath (Join-Path $installDir 'docs\SECURITY.md') -Pattern '密钥' -Quiet)) {
        Fail "安装后的 docs\SECURITY.md 缺少密钥管理说明"
    }
    echo "已安装到：$installDir"

    echo "== PE 子系统校验 =="
    try {
        $installedSubsystem = Read-PeSubsystem -Path $installedExe
    } catch {
        Fail $_.Exception.Message
    }
    if ($installedSubsystem -ne 2) {
        Fail "已安装的 tuneunseal.exe 不是 Windows GUI 子系统（PE Subsystem=$installedSubsystem，期望 2）：$installedExe"
    }
    echo "已安装 tuneunseal.exe PE Subsystem=$installedSubsystem（Windows GUI）"

    echo "== CLI 版本校验 =="
    # The installed binary is a GUI-subsystem executable; piping forces Windows PowerShell
    # to wait for it and capture stdout/stderr while still preserving `2>&1`.
    $cliOutput = & $installedExe --version 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { Fail "已安装的 tuneunseal.exe --version 退出码 $LASTEXITCODE" }
    $cliText = (($cliOutput | Out-String).Trim() -replace "`r", "")
    if ($cliText -ne "tuneunseal $version") {
        Fail "已安装的 tuneunseal.exe --version 输出 `"$cliText`"，期望 `"tuneunseal $version`""
    }
    echo "tuneunseal.exe --version -> $cliText"

    echo "== 快捷方式与卸载项 =="
    foreach ($shortcut in @($startMenuShortcut, $startMenuUninstall, $desktopShortcut)) {
        if (-not (Test-Path -LiteralPath $shortcut -PathType Leaf)) {
            Fail "安装后缺少快捷方式：$shortcut"
        }
    }
    echo "开始菜单快捷方式：$startMenuShortcut"
    echo "桌面快捷方式：$desktopShortcut"
    if (-not (Test-Path -LiteralPath $registryKey)) {
        Fail "安装后缺少卸载注册项：$registryKey"
    }
    $uninstallEntry = Get-ItemProperty -LiteralPath $registryKey
    echo "卸载注册项 DisplayName=$($uninstallEntry.DisplayName) DisplayVersion=$($uninstallEntry.DisplayVersion) Publisher=$($uninstallEntry.Publisher)"
    echo "UninstallString=$($uninstallEntry.UninstallString)"
    echo "DisplayIcon=$($uninstallEntry.DisplayIcon)"
    if ($uninstallEntry.DisplayName -ne 'TuneUnseal') {
        Fail "卸载项 DisplayName 错误：$($uninstallEntry.DisplayName)"
    }
    if ($uninstallEntry.DisplayVersion -ne $version) {
        Fail "卸载项 DisplayVersion 错误：$($uninstallEntry.DisplayVersion)（期望 $version）"
    }
    if ($uninstallEntry.UninstallString -notmatch 'unins000\.exe') {
        Fail "卸载项 UninstallString 未指向 unins000.exe：$($uninstallEntry.UninstallString)"
    }

    if ($SmokeGui) {
        echo "== GUI 启动冒烟 =="
        $gui = Start-Process -FilePath $installedExe -PassThru
        $windowReady = $false
        $deadline = (Get-Date).AddSeconds(15)
        while ((Get-Date) -lt $deadline) {
            Start-Sleep -Milliseconds 500
            $gui.Refresh()
            if ($gui.HasExited) { break }
            if ($gui.MainWindowHandle -ne 0) { $windowReady = $true; break }
        }
        if ($gui.HasExited) {
            Fail "GUI 进程在窗口出现前退出，退出码 $($gui.ExitCode)"
        }
        if (-not $windowReady) {
            Stop-Process -Id $gui.Id -Force -ErrorAction SilentlyContinue
            Fail "GUI 进程已运行但未在 15 秒内创建主窗口"
        }
        echo "GUI 主窗口句柄：$($gui.MainWindowHandle)，标题：$($gui.MainWindowTitle)"
        $null = $gui.CloseMainWindow()
        Start-Sleep -Milliseconds 800
        $gui.Refresh()
        if (-not $gui.HasExited) {
            Stop-Process -Id $gui.Id -Force -ErrorAction SilentlyContinue
        }
        echo "GUI 启动冒烟通过"
    }

    echo "== 静默卸载 =="
    $uninsProc = Start-Process -FilePath $installedUnins -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait -PassThru
    if ($uninsProc.ExitCode -ne 0) {
        Fail "静默卸载失败，退出码 $($uninsProc.ExitCode)"
    }
    $deadline = (Get-Date).AddSeconds(60)
    while ((Test-Path -LiteralPath $installDir) -and ((Get-Date) -lt $deadline)) {
        Start-Sleep -Milliseconds 300
    }
    if (Test-Path -LiteralPath $installDir) {
        $leftovers = (Get-ChildItem -LiteralPath $installDir -Recurse -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName }) -join ', '
        Fail "卸载后安装目录仍残留：$installDir（$leftovers）"
    }
    if (Test-Path -LiteralPath $startMenuShortcut) { Fail "卸载后开始菜单快捷方式仍存在：$startMenuShortcut" }
    if (Test-Path -LiteralPath $startMenuUninstall) { Fail "卸载后开始菜单卸载快捷方式仍存在：$startMenuUninstall" }
    if (Test-Path -LiteralPath $desktopShortcut) { Fail "卸载后桌面快捷方式仍存在：$desktopShortcut" }
    if (Test-Path -LiteralPath $registryKey) { Fail "卸载后卸载注册项仍存在：$registryKey" }
    echo "安装目录、快捷方式与卸载注册项已清理"

    echo "== 用户数据保留 =="
    foreach ($dir in $userDataDirs) {
        if (-not (Test-Path -LiteralPath $dir -PathType Container)) {
            Fail "卸载后用户数据目录被删除：$dir"
        }
    }
    foreach ($marker in $markers) {
        if (-not (Test-Path -LiteralPath $marker -PathType Leaf)) {
            Fail "卸载后用户数据标记被删除：$marker"
        }
    }
    echo "用户数据目录与标记保持完好（$($userDataDirs -join '; ')）"
} finally {
    foreach ($marker in $markers) {
        if (Test-Path -LiteralPath $marker) { Remove-Item -LiteralPath $marker -Force -ErrorAction SilentlyContinue }
    }
    for ($i = $createdDataDirs.Count - 1; $i -ge 0; $i--) {
        $dir = $createdDataDirs[$i]
        if (Test-Path -LiteralPath $dir) {
            $remaining = @(Get-ChildItem -LiteralPath $dir -Force -ErrorAction SilentlyContinue)
            if ($remaining.Count -eq 0) { Remove-Item -LiteralPath $dir -Force -ErrorAction SilentlyContinue }
        }
    }
}

echo "Windows 安装包校验通过（$version）"

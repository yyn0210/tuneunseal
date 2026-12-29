[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [string]$BinaryPath = "",
    [string]$IsccPath = ""
)

$ErrorActionPreference = 'Stop'
$RepoRoot = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path

function Fail([string]$Message) {
    Write-Host "错误：$Message" -ForegroundColor Red
    exit 1
}

# 1. Version consistency (Cargo.toml / model.rs / cli.rs / cli_tests.rs).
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
Write-Host "打包版本：$version"

# 1b. Required legal/compliance files must exist before packaging; they are installed into {app}\docs.
$legalFiles = @('LICENSE', 'NOTICE', 'THIRD_PARTY_NOTICES.md', 'PRIVACY.md', 'TERMS.md', 'COPYRIGHT.md', 'TAKEDOWN.md', 'SECURITY.md')
foreach ($legal in $legalFiles) {
    $legalPath = Join-Path $RepoRoot $legal
    if (-not (Test-Path -LiteralPath $legalPath -PathType Leaf) -or (Get-Item -LiteralPath $legalPath).Length -le 0) {
        Fail "缺少法务/合规文件：$legalPath（需先补齐 LICENSE、NOTICE、THIRD_PARTY_NOTICES.md、PRIVACY.md、TERMS.md、COPYRIGHT.md、TAKEDOWN.md、SECURITY.md）"
    }
}

# 2. Locate or build the release binary.
if ([string]::IsNullOrWhiteSpace($BinaryPath)) {
    $BinaryPath = Join-Path $RepoRoot 'target\release\tuneunseal.exe'
} elseif (-not [System.IO.Path]::IsPathRooted($BinaryPath)) {
    $BinaryPath = Join-Path $RepoRoot $BinaryPath
}

if ($SkipBuild) {
    if (-not (Test-Path -LiteralPath $BinaryPath -PathType Leaf)) {
        Fail "已指定 -SkipBuild，但未找到 release 二进制：$BinaryPath（请先执行 cargo build --release -p tuneunseal-app --bin tuneunseal）"
    }
    Write-Host "跳过编译，复用二进制：$BinaryPath"
} else {
    $cargo = Get-Command cargo -ErrorAction SilentlyContinue
    if ($null -eq $cargo) {
        Fail "未找到 cargo，请先安装 Rust stable 工具链并确保 cargo 在 PATH 中"
    }
    Write-Host "执行 release 构建：cargo build --release --locked -p tuneunseal-app --bin tuneunseal"
    Push-Location -LiteralPath $RepoRoot
    try {
        & cargo build --release --locked -p tuneunseal-app --bin tuneunseal
        if ($LASTEXITCODE -ne 0) {
            Fail "cargo release 构建失败（退出码 $LASTEXITCODE）"
        }
    } finally {
        Pop-Location
    }
    if (-not (Test-Path -LiteralPath $BinaryPath -PathType Leaf)) {
        Fail "release 构建结束但未找到二进制：$BinaryPath"
    }
}

# 2b. Release artifact must use the Windows GUI subsystem (no console window on launch).
. (Join-Path $PSScriptRoot 'pe-subsystem.ps1')
try {
    $peSubsystem = Read-PeSubsystem -Path $BinaryPath
} catch {
    Fail $_.Exception.Message
}
if ($peSubsystem -ne 2) {
    Fail "release 二进制不是 Windows GUI 子系统（PE Subsystem=$peSubsystem，期望 2）：$BinaryPath（请检查 crates/tuneunseal-app/src/main.rs 的 windows_subsystem 声明）"
}
Write-Host "PE Subsystem：$peSubsystem（Windows GUI）"

# 3. Re-run version checks including the built binary (`tuneunseal.exe --version`).
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $checkScript -Root $RepoRoot -BinaryPath $BinaryPath
if ($LASTEXITCODE -ne 0) {
    Fail "二进制版本一致性校验失败（退出码 $LASTEXITCODE）：$BinaryPath"
}

# 4. Locate Inno Setup compiler (ISCC). Supports Inno Setup 5 and 6.
$iscc = $null
if (-not [string]::IsNullOrWhiteSpace($IsccPath)) {
    if (-not (Test-Path -LiteralPath $IsccPath -PathType Leaf)) {
        Fail "指定的 ISCC 路径不存在：$IsccPath"
    }
    $iscc = (Resolve-Path -LiteralPath $IsccPath).Path
}
if ($null -eq $iscc) {
    $candidates = New-Object System.Collections.Generic.List[string]
    if (-not [string]::IsNullOrWhiteSpace($env:ISCC)) { $candidates.Add($env:ISCC) }
    $onPath = Get-Command ISCC.exe -ErrorAction SilentlyContinue
    if ($null -ne $onPath) { $candidates.Add($onPath.Source) }
    $programFilesX86 = [Environment]::GetFolderPath('ProgramFilesX86')
    $programFiles = [Environment]::GetFolderPath('ProgramFiles')
    $localAppData = [Environment]::GetFolderPath('LocalApplicationData')
    # Prefer Inno Setup 6 across all standard locations before falling back to
    # Inno Setup 5 (e.g. a machine with Inno 5 in Program Files (x86) and a
    # per-user Inno 6 under %LOCALAPPDATA%\Programs).
    $bases = @($programFilesX86, $programFiles, $localAppData)
    foreach ($ver in @('Inno Setup 6', 'Inno Setup 5')) {
        foreach ($base in $bases) {
            if ([string]::IsNullOrWhiteSpace($base)) { continue }
            $candidate = Join-Path $base (Join-Path $ver 'ISCC.exe')
            if (Test-Path -LiteralPath $candidate -PathType Leaf) { $candidates.Add($candidate) }
            if ($ver -eq 'Inno Setup 6') {
                $candidate = Join-Path $base 'Programs\Inno Setup 6\ISCC.exe'
                if (Test-Path -LiteralPath $candidate -PathType Leaf) { $candidates.Add($candidate) }
            }
        }
    }
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            $iscc = (Resolve-Path -LiteralPath $candidate).Path
            break
        }
    }
}
if ($null -eq $iscc) {
    Fail "未找到 Inno Setup 编译器 ISCC.exe。请安装 Inno Setup 5 或 6，或将 ISCC 环境变量/-IsccPath 指向 ISCC.exe"
}
Write-Host "使用 ISCC：$iscc"

# 5. Prepare dist/ and ensure it is writable.
$distDir = Join-Path $RepoRoot 'dist'
try {
    if (-not (Test-Path -LiteralPath $distDir -PathType Container)) {
        New-Item -ItemType Directory -Path $distDir -Force | Out-Null
    }
    $probe = Join-Path $distDir ('.write-test-' + [guid]::NewGuid().ToString('N'))
    [System.IO.File]::WriteAllText($probe, 'ok')
    Remove-Item -LiteralPath $probe -Force
} catch {
    Fail "输出目录不可写：$distDir（$($_.Exception.Message)）"
}

# 5a. Copy legal/compliance documents into dist/ so release assets and CI artifacts carry them.
foreach ($legal in $legalFiles) {
    Copy-Item -LiteralPath (Join-Path $RepoRoot $legal) -Destination (Join-Path $distDir $legal) -Force
}

$setupName = "TuneUnseal-$version-Setup.exe"
$setupPath = Join-Path $distDir $setupName
if (Test-Path -LiteralPath $setupPath) {
    try {
        Remove-Item -LiteralPath $setupPath -Force
    } catch {
        Fail "无法覆盖已有安装包（可能被占用）：$setupPath（$($_.Exception.Message)）"
    }
}

# 5b. Generate CycloneDX SBOM (shipped inside the installer docs and attached to releases).
$sbomPath = Join-Path $distDir "tuneunseal-sbom-$version.cdx.json"
$python = Get-Command python -ErrorAction SilentlyContinue
if ($null -eq $python) { $python = Get-Command python3 -ErrorAction SilentlyContinue }
if ($null -eq $python) {
    Fail "缺少 Python（生成 CycloneDX SBOM 需要 python tools/generate_sbom.py）"
}
& $python.Source (Join-Path $RepoRoot 'tools\generate_sbom.py') --root $RepoRoot --version $version --output $sbomPath
if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $sbomPath -PathType Leaf)) {
    Fail "生成 SBOM 失败（退出码 $LASTEXITCODE）"
}

# 6. Compile the Inno Setup script.
$issPath = Join-Path $PSScriptRoot 'windows\tuneunseal.iss'
if (-not (Test-Path -LiteralPath $issPath -PathType Leaf)) {
    Fail "缺少 Inno Setup 脚本：$issPath"
}
Write-Host "编译 Inno Setup 脚本：$issPath"
Write-Host "打包二进制：$BinaryPath"
& $iscc "/DAppVersion=$version" "/DNumericVersion=$numericVersion" "/DProjectRoot=$RepoRoot" "/DBinaryPath=$BinaryPath" "/DSbomPath=$sbomPath" $issPath
if ($LASTEXITCODE -ne 0) {
    Fail "Inno Setup 编译失败（退出码 $LASTEXITCODE）"
}
if (-not (Test-Path -LiteralPath $setupPath -PathType Leaf)) {
    Fail "Inno Setup 编译结束但未生成安装包：$setupPath"
}
$setupInfo = Get-Item -LiteralPath $setupPath
if ($setupInfo.Length -le 0) {
    Fail "生成的安装包为空文件：$setupPath"
}

# 6b. Optional Authenticode signing hook. Without certificate secrets, emit an explicit blocker
# and keep the unsigned installer (transitional auto-install policy stays disabled).
$signingStatusPath = Join-Path $distDir 'SIGNING_STATUS-windows.txt'
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$certPfx = $env:TUNEUNSEAL_SIGN_CERT_PFX
$certPass = $env:TUNEUNSEAL_SIGN_CERT_PASSWORD
if (-not [string]::IsNullOrWhiteSpace($certPfx) -and -not [string]::IsNullOrWhiteSpace($certPass)) {
    if (-not (Test-Path -LiteralPath $certPfx -PathType Leaf)) {
        Fail "TUNEUNSEAL_SIGN_CERT_PFX 指向的证书文件不存在：$certPfx"
    }
    $signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($null -eq $signtool) {
        $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
        $candidate = Get-ChildItem -LiteralPath $kits -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName -Descending | Select-Object -First 1
        if ($null -ne $candidate) { $signtool = $candidate }
    }
    if ($null -eq $signtool) {
        Fail '已提供签名证书，但未找到 signtool.exe（请安装 Windows SDK）'
    }
    $timestampUrl = if (-not [string]::IsNullOrWhiteSpace($env:TUNEUNSEAL_SIGN_TIMESTAMP_URL)) { $env:TUNEUNSEAL_SIGN_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }
    $signtoolPath = if ($signtool -is [System.Management.Automation.CommandInfo]) { $signtool.Source } else { $signtool.FullName }
    & $signtoolPath sign /fd sha256 /f $certPfx /p $certPass /tr $timestampUrl /td sha256 $setupPath
    if ($LASTEXITCODE -ne 0) { Fail "signtool 签名失败（退出码 $LASTEXITCODE）" }
    & $signtoolPath verify /pa /v $setupPath
    if ($LASTEXITCODE -ne 0) { Fail "signtool 签名校验失败（退出码 $LASTEXITCODE）" }
    [System.IO.File]::WriteAllText($signingStatusPath, "SIGNING_STATUS: signed (Authenticode)`n", $utf8NoBom)
} else {
    Write-Host 'SIGNING_STATUS: blocked（未配置 TUNEUNSEAL_SIGN_CERT_PFX / TUNEUNSEAL_SIGN_CERT_PASSWORD，安装包未签名；过渡版本自动安装更新已关闭）'
    [System.IO.File]::WriteAllText($signingStatusPath, "SIGNING_STATUS: blocked (Windows Authenticode certificate not configured; unsigned installer; transitional auto-install disabled)`n", $utf8NoBom)
}

# 7. Write per-platform checksum file.
$sha = (Get-FileHash -LiteralPath $setupPath -Algorithm SHA256).Hash.ToLowerInvariant()
$sumsPath = Join-Path $distDir 'SHA256SUMS-windows.txt'
[System.IO.File]::WriteAllText($sumsPath, ($sha + '  ' + $setupName + "`n"), $utf8NoBom)

Write-Host "Windows 安装包已生成：$setupPath（$([math]::Round($setupInfo.Length / 1MB, 2)) MiB）"
Write-Host "SHA-256：$sha"
Write-Host "校验和文件：$sumsPath"
Write-Host '提示：如签名状态为 blocked，安装时可能触发 SmartScreen 提示；可使用 verify-windows.ps1 -RequireSigned 强制要求签名。'

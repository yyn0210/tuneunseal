[CmdletBinding()]
param(
    [string]$Root = "",
    [string]$BinaryPath = "",
    [switch]$PrintVersionOnly
)

$ErrorActionPreference = 'Stop'

function Fail([string]$Message) {
    # Always report errors, including in -PrintVersionOnly mode (which only
    # suppresses success chatter so callers can capture the plain version).
    [Console]::Error.WriteLine("错误：$Message")
    exit 1
}

function Read-Utf8([string]$Path) {
    return [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
}

if ([string]::IsNullOrWhiteSpace($Root)) {
    $Root = Split-Path -Parent $PSScriptRoot
}
if (-not (Test-Path -LiteralPath $Root -PathType Container)) {
    Fail "仓库根目录不存在：$Root"
}
$Root = (Resolve-Path -LiteralPath $Root).Path

$CargoToml = Join-Path $Root 'Cargo.toml'
$CargoLock = Join-Path $Root 'Cargo.lock'
$ModelRs = Join-Path $Root 'crates\tuneunseal-core\src\model.rs'
$CliRs = Join-Path $Root 'crates\tuneunseal-app\src\cli.rs'
$CliTestsRs = Join-Path $Root 'crates\tuneunseal-app\tests\cli_tests.rs'

foreach ($file in @($CargoToml, $CargoLock, $ModelRs, $CliRs, $CliTestsRs)) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
        Fail "缺少版本校验所需文件：$file"
    }
}

$cargoText = Read-Utf8 $CargoToml
$sectionMatch = [regex]::Match($cargoText, '(?ms)^\[workspace\.package\]\s*(.*?)(?=^\[|\z)')
if (-not $sectionMatch.Success) {
    Fail "无法在 $CargoToml 中找到 [workspace.package] 段"
}
$versionMatch = [regex]::Match($sectionMatch.Groups[1].Value, '(?m)^\s*version\s*=\s*"([^"]+)"')
if (-not $versionMatch.Success) {
    Fail "无法从 $CargoToml 的 [workspace.package] 读取 version"
}
$version = $versionMatch.Groups[1].Value
if ($version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$') {
    Fail "workspace 版本号 `"$version`" 不是受支持的 semver 版本格式（x.y.z 或 x.y.z-<prerelease>）"
}

# Packaging builds with --locked, so workspace member versions in Cargo.lock
# must match the manifest version too (sync with `cargo update --workspace --offline`).
$lockText = Read-Utf8 $CargoLock
foreach ($pkg in @('tuneunseal-app', 'tuneunseal-core', 'tuneunseal-player')) {
    $lockMatch = [regex]::Match($lockText, '(?m)^name = "' + [regex]::Escape($pkg) + '"\r?\nversion = "([^"]+)"')
    if (-not $lockMatch.Success) {
        Fail "无法在 Cargo.lock 中找到 workspace 包 $pkg 的版本"
    }
    $lockedVersion = $lockMatch.Groups[1].Value
    if ($lockedVersion -ne $version) {
        Fail "版本不一致：Cargo.toml 为 $version，但 Cargo.lock 中 $pkg 为 $lockedVersion（请运行 cargo update --workspace --offline 同步锁定文件）"
    }
}

$modelText = Read-Utf8 $ModelRs
if (-not $modelText.Contains("pub const APP_VERSION: &str = `"$version`";")) {
    $actual = [regex]::Match($modelText, 'pub const APP_VERSION[^\r\n]*').Value
    if ([string]::IsNullOrEmpty($actual)) { $actual = '（未找到 APP_VERSION）' }
    Fail "版本不一致：Cargo.toml 为 $version，但 crates/tuneunseal-core/src/model.rs 中为 $actual"
}
if (-not $modelText.Contains("pub const APP_USER_AGENT: &str = `"TuneUnseal/$version`";")) {
    $actual = [regex]::Match($modelText, 'pub const APP_USER_AGENT[^\r\n]*').Value
    if ([string]::IsNullOrEmpty($actual)) { $actual = '（未找到 APP_USER_AGENT）' }
    Fail "版本不一致：Cargo.toml 为 $version，但 crates/tuneunseal-core/src/model.rs 中为 $actual"
}

$cliText = Read-Utf8 $CliRs
if (-not $cliText.Contains("TuneUnseal $version ")) {
    Fail "版本不一致：Cargo.toml 为 $version，但 crates/tuneunseal-app/src/cli.rs 的 HELP_TEXT 未包含 `"TuneUnseal $version `""
}

$cliTestsText = Read-Utf8 $CliTestsRs
if (-not $cliTestsText.Contains("`"tuneunseal $version`"")) {
    Fail "版本不一致：Cargo.toml 为 $version，但 crates/tuneunseal-app/tests/cli_tests.rs 未断言 `"tuneunseal $version`""
}

if (-not [string]::IsNullOrWhiteSpace($BinaryPath)) {
    if (-not (Test-Path -LiteralPath $BinaryPath -PathType Leaf)) {
        Fail "二进制不存在：$BinaryPath"
    }
    # Windows PowerShell 5.1 returns immediately for a GUI-subsystem executable unless
    # its output is piped. Piping to Out-String keeps `2>&1` capture and waits for exit.
    $output = & $BinaryPath --version 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) {
        Fail "执行 `"$BinaryPath --version`" 失败（退出码 $LASTEXITCODE）"
    }
    $actualVersion = (($output | Out-String).Trim() -replace "`r", "")
    if ($actualVersion -ne "tuneunseal $version") {
        Fail "二进制版本不一致：期望 `"tuneunseal $version`"，实际 `"$actualVersion`"（$BinaryPath）"
    }
}

if ($PrintVersionOnly) {
    Write-Output $version
} else {
    Write-Host "版本一致性校验通过：$version"
}
exit 0

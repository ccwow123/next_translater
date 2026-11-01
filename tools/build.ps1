<#
.SYNOPSIS
    一键打包 next-translater 便携版。

.DESCRIPTION
    默认执行 release 构建：pnpm tauri build（内部 = tsc --noEmit + vite build +
    cargo build --release），成功后把产物拷贝到 release\next-translater.exe 分发位。

    -Snapshot 走 pnpm tauri build --debug：产物同样内嵌 dist/、可独立运行，编译快得多，
    但不拷贝到 release\，避免 debug 二进制覆盖正式分发位。

    构建前会停掉「二进制在本仓库目录内」的 next-translater 实例
    （target\debug、target\release、release\ 三处）——运行中的 exe 会锁住
    重链目标与拷贝目标，导致 link 失败或下一轮全量重编译。
    从仓库拷出去在别处运行的副本不受影响。

.EXAMPLE
    pwsh -File tools\build.ps1            # release 构建 + 拷贝到 release\

.EXAMPLE
    pwsh -File tools\build.ps1 -Snapshot  # 快速 debug 快照，不拷贝

.NOTES
    bundle.active = false：不产 NSIS/MSI/updater，产物是内嵌前端的单 exe。
    目标机需要 WebView2 Runtime（Win11 自带，Win10 需装 Evergreen）。
    首次 release 编译分钟级到十几分钟（lto + codegen-units=1 + opt-level="s"），之后增量。

    参数不能命名为 -Debug：[CmdletBinding()] 已内置 -Debug 公共参数，同名 param 会绑定冲突。
#>

[CmdletBinding()]
param(
    # 走 debug 档快速出可分发快照；产物不拷贝到 release\
    [switch]$Snapshot
)

$ErrorActionPreference = "Stop"

# 只支持 PowerShell 7；被 powershell.exe（PS5）调用时直接报错退出
if ($PSVersionTable.PSVersion.Major -lt 7) {
    Write-Host "[build] 错误：本脚本需要 PowerShell 7，请用 pwsh 运行：" -ForegroundColor Red
    Write-Host "    pwsh -NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`"" -ForegroundColor Red
    exit 1
}

# 仓库根 = tools/ 的上级
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root

function Exit-WithError([string]$Message) {
    Write-Host "[build] 错误：$Message" -ForegroundColor Red
    Pop-Location
    exit 1
}

Write-Host "[build] 仓库：$root" -ForegroundColor DarkGray

# 1. pnpm 是唯一包管理器（pnpm-lock.yaml 已提交）
if (-not (Get-Command pnpm -ErrorAction SilentlyContinue)) {
    Exit-WithError "PATH 上找不到 pnpm。用 'corepack enable pnpm' 或 'npm i -g pnpm' 启用。"
}

# 2. 依赖缺失先补装（@tauri-apps/cli 在 node_modules 里，缺了 tauri build 直接失败）
if (-not (Test-Path (Join-Path $root "node_modules"))) {
    Write-Host "[build] node_modules 缺失 - 先跑 pnpm install..." -ForegroundColor Yellow
    & pnpm install
    if ($LASTEXITCODE -ne 0) {
        Exit-WithError "pnpm install 失败，退出码 $LASTEXITCODE。"
    }
}

# 3. 停掉本仓库目录下运行中的实例，避免 exe 被锁（见构建坑清单第 0 条）
$repoPrefix = $root.TrimEnd('\') + '\'
$stale = Get-Process -Name "next-translater" -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -and $_.Path.StartsWith($repoPrefix, [System.StringComparison]::OrdinalIgnoreCase) }
foreach ($proc in $stale) {
    Write-Host "[build] 停止运行中的实例 PID $($proc.Id)（$($proc.Path)）- 它锁住了即将重建/覆盖的 exe" -ForegroundColor Yellow
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
}
if ($stale) { Start-Sleep -Milliseconds 800 }

# 4. cargo 不在 PATH 时兜底：rustup 默认装在 %USERPROFILE%\.cargo\bin。
#    双击 .cmd / pwsh -NoProfile 环境下，profile 里追加的 PATH 不生效，
#    tauri 会报 "failed to run 'cargo metadata' ... program not found"
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $cargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path (Join-Path $cargoBin "cargo.exe")) {
        $env:PATH = "$cargoBin;$env:PATH"
        Write-Host "[build] cargo 不在 PATH，已补入：$cargoBin" -ForegroundColor Yellow
    } else {
        Exit-WithError "找不到 cargo。先安装 Rust 工具链（rustup）再打包。"
    }
}

# 5. 构建。beforeBuildCommand 会自己跑 tsc + vite，无需先单独 pnpm build
$profileDir = if ($Snapshot) { "debug" } else { "release" }
$argTip = if ($Snapshot) { " --debug" } else { "" }
Write-Host "[build] pnpm tauri build$argTip（$profileDir 档）..." -ForegroundColor Cyan
$sw = [System.Diagnostics.Stopwatch]::StartNew()
if ($Snapshot) {
    & pnpm tauri build --debug
} else {
    & pnpm tauri build
}
if ($LASTEXITCODE -ne 0) {
    Exit-WithError "pnpm tauri build 失败，退出码 $LASTEXITCODE（完整输出见上方）。"
}
$sw.Stop()

# 6. 校验产物并汇报；release 档拷贝到分发位，debug 档不覆盖 release\
$built = Join-Path $root "src-tauri\target\$profileDir\next-translater.exe"
if (-not (Test-Path $built)) {
    Exit-WithError "构建命令成功但找不到产物：$built"
}
$sizeMb = [Math]::Round((Get-Item $built).Length / 1MB, 1)
$seconds = [int]$sw.Elapsed.TotalSeconds

if ($Snapshot) {
    Write-Host "[build] 完成（${seconds}s）：$built（$sizeMb MB，debug 快照，未拷贝到 release\）" -ForegroundColor Green
} else {
    $dist = Join-Path $root "release\next-translater.exe"
    New-Item -ItemType Directory -Force -Path (Join-Path $root "release") | Out-Null
    Copy-Item -Path $built -Destination $dist -Force
    Write-Host "[build] 完成（${seconds}s）：$dist（$sizeMb MB）" -ForegroundColor Green
    Write-Host "[build] 中间产物：$built"
}

Pop-Location
exit 0

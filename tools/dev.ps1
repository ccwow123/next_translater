<#
.SYNOPSIS
    One-click development launcher for next-translater.

.DESCRIPTION
    Starts the dev environment without producing a packaged build.

    Default mode runs `pnpm tauri dev`: Vite serves the frontend on port 1420
    and cargo produces a debug binary that opens in a real Tauri window.
    No exe is written to release/. Frontend edits hot-reload in place; Rust
    edits trigger an incremental rebuild and a window restart.

    -Web runs `pnpm dev` only, for pure layout work in a browser. That mode
    has no Rust backend, so every ipc call rejects and the config always
    falls back to DEFAULT_CONFIG.

.PARAMETER Web
    Frontend only. Skips cargo entirely.

.EXAMPLE
    pwsh -File tools/dev.ps1

.EXAMPLE
    pwsh -File tools/dev.ps1 -Web

.NOTES
    Port 1420 is hard-pinned in vite.config.ts (strictPort: true), so a stale
    dev server makes both modes fail instead of picking another port. This
    script detects that case and reports the owning PID.

    This launcher takes no pass-through arguments on purpose: arbitrary
    dash-arguments do not survive `pwsh -File` parameter binding. When you need
    extra flags, run the bare command instead:
    `pnpm tauri dev -- <extra-flags>`.

    If PowerShell blocks the script because of the execution policy, invoke it
    through pwsh explicitly (shown above) rather than editing the policy.

    To hand someone a runnable snapshot without paying for a release build,
    use `pnpm tauri build --debug` instead of this script.
#>

[CmdletBinding()]
param(
    [switch]$Web
)

$ErrorActionPreference = "Stop"

# Repository root is the parent of tools/, where this script lives.
$root = Split-Path -Parent $PSScriptRoot
Push-Location $root

function Exit-WithError([string]$Message) {
    Write-Host "[dev] ERROR: $Message" -ForegroundColor Red
    Pop-Location
    exit 1
}

function Get-ListeningPid([int]$Port) {
    # Preferred path: the cmdlet. Falls back to parsing netstat, because the
    # NetTCPIP module is absent on some Windows Server SKUs and in stripped
    # containers.
    try {
        $conn = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction Stop |
            Select-Object -First 1
        if ($conn) { return [int]$conn.OwningProcess }
    } catch { }

    $line = netstat -ano | Select-String -Pattern ":$Port\s+\S+\s+LISTENING" | Select-Object -First 1
    if ($line) { return [int](($line.Line.Trim() -split '\s+')[-1]) }

    return 0
}

Write-Host "[dev] repository: $root" -ForegroundColor DarkGray

# 1. pnpm is the only supported package manager; pnpm-lock.yaml is committed
#    and package.json pins esbuild via pnpm.onlyBuiltDependencies.
if (-not (Get-Command pnpm -ErrorAction SilentlyContinue)) {
    Exit-WithError "pnpm not found on PATH. Enable it with 'corepack enable pnpm' or install it with 'npm i -g pnpm'."
}

# 2. First run (or a cleaned workspace) needs dependencies before anything
#    else can start. @tauri-apps/cli lives here, so tauri dev would fail too.
if (-not (Test-Path (Join-Path $root "node_modules"))) {
    Write-Host "[dev] node_modules missing - running pnpm install..." -ForegroundColor Yellow
    & pnpm install
    if ($LASTEXITCODE -ne 0) {
        Exit-WithError "pnpm install failed with exit code $LASTEXITCODE."
    }
}

# 3. Bail out early if 1420 is taken, otherwise Vite aborts with a strictPort
#    error after cargo has already burned time compiling.
#    Note: $ownerPid, not $pid - $pid is an automatic variable.
$ownerPid = Get-ListeningPid 1420
if ($ownerPid -gt 0) {
    Exit-WithError "port 1420 is already in use by PID $ownerPid. Reuse that instance or stop it: Stop-Process -Id $ownerPid"
}

# 4. A leftover dev instance keeps target\debug\next-translater.exe locked, so
#    cargo cannot replace it: the link step fails with
#    "failed to remove file ...next-translater.exe", the unit never reaches a
#    clean fingerprint, and every later launch pays for a full recompile.
#    `tauri dev` reaps its own child, but an orphan survives a crashed parent,
#    so reap it here. Only the target\debug binary is matched, so a release
#    build run from release\ is left alone.
if (-not $Web) {
    $devExe = Join-Path $root "src-tauri\target\debug\next-translater.exe"
    $stale = Get-Process -Name "next-translater" -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $devExe }

    foreach ($proc in $stale) {
        Write-Host "[dev] stopping stale dev instance PID $($proc.Id) - it locks target\debug\next-translater.exe and forces a full relink every launch" -ForegroundColor Yellow
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    if ($stale) { Start-Sleep -Milliseconds 600 }
}

if ($Web) {
    Write-Host "[dev] Vite only -> http://localhost:1420 (no backend, ipc calls will reject)" -ForegroundColor Cyan
    & pnpm dev
} else {
    Write-Host "[dev] Tauri dev window (debug build, no exe produced)" -ForegroundColor Cyan
    & pnpm tauri dev
}

$exitCode = $LASTEXITCODE
Pop-Location
exit $exitCode

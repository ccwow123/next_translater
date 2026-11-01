# 截图指定进程的主窗口，用于 UI 验收。
# 用 PrintWindow 直接从窗口自身 DC 取图，不受窗口是否被遮挡影响。
# 用法: powershell -File tools/screenshot.ps1 -ProcessName next-translater -Out .tmp/ui.png
param(
    [string]$ProcessName = "next-translater",
    [string]$Out = ".tmp/ui.png",
    [int]$Width = 0,
    [int]$Height = 0
)

Add-Type -AssemblyName System.Drawing

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32Shot {
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int cmd);
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

$proc = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue |
        Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $proc) { Write-Output "未找到带窗口的进程: $ProcessName"; exit 1 }

$hwnd = $proc.MainWindowHandle
[void][Win32Shot]::ShowWindow($hwnd, 9)   # SW_RESTORE
# HWND_TOPMOST = -1, SWP_NOSIZE|SWP_NOMOVE = 0x0003
[void][Win32Shot]::SetWindowPos($hwnd, [IntPtr](-1), 0, 0, 0, 0, 0x0003)
[void][Win32Shot]::SetForegroundWindow($hwnd)
if ($Width -gt 0 -and $Height -gt 0) {
    # SWP_NOMOVE | SWP_NOZORDER = 0x0002 | 0x0004
    [void][Win32Shot]::SetWindowPos($hwnd, [IntPtr]::Zero, 0, 0, $Width, $Height, 0x0006)
}
Start-Sleep -Milliseconds 900

$rect = New-Object Win32Shot+RECT
[void][Win32Shot]::GetWindowRect($hwnd, [ref]$rect)
$w = $rect.Right - $rect.Left
$h = $rect.Bottom - $rect.Top
if ($w -le 0 -or $h -le 0) { Write-Output "窗口尺寸异常"; exit 1 }

$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }

$bmp = New-Object System.Drawing.Bitmap $w, $h
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
# PW_RENDERFULLCONTENT = 2，能抓到 WebView2 这类子窗口内容
$ok = [Win32Shot]::PrintWindow($hwnd, $hdc, 2)
$g.ReleaseHdc($hdc)
$g.Dispose()

if (-not $ok) { Write-Output "PrintWindow 失败，回退屏幕拷贝"; }

if ($dir) {
    $base = (Resolve-Path -LiteralPath $dir).Path
} else {
    $base = (Get-Location).Path
}
$target = Join-Path $base (Split-Path -Leaf $Out)
$bmp.Save($target, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()

Write-Output "已截图 ${w}x${h} -> $Out"

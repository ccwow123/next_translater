# 在目标窗口内相对坐标处点击一次（用于 UI 验收）
# 用法: powershell -File tools/click.ps1 -ProcessName next-translater -X 55 -Y 178
param(
    [string]$ProcessName = "next-translater",
    [int]$X = 0,
    [int]$Y = 0
)

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32Click {
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hWnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }
}
"@

$proc = Get-Process -Name $ProcessName -ErrorAction SilentlyContinue |
        Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $proc) { Write-Output "未找到窗口"; exit 1 }

$hwnd = $proc.MainWindowHandle
[void][Win32Click]::SetWindowPos($hwnd, [IntPtr](-1), 0, 0, 0, 0, 0x0003)
[void][Win32Click]::SetForegroundWindow($hwnd)
Start-Sleep -Milliseconds 300

$rect = New-Object Win32Click+RECT
[void][Win32Click]::GetWindowRect($hwnd, [ref]$rect)

$px = $rect.Left + $X
$py = $rect.Top + $Y
[void][Win32Click]::SetCursorPos($px, $py)
Start-Sleep -Milliseconds 120
[Win32Click]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)  # LEFTDOWN
Start-Sleep -Milliseconds 60
[Win32Click]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)  # LEFTUP
Start-Sleep -Milliseconds 700

Write-Output "已点击窗口内 ($X,$Y) -> 屏幕 ($px,$py)"

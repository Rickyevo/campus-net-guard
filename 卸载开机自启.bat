@echo off
chcp 65001 >nul
setlocal

echo 正在移除开机自启项...
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "CampusReconnect" /f >nul 2>nul
schtasks /Delete /TN "CampusReconnect" /F >nul 2>nul

echo 已清理完毕！如需彻底删除保存的账号记录，请手动删除：
echo %LOCALAPPDATA%\CampusReconnect
pause

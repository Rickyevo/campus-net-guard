@echo off
chcp 65001 >nul
setlocal

set "APP_DIR=%~dp0"
if "%APP_DIR:~-1%"=="\" set "APP_DIR=%APP_DIR:~0,-1%"
set "EXE_PATH=%APP_DIR%\dist\校园网自动重连.exe"

if not exist "%EXE_PATH%" (
    echo [错误] 未找到：%EXE_PATH%
    echo 请先将 Release 下载的程序重命名放到 dist\校园网自动重连.exe，或自行编译。
    pause
    exit /b 1
)

echo [1/2] 检测到独立软件：%EXE_PATH%
echo 正在写入开机自启 (HKCU Run 注册表)...
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "CampusReconnect" /t REG_SZ /d "\"%EXE_PATH%\" --tray" /f >nul
if errorlevel 1 (
    echo [警告] 写入注册表失败，请在软件设置中手动开启开机自启。
) else (
    echo 已开启开机自动启动！
)
echo [2/2] 正在启动「校园网自动重连」...
start "" "%EXE_PATH%" --show
echo.
echo 完成！请在弹出的窗口「账号与设置」中填写认证网址、账号、密码、运营商后缀与 Wi-Fi 名称后点击「保存并立即生效」。
timeout /t 4 >nul

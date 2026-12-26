Set fso = CreateObject("Scripting.FileSystemObject")
Set shell = CreateObject("WScript.Shell")
dir = fso.GetParentFolderName(WScript.ScriptFullName)
exePath = dir & "\dist\校园网自动重连.exe"
If Not fso.FileExists(exePath) Then
    MsgBox "未找到软件文件：" & vbCrLf & exePath, 48, "校园网自动重连"
    WScript.Quit 1
End If
desktop = shell.SpecialFolders("Desktop")
Set sc = shell.CreateShortcut(desktop & "\校园网自动重连.lnk")
sc.TargetPath = exePath
sc.WorkingDirectory = dir & "\dist"
sc.IconLocation = exePath & ",0"
sc.Description = "通用深澜 Srun4k 校园网自动重连守护工具"
sc.Save
MsgBox "已创建桌面快捷方式：校园网自动重连", 64, "校园网自动重连"

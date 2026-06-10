Set objShell = CreateObject("WScript.Shell")

' 清除所有SAFE_RM相关环境变量
objShell.Environment("PROCESS").Item("SAFE_RM_ALLOWED_PATH") = ""
objShell.Environment("PROCESS").Item("SAFE_RM_DENIED_PATH") = ""
objShell.Environment("PROCESS").Item("SAFE_RM_PROTECTION_FLAG") = ""
objShell.Environment("PROCESS").Item("SAFE_RM_AUTO_ADD_TEMP") = ""

' 启动后端服务器
objShell.CurrentDirectory = "f:\20260227\server"
objShell.Run "node server.js", 1, False

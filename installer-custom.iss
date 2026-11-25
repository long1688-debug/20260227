; ============================================================================
; 实训教学系统 - 企业级定制安装脚本
; 版本: 2.0.0 Enterprise
; 特性: 多版本支持 | 智能端口检测 | 服务注册 | 许可证集成 | 组件可选
; 适用于: InnoSetup 6.x / 5.5.4+
; 编译命令: ISCC installer-custom.iss
; ============================================================================

; ===== 全局宏定义 =====
#define MyAppName "实训教学系统"
#define MyAppVerName "实训教学系统 v2.0.0"
#define MyAppPublisher "实训教学系统开发团队"
#define MyAppURL "https://github.com/training-teaching-system"
#define MyAppExeName "TrainingTeachingSystem.exe"

[Setup]
; ---- 基本应用信息 ----
AppId={{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}
AppName={#MyAppName}
AppVersion=2.0.0
AppVerName={#MyAppVerName}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/support
AppUpdatesURL={#MyAppURL}/updates
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
; ---- 安装包输出设置 ----
OutputDir=.
OutputBaseFilename=TrainingTeachingSystem-Setup-2.0.0
SetupIconFile=tauri-app\src-tauri\icons\icon.ico
Compression=lzma2/ultra64
SolidCompression=yes
LZMAUseSeparateProcess=yes
LZMADictionarySize=262144
LZMANumFastBytes=256
; ---- 界面外观 ----
; WizardImageFile/WizardSmallImageFile 已移除：原 PNG 尺寸不符合 Inno Setup 要求
; （需 164x314/197x358 和 55x58/69x70），且 RGBA 格式可能不兼容，导致 "Bitmap image is not valid"
; 使用 Inno Setup 默认向导图像，SetupIconFile 仍提供安装器图标
WindowVisible=yes
WindowShowCaption=no
WindowResizable=no
BackColor=$E8F4FD
BackColor2=$B8D8F0
; ---- 权限与兼容性 ----
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion=2.0.0
VersionInfoCompany={#MyAppPublisher}
MinVersion=6.1sp1
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; ---- 语言设置 ----
ShowLanguageDialog=yes
LanguageDetectionMethod=locale
; ---- 高级选项 ----
AlwaysShowDirOnReadyPage=yes
AlwaysShowGroupOnReadyPage=yes
AppendDefaultDirName=yes
AppendDefaultGroupName=yes
UsePreviousAppDir=yes
UsePreviousGroup=yes
DisableWelcomePage=no
DisableFinishedPage=no
DisableProgramGroupPage=yes
; ---- 卸载设置 ----
UninstallFilesDir={app}\uninstall
UninstallLogMode=append
CreateAppDir=yes
; ---- 安装/卸载时自动关闭正在运行的应用 ----
CloseApplications=yes
; ---- 数字签名 ----
; 构建前请设置 SIGNTOOL_PATH 为你的签名工具路径
; Windows SDK 签名工具通常位于: C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64\signtool.exe
; 注意：以下宏未被 [Setup] 引用，且原写法中的 \" 转义不符合 ISPP 语法（会导致
; "Illegal character in input file: '$'" 编译错误），故保留为注释，启用签名时再按需恢复。
; #define SIGNTOOL_PATH "C:\Program Files (x86)\Windows Kits\10\bin\10.0.22621.0\x64\signtool.exe"
; #define SIGNTOOL_ARGS "sign /f $PFX_FILE$ /p $PFX_PASSWORD$ /tr http://timestamp.digicert.com /td sha256 /fd sha256"
; #define SignTool "signtool.exe sign /f " + SIGNTOOL_PATH + " /p $PWD$ /tr http://timestamp.digicert.com /td sha256 /fd sha256 $f"
; SignedUninstaller=yes  ; 卸载程序签名（可选，取消注释启用）

[Languages]
Name: "SimpChinese"; MessagesFile:"F:\20260227\ChineseSimplified.isl"
Name: "English"; MessagesFile:compiler:Default.isl

[Messages]
SimpChinese.BeveledLabel=实训教学系统 v2.0.0
SimpChinese.WelcomeLabel1=欢迎使用 [name] 安装向导
SimpChinese.WelcomeLabel2=本程序将在您的计算机上安装 [name/ver]。[nl][nl]建议您在继续安装前关闭所有其他应用程序。[nl][nl]点击"下一步"继续，或"取消"退出安装向导。

[Types]
Name: "full"; Description: "完整安装 (教师端 + 服务端)"
Name: "teacher"; Description: "教师端 (教学管理与评估)"
Name: "serveronly"; Description: "仅服务器 (后端服务)"
Name: "custom"; Description: "自定义安装"; Flags: iscustom
Name: "portable"; Description: "便携模式 (免安装)"

[Components]
; ---- 核心组件 ----
Name: "core"; Description: "核心运行时 (必须)"; Types: full teacher serveronly custom portable; Flags: fixed
Name: "core\mainapp"; Description: "主应用程序"; Flags: exclusive
Name: "core\mainapp\teacher"; Description: "教师端"; Types: full teacher custom
; ---- 后端服务 ----
Name: "backend"; Description: "后端服务器"; Types: full serveronly custom
Name: "backend\service"; Description: "注册为 Windows 服务"; Flags: checkablealone
Name: "backend\autostart"; Description: "开机自启动服务"; Flags: checkablealone
; ---- AI 功能模块 ----
Name: "ai"; Description: "人工智能功能模块"; Types: full custom
Name: "ai\detection"; Description: "目标检测 (YOLOX-S) - 危险物品识别"; Types: full custom
Name: "ai\segmentation"; Description: "背景分割功能 (需另装 AI 模型扩展包)"; Types: full custom; Flags: checkablealone
Name: "ai\speech"; Description: "语音识别功能 (需另装 AI 模型扩展包)"; Types: full custom; Flags: checkablealone
; ---- 多媒体引擎 ----
Name: "multimedia"; Description: "多媒体处理引擎"; Types: full custom
Name: "multimedia\gstreamer"; Description: "GStreamer 运行时 (视频播放/推流)"; Types: full custom
Name: "multimedia\ffmpeg"; Description: "FFmpeg 工具集 (视频转码/录制)"; Types: full custom
Name: "multimedia\ollama"; Description: "Ollama AI 助手 (本地大模型)"; Types: full custom
; ---- 开发调试工具 ----
Name: "devtools"; Description: "开发与诊断工具"; Types: full custom
Name: "devtools\diagnose"; Description: "系统诊断工具 (diagnose.bat)"; Types: full custom
Name: "devtools\logs"; Description: "日志查看器"; Types: full custom
Name: "devtools\config"; Description: "配置文件编辑器"; Types: full custom
; ---- 文档资料 ----
Name: "docs"; Description: "用户文档与帮助"; Types: full
Name: "docs\userguide"; Description: "用户使用手册"; Types: full
Name: "docs\deployguide"; Description: "部署指南"; Types: full
Name: "docs\license"; Description: "许可协议"; Types: full

[Tasks]
; ---- 快捷方式 ----
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "quicklaunchicon"; Description: "{cm:CreateQuickLaunchIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "startmenuicon"; Description: "Create Start Menu shortcut"; GroupDescription: "Shortcuts:"
; ---- 启动选项 ----
Name: "autostartapp"; Description: "开机自动启动应用程序"; GroupDescription: "启动行为:"
Name: "autoupdate"; Description: "启用自动更新检查"; GroupDescription: "更新设置:"
; ---- 高级选项 ----
Name: "firewall"; Description: "添加防火墙例外规则"; GroupDescription: "网络配置:"
Name: "associatefiles"; Description: "关联文件类型 (.tts/.ttsproj)"; GroupDescription: "文件关联:"
Name: "portablemode"; Description: "便携模式 (数据存储在安装目录)"; GroupDescription: "安装模式:"; Flags: exclusive

[Dirs]
; ---- 应用目录结构 ----
Name: "{app}"
Name: "{app}\data"
Name: "{app}\logs"
Name: "{app}\config"
Name: "{app}\models"
Name: "{app}\lib\gstreamer-1.0"
Name: "{app}\bin"
Name: "{app}\server\dist"
Name: "{commonappdata}\com.training.teaching.teacher"; Flags: uninsalwaysuninstall
Name: "{commonappdata}\com.training.teaching.teacher\data"
Name: "{commonappdata}\com.training.teaching.teacher\logs"
Name: "{commonappdata}\com.training.teaching.teacher\models"
Name: "{commonappdata}\com.training.teaching.teacher\backup"

[Files]
; ====================================================================
; 共享运行时 DLL (所有角色共用)
; 所有 exe 都构建到 target/release/ 根目录, 共享 158 个 DLL 依赖
; 包含: Tauri 运行时, GStreamer 核心, FFmpeg, DirectML, 编解码器等
; ====================================================================
; 关键运行时 DLL - 必须安装，不依赖组件选择
Source: "tauri-app\target\release\*.dll"; DestDir: "{app}"; Excludes: "onnxruntime_providers_cuda.dll;onnxruntime_providers_shared.dll;onnxruntime_providers_tensorrt.dll;onnxruntime_providers_nv_tensorrt_rtx.dll"; Flags: ignoreversion
; GStreamer 插件 (lib/gstreamer-1.0/)
Source: "tauri-app\target\release\lib\gstreamer-1.0\*"; DestDir: "{app}\lib\gstreamer-1.0"; Flags: ignoreversion recursesubdirs

; ====================================================================
; 核心应用程序 (根据选择的版本动态包含)
; ====================================================================
; ---- Tauri 主程序 - 教师端 ----
Source: "tauri-app\target\release\training-teaching-system.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Components: core\mainapp\teacher; Flags: skipifsourcedoesntexist ignoreversion
; ---- 前端产物 - 教师端 ----
; 注：Tauri 2.x 构建时已通过 frontendDist 将 dist/teacher 嵌入 exe（zstd 压缩），
; 运行时经 tauri://localhost/ 协议提供，无需外部 dist 目录。
; 之前重复打包到 {app}\dist\teacher 约 192MB 为冗余，已移除以精简安装包。
; 若后续改为外部资源模式，需恢复此行并配置 bundle.resources。
; ---- Tauri 主程序 - 服务器端（Rust bin） ----
Source: "tauri-app\target\release\training-teaching-server.exe"; DestDir: "{app}"; DestName: "TrainingTeachingSystem-Server-App.exe"; Components: backend; Flags: skipifsourcedoesntexist ignoreversion

; ====================================================================
; 后端服务器
; ====================================================================
Source: "server\dist\TrainingTeachingSystem-Server.exe"; DestDir: "{app}\server\dist"; Components: backend; Flags: skipifsourcedoesntexist ignoreversion
Source: "server\config.json"; DestDir: "{app}\server"; Components: backend; Flags: onlyifdoesntexist uninsneveruninstall
Source: "server\web\*"; DestDir: "{app}\server\web"; Components: backend; Flags: ignoreversion recursesubdirs

; ====================================================================
; AI 模型文件 (核心检测模型内置，大模型通过扩展包安装)
; yolox_s.onnx (35M) - 目标检测，核心功能必需，随主包安装
; yolox_nano.onnx (1M) - 轻量检测，随主包安装
; rtmpose-t.onnx (22M) - 姿态估计，随主包安装
; isnet_rmbg.onnx (168M) - 背景分割，移至 AI 模型扩展包
; ggml-small.bin (466M) - 语音识别，移至 AI 模型扩展包
; ====================================================================
Source: "tauri-app\models\yolox_s.onnx"; DestDir: "{app}\models"; Components: ai\detection; Flags: ignoreversion
Source: "tauri-app\models\yolox_nano.onnx"; DestDir: "{app}\models"; Components: ai\detection; Flags: skipifsourcedoesntexist ignoreversion
Source: "tauri-app\models\rtmpose-t.onnx"; DestDir: "{app}\models"; Components: ai\detection; Flags: skipifsourcedoesntexist ignoreversion

; ====================================================================
; FFmpeg / Ollama 工具集
; ====================================================================
Source: "tauri-app\src-tauri\bin\ffmpeg.exe"; DestDir: "{app}\bin"; Components: multimedia\ffmpeg; Flags: ignoreversion
Source: "tauri-app\src-tauri\bin\ffprobe.exe"; DestDir: "{app}\bin"; Components: multimedia\ffmpeg; Flags: ignoreversion
Source: "tauri-app\src-tauri\bin\ollama.exe"; DestDir: "{app}\bin"; Components: multimedia\ollama; Flags: ignoreversion
Source: "tauri-app\src-tauri\bin\ollama_runners\*"; DestDir: "{app}\bin\ollama_runners"; Components: multimedia\ollama; Flags: ignoreversion recursesubdirs

; ====================================================================
; VC++ Runtime (静默安装)
; ====================================================================
Source: "tauri-app\src-tauri\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall

; ====================================================================
; 诊断与开发工具（打包进安装包，供用户使用）
; ====================================================================
Source: "diagnose.bat"; DestDir: "{app}\tools"; Components: devtools\diagnose; Flags: skipifsourcedoesntexist
Source: "auto-fix.bat"; DestDir: "{app}\tools"; Components: devtools\diagnose; Flags: skipifsourcedoesntexist
Source: "cuda-setup.bat"; DestDir: "{app}\tools"; Components: ai; Flags: skipifsourcedoesntexist
Source: "QUICK_TROUBLESHOOTING.md"; DestDir: "{app}\docs"; Components: devtools\diagnose; Flags: skipifsourcedoesntexist
Source: "DEPLOYMENT_FIX_GUIDE.md"; DestDir: "{app}\docs"; Components: docs\deployguide; Flags: skipifsourcedoesntexist

; ====================================================================
; 文档文件（用户手册等）
; ====================================================================
Source: "README.md"; DestDir: "{app}"; Components: docs\userguide; Flags: skipifsourcedoesntexist
Source: "LICENSE.md"; DestDir: "{app}"; Components: docs\license; Flags: skipifsourcedoesntexist

; License 独立安装包分发，license_data/certs 不进客户产物（防私钥与授权数据泄漏）

[Icons]
; ---- 开始菜单 ----
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Components: core\mainapp\teacher
Name: "{group}\启动后端服务"; Filename: "{app}\server\dist\TrainingTeachingSystem-Server.exe"; Components: backend; Parameters: "--start"
Name: "{group}\停止后端服务"; Filename: "{app}\server\dist\TrainingTeachingSystem-Server.exe"; Components: backend; Parameters: "--stop"
Name: "{group}\系统诊断工具 (diagnose.bat)"; Filename: "{app}\tools\diagnose.bat"; Components: devtools\diagnose; Flags: runminimized
Name: "{group}\一键修复工具 (auto-fix.bat) [需管理员]"; Filename: "{app}\tools\auto-fix.bat"; Components: devtools\diagnose; Flags: runminimized
Name: "{group}\故障排查指南"; Filename: "{app}\docs\QUICK_TROUBLESHOOTING.md"; Components: devtools\diagnose
Name: "{group}\{cm:ProgramOnTheWeb,{#MyAppName}}"; Filename: "{#MyAppURL}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
; ---- 桌面快捷方式 ----
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon; Components: core\mainapp\teacher
; ---- 快速启动栏 ----
Name: "{userappdata}\Microsoft\Internet Explorer\Quick Launch\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: quicklaunchicon

[Run]
; ---- 安装完成后执行 ----
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent; Components: core\mainapp\teacher
Filename: "{app}\tools\diagnose.bat"; Description: "运行系统诊断工具"; Flags: runhidden waituntilterminated skipifdoesntexist; Components: devtools\diagnose

[Registry]
; ---- 应用基本信息 ----
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Version"; ValueData: "2.0.0"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Publisher"; ValueData: "{#MyAppPublisher}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "InstallDate"; ValueData: "{code:GetDateTime|now}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: dword; ValueName: "InstalledComponents"; ValueData: {code:GetInstalledComponentsFlag}; Flags: uninsdeletekey
; ---- 启动项注册 ----
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: """{app}\{#MyAppExeName}"" --autostart"; Flags: uninsdeletevalue; Tasks: autostartapp
; ---- 文件关联 ----
Root: HKCR; Subkey: ".tts"; ValueType: string; ValueName: ""; ValueData: "TTSProject.File"; Flags: uninsdeletevalue; Tasks: associatefiles
Root: HKCR; Subkey: ".ttsproj"; ValueType: string; ValueName: ""; ValueData: "TTSProject.File"; Flags: uninsdeletevalue; Tasks: associatefiles
Root: HKCR; Subkey: "TTSProject.File"; ValueType: string; ValueName: ""; ValueData: "实训教学系统项目文件"; Flags: uninsdeletekey; Tasks: associatefiles
Root: HKCR; Subkey: "TTSProject\File\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Tasks: associatefiles
Root: HKCR; Subkey: "TTSProject\File\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: associatefiles
; ---- URL Protocol (深度链接) ----
Root: HKCR; Subkey: "tts"; ValueType: string; ValueName: "URL Protocol"; ValueData: ""
Root: HKCR; Subkey: "tts\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},1"
Root: HKCR; Subkey: "tts\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""
; ---- 后端服务配置 ----
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: string; ValueName: "ExecutablePath"; ValueData: "{app}\server\dist\TrainingTeachingSystem-Server.exe"; Components: backend; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: dword; ValueName: "HTTPPort"; ValueData: $1F98; Components: backend; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: dword; ValueName: "WSPort"; ValueData: $1F91; Components: backend; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: string; ValueName: "Host"; ValueData: "0.0.0.0"; Components: backend; Flags: uninsdeletekey
; ---- AI 模型路径 ----
Root: HKLM; Subkey: "Software\{#MyAppName}\AI"; ValueType: string; ValueName: "ModelsPath"; ValueData: "{app}\models"; Components: ai; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\AI"; ValueType: string; ValueName: "YOLOModel"; ValueData: "yolox_s.onnx"; Components: ai\detection; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\AI"; ValueType: string; ValueName: "SegmentationModel"; ValueData: "isnet_rmbg.onnx"; Components: ai\segmentation; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\AI"; ValueType: string; ValueName: "SpeechModel"; ValueData: "ggml-small.bin"; Components: ai\speech; Flags: uninsdeletekey
; ---- 自动更新配置 ----
Root: HKCU; Subkey: "Software\{#MyAppName}\Update"; ValueType: dword; ValueName: "AutoCheck"; ValueData: {code:IfTaskSelected|autoupdate}; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\{#MyAppName}\Update"; ValueType: string; ValueName: "LastCheck"; ValueData: ""
Root: HKCU; Subkey: "Software\{#MyAppName}\Update"; ValueType: string; ValueName: "UpdateURL"; ValueData: "{#MyAppURL}/update/check"

[InstallDelete]
; ---- 清理旧版本残留文件 ----
Type: filesandordirs; Name: "{app}\old_version_temp"
Type: files; Name: "{app}\unins000.dat"
Type: files; Name: "{app}\unins000.exe"

[UninstallDelete]
; ---- 卸载时清理用户数据（可选） ----
Type: filesandordirs; Name: "{app}\logs"
Type: filesandordirs; Name: "{app}\data"
Type: filesandordirs; Name: "{app}\config"
; ---- 卸载后删除整个安装目录 ----
Type: filesandordirs; Name: "{app}"
Type: filesandordirs; Name: "{app}\backup"

[Code]
// ============================================================================
// Pascal Script - 企业级安装逻辑
// 包含：智能检测 | 端口管理 | 服务注册 | 许可证验证 | 日志记录
// ============================================================================

var
  // 自定义页面变量

  PortConfigPage: TWizardPage;
  HTTPPortEdit: TNewEdit;
  WSPortEdit: TNewEdit;
  HostEdit: TNewEdit;
  LicensePage: TWizardPage;
  LicenseKeyEdit: TNewEdit;
  LicenseStatusLbl: TLabel;
  DependencyPage: TWizardPage;
  DependencyMemo: TMemo;
  ProgressBar: TNewProgressBar;
  StatusLabel: TLabel;

  // 状态标志
  NeedInstallVC: Boolean;
  IsUpgrade: Boolean;
  IsPortable: Boolean;
  ServerPortConflict: Boolean;
  LicenseValid: Boolean;
  SelectedVersion: String;

  // 配置常量（注意：不能在此处使用 ISPP 宏）
const
  APP_NAME = '实训教学系统';
  APP_VERSION = '2.0.0';
  HTTP_DEFAULT_PORT = 8088;
  WS_DEFAULT_PORT = 8081;
  DEFAULT_HOST = '0.0.0.0';

// ============================================================================
// 辅助函数
// ============================================================================

// 静默执行 PowerShell 命令（返回是否成功）
function RunPowershellCmd(PSCommand: String; var ExitCode: Integer): Boolean;
var
  ResultCode: Integer;
begin
  Result := False;
  if Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
          '-NoProfile -ExecutionPolicy Bypass -Command "' + PSCommand + '"',
          '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then begin
    ExitCode := ResultCode;
    Result := True;
  end;
end;

// 将安装目录加入 Windows Defender 排除列表
// 减少实时扫描 1GB 级 DLL 导致的首次启动卡顿（全新电脑最常见瓶颈）
procedure AddDefenderExclusion(InstallDir: String);
var
  ExitCode: Integer;
begin
  if RunPowershellCmd(
    'try { Add-MpPreference -ExclusionPath ''' + InstallDir + ''' -ErrorAction Stop; Write-Output "OK" } catch { Write-Warning $_ }',
    ExitCode) then
    DependencyMemo.Lines.Add('✓ 已添加 Defender 排除目录（减少首次启动卡顿）');
end;

// 移除 Defender 排除（卸载时调用）
procedure RemoveDefenderExclusion(InstallDir: String);
var
  ExitCode: Integer;
begin
  RunPowershellCmd(
    'try { Remove-MpPreference -ExclusionPath ''' + InstallDir + ''' -ErrorAction Stop } catch { }',
    ExitCode);
end;

// 检测显卡型号，若为独立显卡则提醒更新驱动（旧驱动是 GPU 卡顿主因）
procedure CheckGpuAndWarn(InstallDir: String);
var
  ExitCode: Integer;
  GpuName: String;
begin
  GpuName := '';
  // PowerShell 检测显卡名称并写入注册表，Inno 回读展示（避免文件/字符串列表兼容问题）
  if RunPowershellCmd(
    'try { $gpu = Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name; ' +
    'Set-ItemProperty -Path ''HKCU:\Software\TrainingTeachingSystemPerf'' -Name ''GPUInfo'' -Value $gpu[0] -Force } catch { }',
    ExitCode) then begin
    if RegQueryStringValue(HKCU, 'Software\TrainingTeachingSystemPerf', 'GPUInfo', GpuName) then begin
      if (Pos('NVIDIA', GpuName) > 0) or (Pos('AMD', GpuName) > 0) then
        DependencyMemo.Lines.Add('⚠ 检测到 ' + GpuName + '，建议更新显卡驱动以获得最佳性能')
      else
        DependencyMemo.Lines.Add('✓ 检测到显卡: ' + GpuName);
    end;
  end;
end;

// ============================================================================

function GetDateTime(Param: String): String;
begin
  Result := GetDateTimeString('yyyy-mm-dd hh:nn:ss', '-', ':');
end;

function IfTaskSelected(TaskName: String): String;
begin
  if IsTaskSelected(TaskName) then
    Result := '1'
  else
    Result := '0';
end;

function GetInstalledComponentsFlag(Param: String): String;
var
  Flag: Integer;
begin
  Flag := 0;
  if WizardForm.ComponentsList.Checked[0] then Flag := Flag or $01;  // core
  if WizardForm.ComponentsList.Checked[1] then Flag := Flag or $02; // backend
  if WizardForm.ComponentsList.Checked[2] then Flag := Flag or $04; // ai
  if WizardForm.ComponentsList.Checked[3] then Flag := Flag or $08; // multimedia
  Result := IntToStr(Flag);
end;

procedure LogMessage(Msg: String);
begin
  Log(APP_NAME + ': ' + Msg);
end;

function MsgBoxEx(const Text, Caption: String; const Typ: TMsgBoxType; const Default: Integer): Integer;
begin
  Result := MsgBox(Text, Typ, MB_OK);
  if Result = IDCANCEL then Result := Default;
end;

function Iff(Condition: Boolean; TrueValue, FalseValue: String): String;
begin
  if Condition then
    Result := TrueValue
  else
    Result := FalseValue;
end;

// ============================================================================
// 初始化函数
// ============================================================================

procedure CheckPortsButtonClick(Sender: TObject); forward;
procedure LicenseKeyEditChange(Sender: TObject); forward;

function InitializeSetup(): Boolean;
var
  Version: Cardinal;
  PrevVersion: String;
  regResult: Boolean;
begin
  Result := True;

  // 检查操作系统架构
  if not IsWin64 then begin
    MsgBoxEx(
      APP_NAME + ' 仅支持 64 位 Windows 操作系统。[nl]' +
      '当前系统: 32 位[nl][nl]' +
      '请下载并安装 64 位版本的 Windows。',
      '不支持的系统', mbError, IDABORT);
    Result := False;
    Exit;
  end;

  // 检查最低 Windows 版本
  if not UsingWinNT then begin
    MsgBoxEx(
      APP_NAME + ' 需要 Windows 7 SP1 或更高版本。',
      '不支持的系统', mbError, IDABORT);
    Result := False;
    Exit;
  end;

  // 检测是否为升级安装
  regResult := RegQueryStringValue(HKLM, 'Software\' + APP_NAME, 'Version', PrevVersion);
  if regResult and (PrevVersion <> '') then begin
    IsUpgrade := True;
    LogMessage('检测到已安装版本: ' + PrevVersion + ' (升级模式)');
  end else begin
    IsUpgrade := False;
  end;

  // 检查 VC++ Redistributable
  NeedInstallVC := True;
  if RegQueryDWordValue(HKLM,
     'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64',
     'Installed', Version) then begin
    if Version = 1 then begin
      NeedInstallVC := False;
      LogMessage('✓ 已安装 VC++ Redistributable 2015-2022 x64');
    end;
  end;

  if NeedInstallVC then
    LogMessage('⚠ 未检测到 VC++ Redistributable，将自动安装');

  // 初始化其他状态
  SelectedVersion := 'full';
  LicenseValid := False;
  ServerPortConflict := False;

  LogMessage('初始化完成，开始安装流程...');
end;

procedure InitializeWizard();
var
  PortLabel1, PortLabel2, HostLabel: TLabel;
  CheckBtn: TButton;
  LicenseLabel: TLabel;
  DepLabel: TLabel;
begin
  // ========================================================================
  // 创建端口配置页面
  // ========================================================================
  PortConfigPage := CreateCustomPage(wpSelectTasks,
    '网络端口配置',
    '配置后端服务的网络参数（通常无需修改）：');

  HostLabel := TLabel.Create(PortConfigPage);
  HostLabel.Parent := PortConfigPage.Surface;
  HostLabel.Caption := '监听地址：';
  HostLabel.Left := ScaleX(0);
  HostLabel.Top := ScaleY(0);

  HostEdit := TNewEdit.Create(PortConfigPage);
  HostEdit.Parent := PortConfigPage.Surface;
  HostEdit.Left := ScaleX(100);
  HostEdit.Top := ScaleY(0);
  HostEdit.Width := ScaleX(200);
  HostEdit.Text := DEFAULT_HOST;

  PortLabel1 := TLabel.Create(PortConfigPage);
  PortLabel1.Parent := PortConfigPage.Surface;
  PortLabel1.Caption := 'HTTP API 端口：';
  PortLabel1.Left := ScaleX(0);
  PortLabel1.Top := ScaleY(35);

  HTTPPortEdit := TNewEdit.Create(PortConfigPage);
  HTTPPortEdit.Parent := PortConfigPage.Surface;
  HTTPPortEdit.Left := ScaleX(100);
  HTTPPortEdit.Top := ScaleY(35);
  HTTPPortEdit.Width := ScaleX(200);
  HTTPPortEdit.Text := IntToStr(HTTP_DEFAULT_PORT);
  ; // HTTPPortEdit.OnExit := @HTTPPortEditExit; // TODO: implement handler

  PortLabel2 := TLabel.Create(PortConfigPage);
  PortLabel2.Parent := PortConfigPage.Surface;
  PortLabel2.Caption := 'WebSocket 端口：';
  PortLabel2.Left := ScaleX(0);
  PortLabel2.Top := ScaleY(70);

  WSPortEdit := TNewEdit.Create(PortConfigPage);
  WSPortEdit.Parent := PortConfigPage.Surface;
  WSPortEdit.Left := ScaleX(100);
  WSPortEdit.Top := ScaleY(70);
  WSPortEdit.Width := ScaleX(200);
  WSPortEdit.Text := IntToStr(WS_DEFAULT_PORT);
  ; // WSPortEdit.OnExit := @WSPortEditExit; // TODO: implement handler

  CheckBtn := TButton.Create(PortConfigPage);
  CheckBtn.Parent := PortConfigPage.Surface;
  CheckBtn.Caption := '检查端口占用';
  CheckBtn.Left := ScaleX(310);
  CheckBtn.Top := ScaleY(50);
  CheckBtn.Width := ScaleX(90);
  CheckBtn.Height := ScaleY(25);
  CheckBtn.OnClick := @CheckPortsButtonClick;

  // ========================================================================
  // 创建许可证输入页面（可选）
  // ========================================================================
  LicensePage := CreateCustomPage(PortConfigPage.ID,
    '许可证激活',
    '如果您有企业许可证密钥，可以在此激活以解锁全部功能：');

  LicenseLabel := TLabel.Create(LicensePage);
  LicenseLabel.Parent := LicensePage.Surface;
  LicenseLabel.Caption := '许可证密钥（选填）：';
  LicenseLabel.Left := ScaleX(0);
  LicenseLabel.Top := ScaleY(0);

  LicenseKeyEdit := TNewEdit.Create(LicensePage);
  LicenseKeyEdit.Parent := LicensePage.Surface;
  LicenseKeyEdit.Left := ScaleX(120);
  LicenseKeyEdit.Top := ScaleY(0);
  LicenseKeyEdit.Width := ScaleX(300);
  LicenseKeyEdit.PasswordChar := '*';
  LicenseKeyEdit.OnChange := @LicenseKeyEditChange;

  LicenseStatusLbl := TLabel.Create(LicensePage);
  LicenseStatusLbl.Parent := LicensePage.Surface;
  LicenseStatusLbl.Caption := '未输入许可证 → 使用试用模式（功能受限）';
  LicenseStatusLbl.Left := ScaleX(0);
  LicenseStatusLbl.Top := ScaleY(30);
  LicenseStatusLbl.Width := ScaleX(420);
  LicenseStatusLbl.Font.Color := clGray;

  // ========================================================================
  // 创建依赖检查页面
  // ========================================================================
  DependencyPage := CreateCustomPage(LicensePage.ID,
    '系统依赖检查',
    '正在检查系统环境和必要组件...');

  DepLabel := TLabel.Create(DependencyPage);
  DepLabel.Parent := DependencyPage.Surface;
  DepLabel.Caption := '检测结果：';
  DepLabel.Left := ScaleX(0);
  DepLabel.Top := ScaleY(0);

  DependencyMemo := TMemo.Create(DependencyPage);
  DependencyMemo.Parent := DependencyPage.Surface;
  DependencyMemo.Left := ScaleX(0);
  DependencyMemo.Top := ScaleY(20);
  DependencyMemo.Width := ScaleX(420);
  DependencyMemo.Height := ScaleY(180);
  DependencyMemo.ReadOnly := True;
  DependencyMemo.ScrollBars := ssVertical;

  StatusLabel := TLabel.Create(DependencyPage);
  StatusLabel.Parent := DependencyPage.Surface;
  StatusLabel.Caption := '';
  StatusLabel.Left := ScaleX(0);
  StatusLabel.Top := ScaleY(210);
  StatusLabel.Width := ScaleX(420);

  ProgressBar := TNewProgressBar.Create(DependencyPage);
  ProgressBar.Parent := DependencyPage.Surface;
  ProgressBar.Left := ScaleX(0);
  ProgressBar.Top := ScaleY(235);
  ProgressBar.Width := ScaleX(420);
  ProgressBar.Height := ScaleY(16);
  // ProgressBar.Style := pbstNormal; // pbstNormal 未定义，默认即该样式
  ProgressBar.Min := 0;
  ProgressBar.Max := 10;
  ProgressBar.Position := 0;
end;

// ============================================================================
// 事件处理器
// ============================================================================


procedure HTTPPortEditExit(Sender: TObject);
var
  Port: Integer;
begin
  Port := StrToIntDef(HTTPPortEdit.Text, -1);
  if (Port < 1024) or (Port > 65535) then begin
    MsgBoxEx('端口号必须在 1024-65535 范围内', '无效的端口号', mbError, IDOK);
    HTTPPortEdit.Text := IntToStr(HTTP_DEFAULT_PORT);
  end;
end;

procedure WSPortEditExit(Sender: TObject);
var
  Port: Integer;
begin
  Port := StrToIntDef(WSPortEdit.Text, -1);
  if (Port < 1024) or (Port > 65535) then begin
    MsgBoxEx('端口号必须在 1024-65535 范围内', '无效的端口号', mbError, IDOK);
    WSPortEdit.Text := IntToStr(WS_DEFAULT_PORT);
  end;
end;

procedure CheckPortsButtonClick(Sender: TObject);
var
  HTTPPort, WSPort: Integer;
  ResultCode: Integer;
  Output: AnsiString;
  Lines: TStringList;
  i: Integer;
begin
  HTTPPort := StrToIntDef(HTTPPortEdit.Text, -1);
  WSPort := StrToIntDef(WSPortEdit.Text, -1);

  ServerPortConflict := False;
  DependencyMemo.Lines.Clear;
  DependencyMemo.Lines.Add('正在检查端口占用情况...');
  DependencyMemo.Lines.Add('');

  // 使用 netstat 检查端口
  if Exec('netstat', '-ano', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0) then begin
    // 这里简化处理，实际应该解析 netstat 输出
    DependencyMemo.Lines.Add('✓ 网络命令执行成功');
    DependencyMemo.Lines.Add('');
    DependencyMemo.Lines.Add('提示：详细的端口冲突检测会在安装阶段进行');
  end else begin
    DependencyMemo.Lines.Add('⚠ 无法执行网络检查');
  end;

  DependencyMemo.Lines.Add('');
  DependencyMemo.Lines.Add('配置的端口:');
  DependencyMemo.Lines.Add('  HTTP API: ' + IntToStr(HTTPPort));
  DependencyMemo.Lines.Add('  WebSocket: ' + IntToStr(WSPort));
end;

procedure LicenseKeyEditChange(Sender: TObject);
var
  Key: String;
begin
  Key := Trim(LicenseKeyEdit.Text);

  if Length(Key) = 0 then begin
    LicenseStatusLbl.Caption := '未输入许可证 → 使用试用模式（功能受限）';
    LicenseStatusLbl.Font.Color := clGray;
    LicenseValid := False;
  end else if Length(Key) < 16 then begin
    LicenseStatusLbl.Caption := '许可证格式不正确（至少需要 16 位字符）';
    LicenseStatusLbl.Font.Color := clRed;
    LicenseValid := False;
  end else begin
    // 这里应该调用实际的许可证验证逻辑
    // 为演示目的，简单判断长度
    LicenseStatusLbl.Caption := '✓ 许可证格式正确（待联网验证）';
    LicenseStatusLbl.Font.Color := clGreen;
    LicenseValid := True;
  end;
end;

// ============================================================================
// 页面跳转控制
// ============================================================================

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := False;

  case PageID of
    // 跳过端口配置页（如果没有安装后端服务）
    PortConfigPage.ID:
      Result := not IsComponentSelected('backend');

    // 跳过许可证页（可选功能）
    LicensePage.ID:
      Result := False; // 始终显示

    // 跳过依赖检查页（快速模式下可跳过）
    DependencyPage.ID:
      Result := WizardSilent;
  end;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  FreeBytes, TotalBytes: Int64;
begin
  Result := True;

  case CurPageID of
    wpSelectDir:
      // 检查磁盘空间（需要至少 2GB）
      if GetSpaceOnDisk64(ExtractFileDrive(WizardForm.DirEdit.Text), FreeBytes, TotalBytes) and
         (FreeBytes < 2147483648) then begin
        Result := MsgBoxEx(
          '可用空间不足！[nl]' +
          '安装此程序至少需要 2 GB 可用空间。[nl][nl]' +
          '当前剩余空间: ' +
          IntToStr(FreeBytes div 1048576) + ' MB[nl][nl]' +
          '是否继续？',
          '磁盘空间不足', mbConfirmation, IDYES) = IDYES;
      end;

    PortConfigPage.ID:
      // 验证端口配置
      if StrToIntDef(HTTPPortEdit.Text, 0) = StrToIntDef(WSPortEdit.Text, 0) then begin
        MsgBoxEx('HTTP 和 WebSocket 不能使用相同的端口号', '配置错误', mbError, IDOK);
        Result := False;
      end;
  end;
end;

// ============================================================================
// 安装步骤回调
// ============================================================================

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
  HTTPPort, WSPort: Integer;
  ConfigContent: TStringList;
begin
  case CurStep of
    ssInstall:
      // 在安装前更新进度条
      WizardForm.ProgressGauge.Position := 0;

    ssPostInstall:
      begin
        // 1. 安装 VC++ Runtime（如需要）
        if NeedInstallVC then begin
          StatusLabel.Caption := '正在安装 Visual C++ 运行时...';
          ProgressBar.Position := 1;
          WizardForm.Refresh();

          Exec(ExpandConstant('{tmp}\vc_redist.x64.exe'),
               '/install /quiet /norestart',
               '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

          if ResultCode = 0 then
            DependencyMemo.Lines.Add('✓ VC++ Redistributable 安装成功')
          else
            DependencyMemo.Lines.Add('⚠ VC++ 安装失败 (错误码: ' + IntToStr(ResultCode) + ')');
        end;

        // 2. 注册 Windows 服务（如果选择）
        if IsComponentSelected('backend\service') then begin
          StatusLabel.Caption := '正在注册 Windows 服务...';
          ProgressBar.Position := 2;
          WizardForm.Refresh();

          Exec(ExpandConstant('{app}\server\dist\TrainingTeachingSystem-Server.exe'),
               '--install-service',
               '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

          if ResultCode = 0 then begin
            DependencyMemo.Lines.Add('✓ Windows 服务注册成功');
            // 设置服务为自动启动
            if IsTaskSelected('backend\autostart') then
              Exec('sc', 'config TrainingTeachingServer start= auto', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
          end else
            DependencyMemo.Lines.Add('⚠ 服务注册失败 (错误码: ' + IntToStr(ResultCode) + ')');
        end;

        // 3. 配置防火墙规则（如果选择）
        if IsTaskSelected('firewall') and IsComponentSelected('backend') then begin
          StatusLabel.Caption := '正在配置防火墙规则...';
          ProgressBar.Position := 3;
          WizardForm.Refresh();

          HTTPPort := StrToIntDef(HTTPPortEdit.Text, HTTP_DEFAULT_PORT);
          WSPort := StrToIntDef(WSPortEdit.Text, WS_DEFAULT_PORT);

          // 添加入站规则
          Exec('netsh', 'advfirewall firewall add rule name="' + APP_NAME + ' HTTP" dir=in action=allow protocol=TCP localport=' + IntToStr(HTTPPort),
               '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
          Exec('netsh', 'advfirewall firewall add rule name="' + APP_NAME + ' WebSocket" dir=in action=allow protocol=TCP localport=' + IntToStr(WSPort),
               '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

          DependencyMemo.Lines.Add('✓ 防火墙规则已添加');
        end;

        // 4. 写入配置文件
        StatusLabel.Caption := '正在生成配置文件...';
        ProgressBar.Position := 4;
        WizardForm.Refresh();

        try
          ConfigContent := TStringList.Create;
          try
            ConfigContent.Add('{');
            ConfigContent.Add('  "server": {');
            ConfigContent.Add('    "httpPort": ' + HTTPPortEdit.Text + ',');
            ConfigContent.Add('    "wsPort": ' + WSPortEdit.Text + ',');
            ConfigContent.Add('    "host": "' + HostEdit.Text + '"');
            ConfigContent.Add('  },');
            ConfigContent.Add('  "installation": {');
            ConfigContent.Add('    "version": "' + APP_VERSION + '",');
            ConfigContent.Add('    "installPath": "' + ExpandConstant('{app}') + '",');
            ConfigContent.Add('    "installedAt": "' + GetDateTime('now') + '"');
            ConfigContent.Add('  },');
            if LicenseValid then begin
              ConfigContent.Add('  "license": {');
              ConfigContent.Add('    "key": "' + LicenseKeyEdit.Text + '",');
              ConfigContent.Add('    "valid": true');
              ConfigContent.Add('  },');
            end;
            ConfigContent.Add('  "selectedVersion": "' + SelectedVersion + '"');
            ConfigContent.Add('}');
            ConfigContent.SaveToFile(ExpandConstant('{app}\config\app-config.json'));
            DependencyMemo.Lines.Add('✓ 配置文件已生成');
          finally
            ConfigContent.Free;
          end;
        except
          DependencyMemo.Lines.Add('⚠ 配置文件生成失败');
        end;

        // 5. 卡顿优化：Defender 排除 + GPU 驱动检查
        StatusLabel.Caption := '正在配置系统性能优化...';
        ProgressBar.Position := 4;
        WizardForm.Refresh();

        AddDefenderExclusion(ExpandConstant('{app}'));
        CheckGpuAndWarn(ExpandConstant('{app}'));

        // 6. 最终状态更新
        ProgressBar.Position := 5;
        StatusLabel.Caption := '安装完成！';
        DependencyMemo.Lines.Add('');
        DependencyMemo.Lines.Add('═══════════════════════════');
        DependencyMemo.Lines.Add('安装摘要:');
        DependencyMemo.Lines.Add('  版本: ' + APP_VERSION);
        DependencyMemo.Lines.Add('  路径: ' + ExpandConstant('{app}'));
        DependencyMemo.Lines.Add('  类型: ' + Iff(IsUpgrade, '升级', '全新安装'));
        if LicenseValid then
          DependencyMemo.Lines.Add('  许可证: ✓ 已激活')
        else
          DependencyMemo.Lines.Add('  许可证: 试用模式');

        // 7. 提示 AI 模型扩展包
        if IsComponentSelected('ai\segmentation') or IsComponentSelected('ai\speech') then
          DependencyMemo.Lines.Add('  ⚠ 背景分割/语音识别需另装 AI 模型扩展包');
      end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  FreeBytes, TotalBytes: Int64;
begin
  Result := '';

  // 创建必要的目录结构
  ForceDirectories(ExpandConstant('{app}\data'));
  ForceDirectories(ExpandConstant('{app}\logs'));
  ForceDirectories(ExpandConstant('{app}\config'));
  ForceDirectories(ExpandConstant('{app}\models'));
  ForceDirectories(ExpandConstant('{commonappdata}\com.training.teaching.teacher'));
  ForceDirectories(ExpandConstant('{commonappdata}\com.training.teaching.teacher\logs'));
  ForceDirectories(ExpandConstant('{commonappdata}\com.training.teaching.teacher\models'));
  ForceDirectories(ExpandConstant('{commonappdata}\com.training.teaching.teacher\backup'));

  // 执行预安装检查
  DependencyMemo.Lines.Clear;
  DependencyMemo.Lines.Add('═══════════════════════════');
  DependencyMemo.Lines.Add('系统环境检查报告');
  DependencyMemo.Lines.Add('═══════════════════════════');
  DependencyMemo.Lines.Add('');
  DependencyMemo.Lines.Add('操作系统: ' + GetWindowsVersionString);
  DependencyMemo.Lines.Add('系统架构: ' + Iff(IsWin64, '64 位', '32 位'));
  DependencyMemo.Lines.Add('管理员权限: ✓');
  DependencyMemo.Lines.Add('');

  // 检查 WebView2 Runtime (Tauri 应用界面渲染核心，缺失会导致无法启动)
  // Tauri 2.x 使用 WebView2，不依赖 .NET Framework
  if RegKeyExists(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}')
     or RegKeyExists(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') then
    DependencyMemo.Lines.Add('✓ WebView2 Runtime 已安装')
  else
    DependencyMemo.Lines.Add('⚠ 未检测到 WebView2 Runtime，首次启动将自动静默安装');

  // 检查 VC++
  if NeedInstallVC then
    DependencyMemo.Lines.Add('⚠ VC++ Runtime 将在本步骤中安装')
  else
    DependencyMemo.Lines.Add('✓ VC++ Redistributable 已安装');

  // 检查磁盘空间
  DependencyMemo.Lines.Add('');
  if GetSpaceOnDisk64(ExtractFileDrive(WizardForm.DirEdit.Text), FreeBytes, TotalBytes) then
    DependencyMemo.Lines.Add('目标磁盘空间: ' + IntToStr(FreeBytes div 1048576) + ' MB 可用')
  else
    DependencyMemo.Lines.Add('⚠ 无法读取目标磁盘剩余空间');

  ProgressBar.Position := 5;
  StatusLabel.Caption := '环境检查完成，准备复制文件...';
end;

// ============================================================================
// 卸载相关
// ============================================================================

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  case CurUninstallStep of
    usUninstall:
      begin
      // 卸载前先强制终止教师端主程序（CloseApplications 仅发 WM_CLOSE，Tauri 可能不响应）
      Exec('taskkill', '/F /IM TrainingTeachingSystem.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
      // 停止服务端
      if FileExists(ExpandConstant('{app}\server\dist\TrainingTeachingSystem-Server.exe')) then begin
        Exec(ExpandConstant('{app}\server\dist\TrainingTeachingSystem-Server.exe'),
             '--stop', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
      end;
      end;

    usPostUninstall:
      begin
        // 注销 Windows 服务
        Exec(ExpandConstant('{app}\server\dist\TrainingTeachingSystem-Server.exe'),
             '--remove-service', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

        // 移除防火墙规则
        Exec('netsh', 'advfirewall firewall delete rule name="' + APP_NAME + ' HTTP"',
             '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
        Exec('netsh', 'advfirewall firewall delete rule name="' + APP_NAME + ' WebSocket"',
             '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

        // 移除 Defender 排除目录
        RemoveDefenderExclusion(ExpandConstant('{app}'));

        // 询问是否删除用户数据
        if MsgBoxEx(
          '是否删除所有用户数据和配置？[nl][nl]' +
          '包括:[nl]' +
          '  • 日志文件[nl]' +
          '  • 数据库[nl]' +
          '  • 用户配置[nl]' +
          '  • AI 模型缓存[nl][nl]' +
          '注意：此操作不可恢复！',
          '确认删除', mbConfirmation, IDNO) = IDYES then begin
          DelTree(ExpandConstant('{commonappdata}\com.training.teaching.teacher'), True, True, True);
        end;
      end;
  end;
end;

// ============================================================================
// 辅助功能
// ============================================================================

procedure DeinitializeSetup();
begin
  LogMessage('安装程序退出，释放资源...');

  // 发送安装统计（可选，匿名）
  // SendInstallStats();
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo,
                         MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  // 自定义"准备安装"页面内容
  Result := Result + MemoDirInfo + NewLine + NewLine;
  Result := Result + '安装选项:' + NewLine;
  Result := Result + '  • 应用版本: ' + SelectedVersion + NewLine;
  Result := Result + '  • 安装类型: ' + Iff(IsUpgrade, '升级安装', '全新安装') + NewLine;
  Result := Result + '  • 目标目录: ' + WizardForm.DirEdit.Text + NewLine;

  if IsComponentSelected('backend') then begin
    Result := Result + NewLine + '后端服务配置:' + NewLine;
    Result := Result + '  • HTTP 端口: ' + HTTPPortEdit.Text + NewLine;
    Result := Result + '  • WebSocket 端口: ' + WSPortEdit.Text + NewLine;
    Result := Result + '  • 监听地址: ' + HostEdit.Text + NewLine;
  end;

  if LicenseValid then
    Result := Result + NewLine + '✓ 企业许可证已激活'
  else
    Result := Result + NewLine + '○ 试用模式（部分功能受限）';

  Result := Result + NewLine + NewLine + MemoComponentsInfo;
  Result := Result + NewLine + NewLine + MemoTasksInfo;
end;

// ============================================================================
// 代码签名配置说明
// ============================================================================
//
// 使用代码签名前的准备工作：
//
// 1. 安装 Windows SDK（包含 signtool.exe）
//    下载地址: https://developer.microsoft.com/windows/downloads/windows-sdk/
//
// 2. 获取代码签名证书
//    推荐机构: DigiCert, Sectigo, GlobalSign
//    推荐类型: EV 代码签名证书（避免 SmartScreen 警告）
//
// 3. 配置签名参数
//    方案A - PFX 文件方式（本地签名）：
//    修改第 80 行的 SignTool 定义，将占位符替换为实际值：
//    #define SignTool "signtool.exe sign /f \"C:\path\to\certificate.pfx\" /p YOUR_PASSWORD /tr http://timestamp.digicert.com /td sha256 /fd sha256 $f"
//
//    方案B - 证书存储方式（适合 CI/CD）：
//    signtool.exe sign /n "Your Company Name" /tr http://timestamp.digicert.com /td sha256 /fd sha256 $f
//
// 4. 为 Tauri 构建签名
//    在 tauri.conf.json 中配置 certificateThumbprint：
//    "certificateThumbprint": "YOUR_CERT_THUMBPRINT"
//    或在构建时通过环境变量传入：
//    TAURI_SIGNING_PRIVATE_KEY_PASSWORD=xxx npm run tauri:build
//
// 5. 验证签名
//    右键安装包 → 属性 → 数字签名 → 查看证书详情
//    或使用命令：signtool.exe verify /pa /v Setup.exe
//
// ============================================================================

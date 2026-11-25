; ============================================================================
; 实训教学系统 - 教师端独立安装脚本
; 版本: 2.0.0
; 适用于: InnoSetup 6.x
; 编译命令: ISCC installer-teacher.iss
; ============================================================================

#define MyAppName "实训教学系统 - 教师端"
#define MyAppVerName "实训教学系统 v2.0.0"
#define MyAppPublisher "实训教学系统开发团队"
#define MyAppURL "https://github.com/training-teaching-system"
#define MyAppExeName "TrainingTeachingSystem.exe"

[Setup]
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
OutputDir=.
OutputBaseFilename=TrainingTeachingSystem-Teacher-Setup-2.0.0
SetupIconFile=tauri-app\src-tauri\icons\icon.ico
Compression=lzma2/ultra64
SolidCompression=yes
LZMAUseSeparateProcess=yes
LZMADictionarySize=262144
LZMANumFastBytes=256
WindowVisible=yes
WindowShowCaption=no
WindowResizable=no
BackColor=$E8F4FD
BackColor2=$B8D8F0
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion=2.0.0
VersionInfoCompany={#MyAppPublisher}
MinVersion=6.1sp1
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
AlwaysShowDirOnReadyPage=yes
DisableProgramGroupPage=yes
CloseApplications=yes

[Languages]
Name: "SimpChinese"; MessagesFile:"F:\20260227\ChineseSimplified.isl"
Name: "English"; MessagesFile:compiler:Default.isl

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "quicklaunchicon"; Description: "{cm:CreateQuickLaunchIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostartapp"; Description: "开机自动启动应用程序"; GroupDescription: "启动行为:"
Name: "autoupdate"; Description: "启用自动更新检查"; GroupDescription: "更新设置:"
Name: "firewall"; Description: "添加防火墙例外规则"; GroupDescription: "网络配置:"
Name: "associatefiles"; Description: "关联文件类型 (.tts/.ttsproj)"; GroupDescription: "文件关联:"

[Dirs]
Name: "{app}"
Name: "{app}\data"
Name: "{app}\logs"
Name: "{app}\config"
Name: "{app}\models"
Name: "{app}\lib\gstreamer-1.0"
Name: "{app}\bin"
Name: "{commonappdata}\com.training.teaching.teacher"; Flags: uninsalwaysuninstall
Name: "{commonappdata}\com.training.teaching.teacher\data"
Name: "{commonappdata}\com.training.teaching.teacher\logs"
Name: "{commonappdata}\com.training.teaching.teacher\models"
Name: "{commonappdata}\com.training.teaching.teacher\backup"

[Files]
; ---- 共享运行时 DLL ----
Source: "tauri-app\target\release\*.dll"; DestDir: "{app}"; Excludes: "onnxruntime_providers_cuda.dll;onnxruntime_providers_shared.dll;onnxruntime_providers_tensorrt.dll;onnxruntime_providers_nv_tensorrt_rtx.dll"; Flags: ignoreversion
Source: "tauri-app\target\release\lib\gstreamer-1.0\*"; DestDir: "{app}\lib\gstreamer-1.0"; Flags: ignoreversion recursesubdirs

; ---- 教师端主程序 ----
Source: "tauri-app\target\release\training-teaching-system.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion

; ---- AI 模型 ----
Source: "tauri-app\\models\\yolox_s.onnx"; DestDir: "{app}\\models"; Flags: ignoreversion
Source: "tauri-app\\models\\yolox_nano.onnx"; DestDir: "{app}\\models"; Flags: skipifsourcedoesntexist ignoreversion
Source: "tauri-app\\models\\rtmpose-t.onnx"; DestDir: "{app}\\models"; Flags: skipifsourcedoesntexist ignoreversion
Source: "tauri-app\\models\\ggml-small.bin"; DestDir: "{app}\\models"; Flags: ignoreversion

; ---- FFmpeg 工具集 ----
Source: "tauri-app\src-tauri\bin\ffmpeg.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
Source: "tauri-app\src-tauri\bin\ffprobe.exe"; DestDir: "{app}\bin"; Flags: ignoreversion

; ---- TinyLlama 小模型 (问答助手) ----
Source: "tauri-app\src-tauri\models\TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf"; DestDir: "{app}\models"; Flags: ignoreversion

; ---- VC++ Runtime ----
Source: "tauri-app\src-tauri\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall

; ---- WebView2 Runtime (Tauri 界面渲染核心) ----
Source: "tauri-app\src-tauri\MicrosoftEdgeWebView2RuntimeInstaller.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall skipifsourcedoesntexist

; ---- 诊断工具 ----
Source: "diagnose.bat"; DestDir: "{app}\tools"; Flags: skipifsourcedoesntexist
Source: "auto-fix.bat"; DestDir: "{app}\tools"; Flags: skipifsourcedoesntexist

; ---- 文档 ----
Source: "README.md"; DestDir: "{app}"; Flags: skipifsourcedoesntexist
Source: "LICENSE.md"; DestDir: "{app}"; Flags: skipifsourcedoesntexist

; ---- 服务端 (Node.js) ----
Source: "server\dist\TrainingTeachingSystem-Server.exe"; DestDir: "{app}\server\dist"; Flags: skipifsourcedoesntexist ignoreversion
Source: "server\config.json"; DestDir: "{app}\server"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "server\web\*"; DestDir: "{app}\server\web"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\启动服务端"; Filename: "{app}\server\dist\TrainingTeachingSystem-Server.exe"; Parameters: "--start"
Name: "{group}\停止服务端"; Filename: "{app}\server\dist\TrainingTeachingSystem-Server.exe"; Parameters: "--stop"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
Name: "{group}\{cm:ProgramOnTheWeb,{#MyAppName}}"; Filename: "{#MyAppURL}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\server\dist\TrainingTeachingSystem-Server.exe"; Parameters: "--start"; Flags: nowait skipifsilent; StatusMsg: "正在启动服务端..."
Filename: "{tmp}\MicrosoftEdgeWebView2RuntimeInstaller.exe"; Parameters: "/silent /install"; Check: NeedInstallWebView2; StatusMsg: "正在安装 WebView2 Runtime..."
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; Check: NeedInstallVCRedist; StatusMsg: "正在安装 VC++ 运行时..."

[Registry]
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Version"; ValueData: "2.0.0"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Publisher"; ValueData: "{#MyAppPublisher}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: """{app}\{#MyAppExeName}"" --autostart"; Flags: uninsdeletevalue
Root: HKCR; Subkey: ".tts"; ValueType: string; ValueName: ""; ValueData: "TTSProject.File"; Flags: uninsdeletevalue
Root: HKCR; Subkey: ".ttsproj"; ValueType: string; ValueName: ""; ValueData: "TTSProject.File"; Flags: uninsdeletevalue
Root: HKCR; Subkey: "TTSProject.File"; ValueType: string; ValueName: ""; ValueData: "实训教学系统项目文件"; Flags: uninsdeletekey
Root: HKCR; Subkey: "TTSProject\File\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\{#MyAppExeName},0"; Flags: uninsdeletekey

[Code]
function NeedInstallVCRedist: Boolean;
begin
  Result := not RegKeyExists(HKLM, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64');
end;

function NeedInstallWebView2: Boolean;
begin
  // 检查 WebView2 Runtime 是否已安装
  Result := not (
    RegKeyExists(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') or
    RegKeyExists(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}') or
    RegKeyExists(HKCU, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}')
  );
end;

function InitializeSetup: Boolean;
var
  WebView2Key: String;
begin
  Result := True;
  if RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then Exit;
  if RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then Exit;
  if RegQueryStringValue(HKCU, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then Exit;
  if MsgBox('未检测到 WebView2 Runtime，教师端需要此组件才能运行。' #13#10 #13#10 +
    '是否继续安装？', mbConfirmation, MB_YESNO) = IDNO then
    Result := False;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    // 停止服务端
    Exec('taskkill', '/F /IM TrainingTeachingSystem-Server.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    // 停止教师端
    Exec('taskkill', '/F /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;

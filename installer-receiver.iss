; ============================================================================
; 实训教学系统 - 接收端独立安装脚本
; 版本: 2.0.0
; ============================================================================
#define MyAppName "实训教学系统 - 接收端"
#define MyAppPublisher "实训教学系统开发团队"
#define MyAppURL "https://github.com/training-teaching-system"
#define MyAppExeName "TrainingTeachingSystem-Receiver.exe"

[Setup]
AppId={{C3D4E5F6-A7B8-9012-CDEF-345678901234}
AppName={#MyAppName}
AppVersion=2.0.0
AppVerName={#MyAppName} v2.0.0
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
DefaultDirName={autopf}\TrainingTeachingSystem-Receiver
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=.
OutputBaseFilename=TrainingTeachingSystem-Receiver-Setup-2.0.0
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
; ---- 安装/卸载时自动关闭正在运行的应用 ----
CloseApplications=yes

[Languages]
Name: "SimpChinese"; MessagesFile:"F:\20260227\ChineseSimplified.isl"
Name: "English"; MessagesFile:compiler:Default.isl

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加选项:"
Name: "autostartapp"; Description: "开机自启动"; GroupDescription: "附加选项:"

[Dirs]
Name: "{app}"
Name: "{app}\data"
Name: "{app}\logs"
Name: "{app}\lib\gstreamer-1.0"
Name: "{app}\models"

[Files]
; ---- 共享运行时 DLL (含 GStreamer 核心 + 编解码器) ----
; 排除 AI 推理/虚拟摄像头等接收端不需要的大 DLL（与学生端一致）
Source: "tauri-app\target\release\*.dll"; DestDir: "{app}"; Excludes: "DirectML.dll;onnxruntime_providers_cuda.dll;onnxruntime_providers_shared.dll;onnxruntime_providers_tensorrt.dll;onnxruntime_providers_nv_tensorrt_rtx.dll;MRCamera.dll;MediaCoreX.dll;VCAM_x64.dll;VCAM_x86.dll;libavserver_MT.dll"; Flags: ignoreversion
; ---- GStreamer 插件 ----
Source: "tauri-app\target\release\lib\gstreamer-1.0\*"; DestDir: "{app}\lib\gstreamer-1.0"; Flags: ignoreversion recursesubdirs
; ---- 接收端主程序 ----
Source: "tauri-app\target\release\training-teaching-receiver.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: skipifsourcedoesntexist ignoreversion
; ---- 前端产物 ----
Source: "tauri-app\dist\receiver\*"; DestDir: "{app}\dist\receiver"; Excludes: "models\*;ort\*;mediapipe\*;mobile-app.html;desktop-overlay.html;annotation.css"; Flags: ignoreversion recursesubdirs
; ---- VC++ Runtime ----
Source: "tauri-app\src-tauri\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall
; ---- 诊断工具 ----
Source: "diagnose.bat"; DestDir: "{app}\tools"; Flags: skipifsourcedoesntexist
Source: "auto-fix.bat"; DestDir: "{app}\tools"; Flags: skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; Check: NeedInstallVCRedist; StatusMsg: "正在安装 VC++ 运行时..."
Filename: "{app}\{#MyAppExeName}"; Description: "启动接收端"; Flags: nowait postinstall skipifsilent

[Registry]
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Version"; ValueData: "2.0.0"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#MyAppName}"; ValueData: """{app}\{#MyAppExeName}"" --autostart"; Flags: uninsdeletevalue; Tasks: autostartapp

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
function NeedInstallVCRedist: Boolean;
begin
  Result := not RegKeyExists(HKLM, 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64');
end;

function InitializeSetup: Boolean;
var
  WebView2Key: String;
begin
  Result := True;
  // 检查多个可能的 WebView2 安装位置
  if RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then
    Exit;
  if RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then
    Exit;
  // 也检查用户级安装
  if RegQueryStringValue(HKCU, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then
    Exit;
  if MsgBox('未检测到 WebView2 Runtime，接收端需要此组件才能运行。' #13#10 #13#10 +
            'WebView2 是 Microsoft Edge 浏览器的核心组件，' #13#10 +
            '用于运行应用程序的内嵌网页界面。' #13#10 #13#10 +
            '是否继续安装？点击"是"将使用系统内置的 Edge 组件。', mbConfirmation, MB_YESNO) = IDNO then
    Result := False;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
    Exec('taskkill', '/F /IM TrainingTeachingSystem-Receiver.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

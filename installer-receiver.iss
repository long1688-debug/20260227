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
; ---- 共享运行时 DLL (158 个, 含 GStreamer 核心 + DirectML + 编解码器) ----
; 关键运行时 DLL - 必须安装
Source: "tauri-app\target\release\*.dll"; DestDir: "{app}"; Flags: ignoreversion
; ---- GStreamer 插件 ----
Source: "tauri-app\target\release\lib\gstreamer-1.0\*"; DestDir: "{app}\lib\gstreamer-1.0"; Flags: ignoreversion recursesubdirs
; ---- 接收端主程序 ----
Source: "tauri-app\target\release\training-teaching-receiver.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: skipifsourcedoesntexist ignoreversion
; ---- 前端产物 ----
Source: "tauri-app\dist\receiver\*"; DestDir: "{app}\dist\receiver"; Flags: ignoreversion recursesubdirs
; ---- Whisper 语音模型 (接收端需要语音识别) ----
Source: "tauri-app\models\ggml-base.bin"; DestDir: "{app}\models"; Flags: skipifsourcedoesntexist ignoreversion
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
  if RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-463b-9f27-9e9e8b9e9e9e}', 'pv', WebView2Key) then
    Exit;
  if RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-463b-9f27-9e9e8b9e9e9e}', 'pv', WebView2Key) then
    Exit;
  if MsgBox('未检测到 WebView2 Runtime，接收端需要此组件才能运行。' #13#10 '是否继续安装？', mbConfirmation, MB_YESNO) = IDNO then
    Result := False;
end;

; ============================================================================
; 实训教学系统 - 服务端独立安装脚本
; 版本: 2.0.0
; 适用于: InnoSetup 6.x
; 编译命令: ISCC installer-server.iss
; ============================================================================

#define MyAppName "实训教学系统 - 服务端"
#define MyAppVerName "实训教学系统 v2.0.0"
#define MyAppPublisher "实训教学系统开发团队"
#define MyAppURL "https://github.com/training-teaching-system"
#define MyAppExeName "TrainingTeachingSystem-Server.exe"

[Setup]
AppId={{B2C3D4E5-F6A7-8901-BCDE-F23456789012}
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
OutputBaseFilename=TrainingTeachingSystem-Server-Setup-2.0.0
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
Name: "autostartapp"; Description: "开机自启动服务"; GroupDescription: "启动行为:"
Name: "firewall"; Description: "添加防火墙例外规则"; GroupDescription: "网络配置:"

[Dirs]
Name: "{app}"
Name: "{app}\logs"
Name: "{app}\data"
Name: "{app}\config"
Name: "{app}\server"
Name: "{app}\server\dist"
Name: "{app}\server\web"
Name: "{commonappdata}\com.training.teaching.server"; Flags: uninsalwaysuninstall
Name: "{commonappdata}\com.training.teaching.server\data"
Name: "{commonappdata}\com.training.teaching.server\logs"

[Files]
; ---- 服务端 Rust 程序 ----
Source: "tauri-app\target\release\training-teaching-server.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion

; ---- Node.js 服务端 ----
Source: "server\dist\TrainingTeachingSystem-Server.exe"; DestDir: "{app}\server\dist"; Flags: skipifsourcedoesntexist ignoreversion
Source: "server\config.json"; DestDir: "{app}\server"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "server\web\*"; DestDir: "{app}\server\web"; Flags: ignoreversion recursesubdirs

; ---- VC++ Runtime ----
Source: "tauri-app\src-tauri\vc_redist.x64.exe"; DestDir: "{tmp}"; Flags: deleteafterinstall

; ---- 诊断工具 ----
Source: "diagnose.bat"; DestDir: "{app}\tools"; Flags: skipifsourcedoesntexist
Source: "auto-fix.bat"; DestDir: "{app}\tools"; Flags: skipifsourcedoesntexist

; ---- 文档 ----
Source: "README.md"; DestDir: "{app}"; Flags: skipifsourcedoesntexist
Source: "LICENSE.md"; DestDir: "{app}"; Flags: skipifsourcedoesntexist

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\启动服务"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--start"
Name: "{group}\停止服务"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--stop"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon
Name: "{group}\{cm:ProgramOnTheWeb,{#MyAppName}}"; Filename: "{#MyAppURL}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "启动服务端"; Flags: nowait postinstall skipifsilent
Filename: "{tmp}\vc_redist.x64.exe"; Parameters: "/install /quiet /norestart"; Check: NeedInstallVCRedist; StatusMsg: "正在安装 VC++ 运行时..."

[Registry]
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Version"; ValueData: "2.0.0"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Publisher"; ValueData: "{#MyAppPublisher}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: string; ValueName: "ExecutablePath"; ValueData: "{app}\server\dist\TrainingTeachingSystem-Server.exe"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: dword; ValueName: "HTTPPort"; ValueData: $1F98; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: dword; ValueName: "WSPort"; ValueData: $1F91; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}\Server"; ValueType: string; ValueName: "Host"; ValueData: "0.0.0.0"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\{#MyAppName}\Update"; ValueType: dword; ValueName: "AutoCheck"; ValueData: 0; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\{#MyAppName}\Update"; ValueType: string; ValueName: "UpdateURL"; ValueData: "{#MyAppURL}/update/check"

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
  if RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then Exit;
  if RegQueryStringValue(HKLM, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then Exit;
  if RegQueryStringValue(HKCU, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', WebView2Key) then Exit;
  if MsgBox('未检测到 WebView2 Runtime，服务端管理界面需要此组件。' #13#10 #13#10 +
    '是否继续安装？', mbConfirmation, MB_YESNO) = IDNO then
    Result := False;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
    Exec('taskkill', '/F /IM {#MyAppExeName}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

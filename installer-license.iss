; ============================================================================
; 实训教学系统 - 授权管理端独立安装脚本
; 仅供内部销售/运维使用，不进入客户分发渠道
; 编译命令: ISCC installer-license.iss
; ============================================================================

#define MyAppName "实训教学系统 - 授权管理"
#define MyAppVerName "实训教学系统 授权管理 v2.0.0"
#define MyAppPublisher "实训教学系统开发团队"
#define MyAppExeName "TrainingTeachingSystem-License.exe"

[Setup]
AppId={{B2C3D4E5-F6A7-8901-BCDE-F23456789012}
AppName={#MyAppName}
AppVersion=2.0.0
AppVerName={#MyAppVerName}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=.
OutputBaseFilename=TrainingTeachingLicense-Setup-2.0.0
SetupIconFile=tauri-app\src-tauri\icons\icon.ico
Compression=lzma2/ultra64
SolidCompression=yes
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog
UninstallDisplayIcon={app}\{#MyAppExeName}
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ShowLanguageDialog=yes
; ---- 安装/卸载时自动关闭正在运行的应用 ----
CloseApplications=yes

[Languages]
Name: "SimpChinese"; MessagesFile:"F:\20260227\ChineseSimplified.isl"
Name: "English"; MessagesFile:compiler:Default.isl

[Types]
Name: "full"; Description: "完整安装"; Flags: iscustom

[Components]
Name: "core"; Description: "授权管理端核心"; Types: full; Flags: fixed

[Dirs]
Name: "{app}"
Name: "{app}\data"
Name: "{app}\server\license_data"
Name: "{app}\server\license_data\keys"

[Files]

Source: "tauri-app\target\release\training-teaching-license.exe"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Components: core; Flags: skipifsourcedoesntexist ignoreversion
Source: "server\dist\TrainingTeachingLicense-Server.exe"; DestDir: "{app}\server"; Components: core; Flags: skipifsourcedoesntexist ignoreversion
Source: "tauri-app\dist\license\*"; DestDir: "{app}\dist\license"; Components: core; Excludes: "models\*;ort\*;mediapipe\*;mobile-app.html;desktop-overlay.html;annotation.css"; Flags: ignoreversion recursesubdirs
Source: "server\license_data\admins.json"; DestDir: "{app}\server\license_data"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "server\license_data\codes.json"; DestDir: "{app}\server\license_data"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "server\license_data\activations.json"; DestDir: "{app}\server\license_data"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "server\license_data\keys\license_private_key_*.pem"; DestDir: "{app}\server\license_data\keys"; Flags: skipifsourcedoesntexist ignoreversion uninsneveruninstall
Source: "server\license_data\keys\license_pubkey_*.bin"; DestDir: "{app}\server\license_data\keys"; Flags: skipifsourcedoesntexist ignoreversion

[Tasks]
Name: "desktopicon"; Description: "创建桌面快捷方式"; GroupDescription: "附加选项:"

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Components: core
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon; Components: core

[Run]
Filename: "{app}\server\TrainingTeachingLicense-Server.exe"; Description: "启动授权服务后端"; Flags: nowait runhidden skipifsilent; Components: core
Filename: "{app}\{#MyAppExeName}"; Description: "启动授权管理端"; Flags: nowait postinstall skipifsilent; Components: core

[Registry]
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "InstallPath"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#MyAppName}"; ValueType: string; ValueName: "Version"; ValueData: "2.0.0"; Flags: uninsdeletekey
[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    Exec('taskkill', '/F /IM TrainingTeachingSystem-License.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
    Exec('taskkill', '/F /IM TrainingTeachingLicense-Server.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;

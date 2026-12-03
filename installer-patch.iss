; ============================================================================
; 实训教学系统 - 扩展补丁包（CUDA 加速 + AI 模型）
; 版本: 2.0.0
; 用途: 为已安装的教师端补充 CUDA 推理加速库与可选的大体积 AI 模型
; 前置: 需先安装"实训教学系统 - 教师端"
; 编译: ISCC installer-patch.iss
;
; 说明:
;   - CUDA 组件按显卡自动判断，仅在检测到 NVIDIA 显卡时写入文件；
;   - AI 模型组件可在安装界面按需勾选，未安装的功能会自动回退；
;   - 本包与教师端主包使用不同的 AppId，卸载互不影响。
; ============================================================================

#define MyAppName "实训教学系统 - 扩展补丁包"
#define MyAppVer "2.0.0"
#define TeacherAppId "A1B2C3D4-E5F6-7890-ABCD-EF1234567890"
#define TeacherExeName "TrainingTeachingSystem.exe"

[Setup]
AppId={{P7CH-2026-PATC-HSET-0000-000000000}
AppName={#MyAppName}
AppVersion={#MyAppVer}
AppVerName={#MyAppName} v{#MyAppVer}
AppPublisher="实训教学系统开发团队"
DefaultDirName={autopf}\实训教学系统 - 教师端
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=.
OutputBaseFilename=TrainingTeachingSystem-Patch-Setup-{#MyAppVer}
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
UninstallDisplayIcon={app}\{#TeacherExeName}
UninstallDisplayName={#MyAppName}
VersionInfoVersion=2.0.0
VersionInfoCompany="实训教学系统开发团队"
MinVersion=6.1sp1
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
AlwaysShowDirOnReadyPage=yes
DisableProgramGroupPage=yes

[Languages]
Name: "SimpChinese"; MessagesFile: "ChineseSimplified.isl"
Name: "English"; MessagesFile: compiler:Default.isl

[Types]
Name: "full"; Description: "完整安装 (CUDA + 全部 AI 模型)"
Name: "custom"; Description: "自定义安装"; Flags: iscustom

[Components]
Name: "speech"; Description: "语音识别模型 (Whisper Small - 465 MB)"; Types: full custom
Name: "pose"; Description: "姿态估计模型 (RTMPose - 21 MB)"; Types: full custom
Name: "qa"; Description: "问答助手模型 (TinyLlama 1.1B Q4 - 607 MB)"; Types: full custom

[Files]
; ====================================================================
; CUDA Runtime 12.x（cudart + cuBLAS）
; 仅检测到 NVIDIA 显卡时安装
; ====================================================================
Source: "cuda-files\cudart64_12.dll"; DestDir: "{app}"; Check: DetectNvidiaGpu; Flags: ignoreversion skipifsourcedoesntexist
Source: "cuda-files\cublas64_12.dll"; DestDir: "{app}"; Check: DetectNvidiaGpu; Flags: ignoreversion skipifsourcedoesntexist
Source: "cuda-files\cublasLt64_12.dll"; DestDir: "{app}"; Check: DetectNvidiaGpu; Flags: ignoreversion skipifsourcedoesntexist

; ====================================================================
; cuDNN 9.x 推理库（9.x 结构含引擎/图等子模块）
; ====================================================================
Source: "cuda-files\cudnn*.dll"; DestDir: "{app}"; Check: DetectNvidiaGpu; Flags: ignoreversion skipifsourcedoesntexist

; ====================================================================
; ONNX Runtime CUDA Provider
; ====================================================================
Source: "cuda-files\onnxruntime_providers_cuda.dll"; DestDir: "{app}"; Check: DetectNvidiaGpu; Flags: ignoreversion skipifsourcedoesntexist
Source: "cuda-files\onnxruntime_providers_shared.dll"; DestDir: "{app}"; Check: DetectNvidiaGpu; Flags: ignoreversion skipifsourcedoesntexist

; ====================================================================
; AI 模型（按组件勾选安装）
; 背景分割使用 Apache-2.0 的 MediaPipe 前端资产，不随包分发任何 ONNX 抠像模型。
; RVM (GPL-3.0) 与 IS-Net/BRIA RMBG-1.4（限制商用）仅供本地开发实验。
; ====================================================================
Source: "tauri-app\models\ggml-small.bin"; DestDir: "{app}\models"; Components: speech; Flags: ignoreversion skipifsourcedoesntexist
Source: "tauri-app\models\rtmpose-t.onnx"; DestDir: "{app}\models"; Components: pose; Flags: ignoreversion skipifsourcedoesntexist
Source: "tauri-app\src-tauri\models\TinyLlama-1.1B-Chat-v1.0.Q4_K_M.gguf"; DestDir: "{app}\models"; Components: qa; Flags: ignoreversion skipifsourcedoesntexist

[Run]
Filename: "{app}\{#TeacherExeName}"; Description: "启动教师端"; Flags: nowait postinstall skipifsilent; Check: TeacherExeExists

[Code]
var
  TeacherDir: String;
  HasNvidia: Boolean;
  HasTeacher: Boolean;

function TeacherExeExists: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\{#TeacherExeName}'));
end;

// 检测 NVIDIA GPU（NVIDIA 驱动安装后 nvcuda.dll 位于 System32）
function DetectNvidiaGpu: Boolean;
begin
  Result := FileExists(ExpandConstant('{sys}\nvcuda.dll'));
end;

// 从注册表查找教师端安装路径
function FindTeacherDir: String;
var
  InstallLoc: String;
begin
  Result := '';
  if RegQueryStringValue(HKLM, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#TeacherAppId}_is1', 'InstallLocation', InstallLoc) then
  begin
    if DirExists(InstallLoc) then
      Result := InstallLoc;
  end;
  if Result = '' then
  begin
    if RegQueryStringValue(HKLM64, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#TeacherAppId}_is1', 'InstallLocation', InstallLoc) then
    begin
      if DirExists(InstallLoc) then
        Result := InstallLoc;
    end;
  end;
end;

function InitializeSetup: Boolean;
begin
  Result := True;
  HasNvidia := DetectNvidiaGpu;
  HasTeacher := False;

  // 1. 查找教师端安装路径
  TeacherDir := FindTeacherDir;
  if TeacherDir <> '' then
  begin
    HasTeacher := True;
  end
  else
  begin
    if MsgBox('未检测到"实训教学系统 - 教师端"的安装。' + #13#10 + #13#10 +
              '请先安装教师端主程序，然后再安装本扩展补丁包。' + #13#10 + #13#10 +
              '如已安装但未自动检测到，可手动选择安装目录继续。' + #13#10 + #13#10 +
              '是否继续？',
              mbConfirmation, MB_YESNO) = IDNO then
    begin
      Result := False;
      Exit;
    end;
  end;

  // 2. 无 NVIDIA 显卡时提示 CUDA 组件将被跳过
  if not HasNvidia then
  begin
    if MsgBox('未检测到 NVIDIA 独立显卡，CUDA 加速组件将被跳过。' + #13#10 + #13#10 +
              'Intel / AMD 显卡请使用随主程序安装的 DirectML 加速，无需额外配置。' + #13#10 +
              'AI 模型组件仍可正常安装。' + #13#10 + #13#10 +
              '是否继续？',
              mbConfirmation, MB_YESNO) = IDNO then
    begin
      Result := False;
      Exit;
    end;
  end;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  // 在选择目录页，如果检测到教师端，自动填入其安装路径
  if (CurPageID = wpSelectDir) and HasTeacher then
  begin
    if WizardDirValue <> TeacherDir then
    begin
      WizardForm.DirEdit.Text := TeacherDir;
    end;
  end;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectDir) and HasTeacher;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    MsgBox('扩展补丁包安装完成！' + #13#10 + #13#10 +
           'CUDA 加速：' + #13#10 +
           '  - 仅在检测到 NVIDIA 显卡时写入，Intel/AMD 显卡自动跳过' + #13#10 + #13#10 +
           'AI 模型：' + #13#10 +
           '  - 已安装的模型将自动被教师端识别' + #13#10 + #13#10 +
           '启动教师端后即可使用相应功能。',
           mbInformation, MB_OK);
  end;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := '';
  if HasNvidia then
    Result := Result + '检测到 NVIDIA 显卡：是（将安装 CUDA 加速组件）' + NewLine
  else
    Result := Result + '检测到 NVIDIA 显卡：否（跳过 CUDA 加速组件）' + NewLine;
  if HasTeacher then
    Result := Result + '教师端路径：' + TeacherDir + NewLine
  else
    Result := Result + '教师端路径：未检测到（手动选择）' + NewLine;
  Result := Result + NewLine + MemoComponentsInfo;
end;

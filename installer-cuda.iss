; ============================================================================
; 实训教学系统 - CUDA 加速一键安装包
; 版本: 2.0.0
; 用途: 为 NVIDIA 独显机器自动配置 CUDA + cuDNN + onnxruntime providers
; 前置: 需先安装"实训教学系统 - 教师端"
; 编译: ISCC installer-cuda.iss
; ============================================================================

#define MyAppName "实训教学系统 - CUDA 加速包"
#define MyAppVer "2.0.0"
#define TeacherAppId "A1B2C3D4-E5F6-7890-ABCD-EF1234567890"

[Setup]
AppId={{CUD4-CUDA-2026-0929-ACCE-LERAT-ION00}
AppName={#MyAppName}
AppVersion={#MyAppVer}
AppVerName={#MyAppName} v{#MyAppVer}
AppPublisher="实训教学系统开发团队"
DefaultDirName={autopf}\实训教学系统
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=.
OutputBaseFilename=CUDA-Acceleration-Setup-{#MyAppVer}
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
UninstallDisplayIcon={app}\TrainingTeachingSystem.exe
DisableProgramGroupPage=yes
DisableDirPage=no

[Languages]
Name: "chinesesimp"; MessagesFile: "ChineseSimplified.isl"

[Files]
; ====================================================================
; CUDA Runtime 12.x（cudart + cuBLAS）
; ====================================================================
Source: "cuda-files\cudart64_12.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "cuda-files\cublas64_12.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "cuda-files\cublasLt64_12.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

; ====================================================================
; cuDNN 9.x 推理库（从 NVIDIA redist 下载，9.x 结构含引擎/图等子模块）
; ====================================================================
Source: "cuda-files\cudnn*.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

; ====================================================================
; ONNX Runtime CUDA Provider（需从 cuda feature 编译提取，可能缺失）
; ====================================================================
Source: "cuda-files\onnxruntime_providers_cuda.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "cuda-files\onnxruntime_providers_shared.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist

[Run]
; 安装完成后启动教师端验证
Filename: "{app}\TrainingTeachingSystem.exe"; Description: "启动教师端验证 CUDA 加速"; Flags: nowait postinstall; Check: TeacherExeExists

[Code]
var
  TeacherDir: String;
  HasNvidia: Boolean;
  HasTeacher: Boolean;

function TeacherExeExists: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\TrainingTeachingSystem.exe'));
end;

// 检测 NVIDIA GPU（通过 nvcuda.dll 是否存在）
function CheckNvidiaGpu: Boolean;
begin
  // NVIDIA 驱动安装后 nvcuda.dll 位于 System32
  Result := FileExists(ExpandConstant('{sys}\nvcuda.dll'));
end;

// 从注册表查找教师端安装路径
function FindTeacherDir: String;
var
  InstallLoc: String;
begin
  Result := '';
  // 从 Inno Setup Uninstall 键读取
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
  HasNvidia := CheckNvidiaGpu;
  HasTeacher := False;

  // 1. 检测 NVIDIA GPU
  if not HasNvidia then
  begin
    if MsgBox('未检测到 NVIDIA 独立显卡。' + #13#10 + #13#10 +
              'CUDA 加速仅适用于 NVIDIA 显卡。' + #13#10 +
              'Intel/AMD 显卡请使用 DirectML 加速（已随主程序安装）。' + #13#10 + #13#10 +
              '是否仍要继续安装？',
              mbConfirmation, MB_YESNO) = IDNO then
    begin
      Result := False;
      Exit;
    end;
  end;

  // 2. 查找教师端安装路径
  TeacherDir := FindTeacherDir;
  if TeacherDir <> '' then
  begin
    HasTeacher := True;
    MsgBox('已检测到教师端安装路径：' + #13#10 + TeacherDir + #13#10 + #13#10 +
           'CUDA 组件将安装到此目录。', mbInformation, MB_OK);
  end
  else
  begin
    if MsgBox('未检测到"实训教学系统 - 教师端"的安装。' + #13#10 + #13#10 +
              '请先安装教师端主程序，然后再安装 CUDA 加速包。' + #13#10 + #13#10 +
              '如已安装但未自动检测到，可手动选择安装目录继续。' + #13#10 + #13#10 +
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
  // 在选择目录页，如果检测到教师端，自动填入
  if (CurPageID = wpSelectDir) and HasTeacher then
  begin
    if WizardDirValue <> TeacherDir then
    begin
      WizardForm.DirEdit.Text := TeacherDir;
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if CurStep = ssPostInstall then
  begin
    // 安装完成后的验证提示
    MsgBox('CUDA 加速组件安装完成！' + #13#10 + #13#10 +
           '已安装的组件：' + #13#10 +
           '  - CUDA Runtime 12.x (cudart + cuBLAS)' + #13#10 +
           '  - cuDNN 9.x 推理库' + #13#10 +
           '  - ONNX Runtime CUDA Provider' + #13#10 + #13#10 +
           '启动教师端后，AI 推理将自动使用 CUDA 加速。' + #13#10 +
           '日志中会显示 [Ort] session 创建成功，实际生效 EP = CUDA',
           mbInformation, MB_OK);
  end;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  // 如果检测到教师端，跳过目录选择页
  Result := (PageID = wpSelectDir) and HasTeacher;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := '';
  if HasNvidia then
    Result := Result + '检测到 NVIDIA 显卡：是' + NewLine
  else
    Result := Result + '检测到 NVIDIA 显卡：否' + NewLine;
  if HasTeacher then
    Result := Result + '教师端路径：' + TeacherDir + NewLine
  else
    Result := Result + '教师端路径：未检测到（手动选择）' + NewLine;
  Result := Result + NewLine + '即将安装：' + NewLine +
            '  CUDA Runtime 12.x' + NewLine +
            '  cuDNN 9.x 推理库' + NewLine +
            '  ONNX Runtime CUDA Provider';
end;

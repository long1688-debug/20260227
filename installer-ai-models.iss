; ============================================================================
; 实训教学系统 - AI 模型扩展包
; 版本: 2.0.0
; 用途: 为教师端补充语音识别/背景分割等大体积 AI 模型
; 前置: 需先安装"实训教学系统 - 教师端"
; 编译: ISCC installer-ai-models.iss
; ============================================================================

#define MyAppName "实训教学系统 - AI 模型扩展包"
#define MyAppVer "2.0.0"
#define TeacherAppId "A1B2C3D4-E5F6-7890-ABCD-EF1234567890"

[Setup]
AppId={{A1M0-DELS-2026-1113-AIMO-DELSS-000001}
AppName={#MyAppName}
AppVersion={#MyAppVer}
AppVerName={#MyAppName} v{#MyAppVer}
AppPublisher="实训教学系统开发团队"
DefaultDirName={autopf}\实训教学系统
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=.
OutputBaseFilename=TrainingTeachingAIModels-Setup-{#MyAppVer}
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

[Types]
Name: "full"; Description: "完整安装 (所有 AI 模型)"
Name: "custom"; Description: "自定义安装"; Flags: iscustom

[Components]
Name: "speech"; Description: "语音识别模型 (Whisper Small - 466 MB)"; Types: full custom
Name: "segmentation"; Description: "背景分割模型 (ISNet - 168 MB)"; Types: full custom
Name: "pose"; Description: "姿态估计模型 (RTMPose - 22 MB)"; Types: full custom

[Files]
; 语音识别模型
Source: "tauri-app\models\ggml-small.bin"; DestDir: "{app}\models"; Components: speech; Flags: skipifsourcedoesntexist ignoreversion
; 背景分割模型
Source: "tauri-app\models\isnet_rmbg.onnx"; DestDir: "{app}\models"; Components: segmentation; Flags: skipifsourcedoesntexist ignoreversion
; 姿态估计模型
Source: "tauri-app\models\rtmpose-t.onnx"; DestDir: "{app}\models"; Components: pose; Flags: skipifsourcedoesntexist ignoreversion

[Run]
Filename: "{app}\TrainingTeachingSystem.exe"; Description: "启动教师端"; Flags: nowait postinstall; Check: TeacherExeExists

[Code]
var
  TeacherDir: String;
  HasTeacher: Boolean;

function TeacherExeExists: Boolean;
begin
  Result := FileExists(ExpandConstant('{app}\TrainingTeachingSystem.exe'));
end;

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
  HasTeacher := False;

  TeacherDir := FindTeacherDir;
  if TeacherDir <> '' then
  begin
    HasTeacher := True;
  end
  else
  begin
    if MsgBox('未检测到"实训教学系统 - 教师端"的安装。' + #13#10 + #13#10 +
              '请先安装教师端主程序，然后再安装 AI 模型扩展包。' + #13#10 + #13#10 +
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
  if (CurPageID = wpSelectDir) and HasTeacher then
  begin
    if WizardDirValue <> TeacherDir then
    begin
      WizardForm.DirEdit.Text := TeacherDir;
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    MsgBox('AI 模型扩展包安装完成！' + #13#10 + #13#10 +
           '已安装的模型将自动被教师端识别。' + #13#10 +
           '启动教师端后，相应功能即可使用。',
           mbInformation, MB_OK);
  end;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectDir) and HasTeacher;
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo, MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := '';
  if HasTeacher then
    Result := Result + '教师端路径：' + TeacherDir + NewLine
  else
    Result := Result + '教师端路径：未检测到（手动选择）' + NewLine;
  Result := Result + NewLine + MemoComponentsInfo;
end;

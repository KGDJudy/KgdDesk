; ============================================================================
;  KgdDesk 安装包脚本  (Inno Setup 6)
;  ---------------------------------------------------------------------------
;  由 installer\build_setup.ps1 调用，一般不需要手工执行：
;     ISCC.exe /DAppVersion=1.4 /DPayload=<目录> /DOutDir=<输出目录> KgdDesk.iss
;
;  特性：中文向导 / 管理员权限 / 目录可改 / 组件可选 / 自动关闭旧进程 /
;        覆盖升级 / 写入"程序和功能" / 生成 unins000.exe 卸载程序
; ============================================================================

#ifndef AppVersion
  #define AppVersion "1.4"
#endif
#ifndef Payload
  #define Payload "payload"
#endif
#ifndef OutDir
  #define OutDir "output"
#endif
#ifndef IconFile
  #define IconFile "..\KgdDesk.ico"
#endif
; 编译时间戳，写入 InstallState 供程序自检（与 src/version.rs 的 BUILD_DATE 一致）
#ifndef BuildDate
  #define BuildDate ""
#endif
; 4 段式版本号，供 VERSIONINFO 使用（Inno 不接受超过 4 段）
#ifndef ViVersion
  #define ViVersion "1.4.0.0"
#endif

#define AppName      "KgdDesk"
#define AppExe       "KgdDesk.exe"
#define AppPublisher "KgdDesk"
#define SvcName      "KgdDesk"

[Setup]
; AppId 是同一个应用的唯一标识，升级时必须保持不变
AppId={{7A3E1B92-4C5D-4E8F-9A21-6B0D2C7F51E3}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#ViVersion}
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} 安装程序
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}

DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=no
AllowNoIcons=yes

OutputDir={#OutDir}
OutputBaseFilename=KgdDesk-{#AppVersion}-Setup
SetupIconFile={#IconFile}
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}

Compression=lzma2/max
SolidCompression=yes
LZMANumBlockThreads=4
WizardStyle=modern
WizardSizePercent=110

PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

ShowLanguageDialog=no
CloseApplications=yes
RestartApplications=no
UsePreviousAppDir=yes
UsePreviousTasks=yes

[Languages]
Name: "chinesesimp"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

; 旧版本用 bat + 7z 方式装过，清掉残留
[InstallDelete]
Type: files; Name: "{app}\setup.bat"
Type: files; Name: "{app}\uninstall.bat"
Type: files; Name: "{app}\config.txt"
Type: files; Name: "{app}\安装.bat"
Type: files; Name: "{app}\启动安装.bat"
; 旧版 NSIS 安装器留下的中文卸载快捷方式，避免开始菜单出现两个卸载入口
Type: files; Name: "{group}\卸载 KgdDesk.lnk"

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Comment: "{#AppName} - 远程桌面"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Comment: "{#AppName} - 远程桌面"; Tasks: desktopicon

[Registry]
Root: HKLM; Subkey: "Software\KgdDesk"; ValueType: string; ValueName: "InstallDir"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\KgdDesk"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}"
; 程序自身用 InstallState\{AppName}\InstallLocation 定位安装目录（服务、托盘自启都依赖它）。
; 缺了这条，程序会退回 Program Files\KgdDesk 的默认路径，改过目录的安装就会找不到自己。
Root: HKLM; Subkey: "Software\KgdDesk\InstallState\KgdDesk"; ValueType: string; ValueName: "InstallLocation"; ValueData: "{app}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\KgdDesk\InstallState\KgdDesk"; ValueType: string; ValueName: "BuildDate"; ValueData: "{#BuildDate}"
Root: HKLM; Subkey: "Software\KgdDesk\InstallState\KgdDesk"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}.0"
Root: HKLM; Subkey: "Software\KgdDesk\InstallState\KgdDesk"; ValueType: string; ValueName: "DisplayVersion"; ValueData: "{#AppVersion}.0"
Root: HKLM; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExe}"; ValueType: string; ValueName: ""; ValueData: "{app}\{#AppExe}"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExe}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"

[Run]
; 1) 注册后台服务（静默模式也会执行）。必须在拉起界面前完成，否则界面会以“未安装”状态启动。
;    这条不 spawn 界面/托盘，界面由下一条以普通用户身份拉起。
Filename: "{app}\{#AppExe}"; Parameters: "--install-service-quiet"; StatusMsg: "正在注册后台服务..."; Flags: runhidden waituntilterminated
; 2) 以“原来的用户”身份启动界面：安装器是提权进程，直接拉起会让界面和托盘也带管理员令牌，
;    容易出现托盘不显示、无法被控、更新时杀不掉等问题。
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent runasoriginaluser

; 卸载时先移除虚拟显示器驱动（usbmmidd_v2），避免系统里留下孤儿设备
[UninstallRun]
Filename: "{app}\{#AppExe}"; Parameters: "--uninstall-amyuni-idd"; Flags: runhidden waituntilterminated; RunOnceId: "UninstallVirtualDisplay"

[UninstallDelete]
; 服务安装时会往“启动”目录放托盘自启快捷方式，卸载时一并清掉
Type: files; Name: "{commonstartup}\{#AppName} Tray.lnk"
Type: filesandordirs; Name: "{app}"

[Code]
const
  LegacyUninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\KgdDesk';

{ ---------- 静默执行一个命令 ---------- }
function RunHidden(const FileName, Params: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(FileName, Params, ExpandConstant('{tmp}'), SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

{ ---------- 停止后台服务并结束进程 ---------- }
procedure StopAppAndService;
begin
  RunHidden(ExpandConstant('{sys}\sc.exe'), 'stop ' + '{#SvcName}');
  Sleep(1000);
  RunHidden(ExpandConstant('{sys}\taskkill.exe'), '/F /IM {#AppExe}');
  Sleep(600);
end;

{ ---------- 删除旧版 bat 方式留下的卸载注册项 ---------- }
procedure RemoveLegacyUninstallEntry;
begin
  if RegKeyExists(HKLM, LegacyUninstallKey) then
    RegDeleteKeyIncludingSubkeys(HKLM, LegacyUninstallKey);
  if RegKeyExists(HKLM64, LegacyUninstallKey) then
    RegDeleteKeyIncludingSubkeys(HKLM64, LegacyUninstallKey);
  if RegKeyExists(HKCU, LegacyUninstallKey) then
    RegDeleteKeyIncludingSubkeys(HKCU, LegacyUninstallKey);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    StopAppAndService;
    RemoveLegacyUninstallEntry;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    StopAppAndService;
    { 移除后台服务 }
    RunHidden(ExpandConstant('{sys}\sc.exe'), 'delete ' + '{#SvcName}');
    Sleep(500);
  end;

  if CurUninstallStep = usPostUninstall then
  begin
    if not UninstallSilent then
    begin
      if MsgBox('是否同时删除 {#AppName} 的个人配置与登录信息？' + #13#10 + #13#10 +
                '选择“否”将保留这些数据，方便以后重新安装。',
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      begin
        DelTree(ExpandConstant('{userappdata}\KgdDesk'), True, True, True);
        DelTree(ExpandConstant('{localappdata}\KgdDesk'), True, True, True);
      end;
    end;
  end;
end;

{ ---------- 卸载前确认 ---------- }
function InitializeUninstall: Boolean;
begin
  Result := True;
end;

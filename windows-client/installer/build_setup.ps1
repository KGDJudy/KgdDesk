<#
.SYNOPSIS
    把 KgdDesk 的已编译产物打成真正的 Windows 安装包 Setup.exe（Inno Setup 6）。

.DESCRIPTION
    为什么用 Inno Setup 而不是 NSIS：NSIS 的 32 位引导程序在本项目目录
    （E:\编译，含中文且 ACL 被特殊设置过）里启动会直接报 "NSIS Error"，
    双击没反应；Inno Setup 是原生 Unicode，中文路径正常。

    流程：
      1. 复制干净的 payload（剔除 setup.bat / uninstall.bat / config.txt 等旧打包残留）
      2. 调用 ISCC.exe 按 installer\KgdDesk.iss 编译
      3. 回读文件版本信息自检

.PARAMETER Version
    版本号，默认读根目录 version.txt。

.EXAMPLE
    .\installer\build_setup.ps1
    .\installer\build_setup.ps1 -Version 1.5
#>
[CmdletBinding()]
param(
    [string]$Version,
    [string]$Root,
    [string]$Payload,
    [string]$OutDir,
    [switch]$KeepStaging
)

$ErrorActionPreference = 'Stop'

# --- 路径解析：优先用 ASCII 的 D:\kgd_ws 联结路径 ---
if (-not $Root) {
    if (Test-Path 'D:\kgd_ws\version.txt') { $Root = 'D:\kgd_ws' }
    else { $Root = Split-Path -Parent $PSScriptRoot }
}
if (-not $Version) { $Version = (Get-Content (Join-Path $Root 'version.txt') -Raw).Trim() }
if (-not $Payload) { $Payload = Join-Path $Root "KgdDesk-$Version-win64" }
if (-not $OutDir)  { $OutDir  = Join-Path $Root 'dist' }
if (-not (Test-Path $OutDir)) { New-Item -ItemType Directory -Path $OutDir | Out-Null }

$iss = Join-Path $Root 'installer\KgdDesk.iss'
$ico = Join-Path $Root 'KgdDesk.ico'
$isccCandidates = @(
    'D:\kgd_ws\tools\innosetup\ISCC.exe'
    'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
    'C:\Program Files\Inno Setup 6\ISCC.exe'
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1

foreach ($p in @($Payload, $iss, $ico)) {
    if (-not (Test-Path $p)) { throw "缺少文件/目录：$p" }
}
if (-not $iscc) { throw "未找到 Inno Setup 编译器 ISCC.exe（可用 tools\innosetup.exe 静默安装）" }

Write-Host "=== 打包 KgdDesk $Version 安装程序 ===" -ForegroundColor Cyan
Write-Host "  源目录 : $Payload"
Write-Host "  输出   : $OutDir"
Write-Host "  编译器 : $iscc"

# --- 1. 生成干净的 payload（用 /MIR 同步，避免整目录删除）---
$stage = Join-Path $Root '.build\payload'
New-Item -ItemType Directory -Path $stage -Force | Out-Null

& robocopy $Payload $stage /MIR /XF setup.bat uninstall.bat config.txt '安装.bat' '启动安装.bat' /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "复制 payload 失败（robocopy 返回 $LASTEXITCODE）" }

$files = Get-ChildItem $stage -Recurse -File
Write-Host ("  文件数 : {0} 个，共 {1:N1} MB" -f $files.Count, (($files | Measure-Object Length -Sum).Sum / 1MB))

# --- 2. 确保脚本是 UTF-8 with BOM（否则中文会乱码）---
function Ensure-Bom([string]$Path) {
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    if (-not ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF)) {
        $text = [System.Text.Encoding]::UTF8.GetString($bytes)
        $enc = New-Object System.Text.UTF8Encoding($true)
        [System.IO.File]::WriteAllText($Path, $text, $enc)
        Write-Host "  已补写 UTF-8 BOM：$(Split-Path $Path -Leaf)"
    }
}
Ensure-Bom $iss
Ensure-Bom $PSCommandPath

# --- 3. 编译 ---
$out = Join-Path $OutDir "KgdDesk-$Version-Setup.exe"

# VERSIONINFO 只接受 4 段以内
$viParts = @($Version.Split('.') + @('0', '0', '0', '0'))[0..3]
$viVersion = $viParts -join '.'

# 与程序编译时写入的 BUILD_DATE 保持一致（is_installed_lower_version 依赖它）
$buildDate = ''
$versionRs = Join-Path $Root 'rustdesk\src\version.rs'
if (Test-Path $versionRs) {
    $mBd = [regex]::Match((Get-Content $versionRs -Raw), 'BUILD_DATE:\s*&str\s*=\s*"([^"]*)"')
    if ($mBd.Success) { $buildDate = $mBd.Groups[1].Value }
}

$isccArgs = @(
    "/DAppVersion=$Version"
    "/DViVersion=$viVersion"
    "/DBuildDate=$buildDate"
    "/DPayload=$stage"
    "/DOutDir=$OutDir"
    "/DIconFile=$ico"
    "/Qp"
    $iss
)
& $iscc @isccArgs
if ($LASTEXITCODE -ne 0) { throw "ISCC 编译失败（返回 $LASTEXITCODE）" }

# --- 4. 自检 ---
if (-not (Test-Path $out)) { throw '编译结束但未生成安装包' }
$item = Get-Item $out
$vi = $item.VersionInfo
Write-Host ''
Write-Host '=== 完成 ===' -ForegroundColor Green
Write-Host ("  文件     : {0}" -f $item.FullName)
Write-Host ("  大小     : {0:N2} MB" -f ($item.Length / 1MB))
Write-Host ("  产品名称 : {0}" -f $vi.ProductName)
Write-Host ("  文件版本 : {0}" -f $vi.FileVersion)
Write-Host ("  说明     : {0}" -f $vi.FileDescription)

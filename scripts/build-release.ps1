# 构建并打包便携版 exe（E:\qingying\QingYing.exe）
#
# 为什么需要这个脚本：
#   DSH 沙箱会给工作区目录打上 Low 完整性标签，目录里新建的 exe 会继承它。
#   Windows 启动 exe 时按「min(用户完整性, 文件完整性)」创建进程，于是双击后
#   进程实际是 Low 完整性：写不了 %LOCALAPPDATA%，WebView2 初始化会报
#   「拒绝访问」或「灾难性故障」，表现为窗口闪一下就消失。
#   所以复制到交付路径后必须把 exe 的完整性标签改回 Medium。
#
# 用法（需要管理员 PowerShell）：
#   powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$dst = Join-Path (Split-Path $root -Parent) "QingYing.exe"   # E:\qingying\QingYing.exe

# 直接调 node + npm-cli.js：沙箱里 npm.ps1 捕获子进程输出会被拒绝（命名管道）
$nodeExe = (Get-Command node.exe -ErrorAction Stop).Source
$npmCli = Join-Path (Split-Path $nodeExe) "node_modules\npm\bin\npm-cli.js"

Push-Location $root
try {
    Write-Host "==> 构建前端"
    & $nodeExe $npmCli run build
    if ($LASTEXITCODE -ne 0) { throw "前端构建失败" }

    Write-Host "==> 打包 Tauri（前端已构建，跳过 beforeBuildCommand）"
    & $nodeExe (Join-Path $root "node_modules\@tauri-apps\cli\tauri.js") build --no-bundle --config '{"build":{"beforeBuildCommand":""}}'
    if ($LASTEXITCODE -ne 0) { throw "Tauri 打包失败" }

    Write-Host "==> 复制到交付路径"
    $built = Join-Path $root "src-tauri\target\release\qingying.exe"
    Copy-Item -LiteralPath $built -Destination $dst -Force

    # 关键一步：去掉从沙箱目录继承的 Low 完整性标签
    icacls $dst /setintegritylevel Medium | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "设置完整性标签失败（需要管理员权限）" }

    $hash = (Get-FileHash $dst -Algorithm SHA256).Hash
    Write-Host ""
    Write-Host "已打包: $dst"
    Write-Host "SHA256: $hash"
    icacls $dst | Select-String "Mandatory"
} finally {
    Pop-Location
}

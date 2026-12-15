<#
  クリップシェルフ（Windows）をビルドして、いつもの場所に入れる。

    powershell -ExecutionPolicy Bypass -File scripts\build.ps1            # ビルド → インストール → 初回だけデスクトップにショートカット
    powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Installer # 配布用のインストーラー（NSIS）も作る
    powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Jobs 2    # メモリーがさらに足りないとき

  待っているあいだは「回る印・段階・経過時間・いま何をしているか」を1行で出し続ける。
  記録は build.log に残る。
#>
param(
    [int]$Jobs = 4,
    [switch]$Installer,
    [switch]$NoInstall,
    [switch]$NoLaunch
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$log = Join-Path $root 'build.log'
$installDir = Join-Path $env:LOCALAPPDATA 'Programs\ClipShelf'
$exeName = 'ClipShelf.exe'
$interactive = -not [Console]::IsOutputRedirected
if (-not $interactive) { try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch {} }
try { $Host.UI.RawUI.WindowTitle = 'クリップシェルフ ビルド' } catch {}

$total = [Diagnostics.Stopwatch]::StartNew()
$spin = @('|', '/', '-', '\')
Set-Content -Path $log -Value "ビルド開始 $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')" -Encoding UTF8

function Format-Time([TimeSpan]$t) { '{0}:{1:00}' -f [int][Math]::Floor($t.TotalMinutes), $t.Seconds }

# 1つの段階を動かし、終わるまで印・経過時間・進み具合を出す
function Invoke-Stage([string]$num, [string]$name, [string]$command) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $out = Join-Path $env:TEMP "clipshelf-build-$PID.out"
    $err = Join-Path $env:TEMP "clipshelf-build-$PID.err"
    Add-Content -Path $log -Value "`n===== $num $name =====`n> $command" -Encoding UTF8
    $p = Start-Process -FilePath 'cmd.exe' -ArgumentList "/d /c $command" -NoNewWindow -PassThru `
        -RedirectStandardOutput $out -RedirectStandardError $err
    $null = $p.Handle   # これがないと PowerShell 5.1 では終了コードが取れない
    $i = 0; $lastPrint = 0
    while (-not $p.HasExited) {
        Start-Sleep -Milliseconds 250
        $i++
        $lines = @()
        if (Test-Path $err) { $lines += Get-Content $err -Tail 40 -ErrorAction SilentlyContinue }
        if (Test-Path $out) { $lines += Get-Content $out -Tail 5 -ErrorAction SilentlyContinue }
        $compiled = 0
        if (Test-Path $err) { $compiled = (Select-String -Path $err -Pattern '^\s*Compiling ' -ErrorAction SilentlyContinue | Measure-Object).Count }
        $now = ($lines | Where-Object { $_ -match '\S' } | Select-Object -Last 1)
        if ($now) { $now = ($now -replace '\s+', ' ').Trim() }
        if ($now -and $now.Length -gt 50) { $now = $now.Substring(0, 50) }
        $extra = if ($compiled -gt 0) { "部品 $compiled 個目 / $now" } else { $now }
        $msg = "{0} [{1}] {2}  経過 {3}  {4}" -f $spin[$i % 4], $num, $name, (Format-Time $sw.Elapsed), $extra
        if ($interactive) {
            $w = [Math]::Max(20, [Console]::WindowWidth - 1)
            if ($msg.Length -gt $w) { $msg = $msg.Substring(0, $w) }
            Write-Host ("`r" + $msg.PadRight($w)) -NoNewline
        } elseif ($sw.Elapsed.TotalSeconds - $lastPrint -ge 15) {
            $lastPrint = $sw.Elapsed.TotalSeconds
            Write-Host $msg
        }
    }
    $p.WaitForExit()
    foreach ($f in $out, $err) { if (Test-Path $f) { Get-Content $f | Add-Content -Path $log -Encoding UTF8; Remove-Item $f -Force } }
    $code = $p.ExitCode
    if ($interactive) { Write-Host ("`r" + ' ' * ([Console]::WindowWidth - 1)) -NoNewline; Write-Host "`r" -NoNewline }
    if ($code -ne 0) {
        Write-Host ("[{0}] {1} 失敗（{2}）  くわしくは build.log" -f $num, $name, (Format-Time $sw.Elapsed)) -ForegroundColor Red
        Get-Content $log -Tail 25 | Write-Host
        exit $code
    }
    Write-Host ("[{0}] {1} 済み（{2}）" -f $num, $name, (Format-Time $sw.Elapsed)) -ForegroundColor Green
}

$env:CARGO_BUILD_JOBS = "$Jobs"
$steps = if ($NoInstall) { 2 } else { 3 }

if (-not (Test-Path (Join-Path $root 'node_modules'))) {
    Invoke-Stage "1/$steps" '部品の準備（npm）' 'npm ci --no-audit --no-fund'
} else {
    Write-Host "[1/$steps] 部品の準備（npm） 済み（入っています）" -ForegroundColor Green
}

$bundle = if ($Installer) { '--bundles nsis' } else { '--no-bundle' }
Invoke-Stage "2/$steps" "本体のビルド（画面＋Rust、同時 $Jobs）" "npx tauri build $bundle"

$built = Join-Path $root "src-tauri\target\release\$exeName"
if (-not $NoInstall) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $running = Get-Process -Name 'ClipShelf' -ErrorAction SilentlyContinue
    if ($running) {
        Write-Host "  動いているクリップシェルフを終了して入れ替えます"
        $running | Stop-Process -Force
        Start-Sleep -Milliseconds 500
    }
    New-Item -ItemType Directory -Force $installDir | Out-Null
    Copy-Item $built (Join-Path $installDir $exeName) -Force
    Write-Host ("[3/$steps] インストール 済み（{0}）  {1}" -f (Format-Time $sw.Elapsed), $installDir) -ForegroundColor Green

    & (Join-Path $PSScriptRoot 'make-shortcut.ps1') -Target (Join-Path $installDir $exeName)

    if (-not $NoLaunch) {
        Start-Process (Join-Path $installDir $exeName)
        Write-Host "  起動しました（タスクトレイにいます）"
    }
}

if ($Installer) {
    Get-ChildItem (Join-Path $root 'src-tauri\target\release\bundle\nsis') -Filter *.exe | ForEach-Object { Write-Host "  インストーラー: $($_.FullName)" }
}
Write-Host ("合計 {0}" -f (Format-Time $total.Elapsed)) -ForegroundColor Cyan

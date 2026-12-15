<#
  デスクトップに「クリップシェルフ」のショートカットを作る（すでにあれば何もしない。-Force で作り直す）
#>
param(
    [string]$Target = (Join-Path $env:LOCALAPPDATA 'Programs\ClipShelf\ClipShelf.exe'),
    [switch]$Force
)
$desktop = [Environment]::GetFolderPath('Desktop')
$lnk = Join-Path $desktop 'クリップシェルフ.lnk'
if ((Test-Path $lnk) -and -not $Force) {
    Write-Host "  デスクトップのショートカットはもうあります"
    return
}
$shell = New-Object -ComObject WScript.Shell
$s = $shell.CreateShortcut($lnk)
$s.TargetPath = $Target
$s.WorkingDirectory = Split-Path $Target -Parent
$s.IconLocation = "$Target,0"
$s.Description = 'クリップシェルフ（クリップボード履歴）'
$s.Save()
Write-Host "  デスクトップにショートカットを作りました: $lnk"

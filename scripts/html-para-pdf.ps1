# Imprime um HTML em PDF com o navegador do sistema, sem abrir janela.
param([string]$Html, [string]$Pdf)
$ErrorActionPreference = 'Stop'
$nav = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
if (-not (Test-Path $nav)) { $nav = "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe" }
$Html = (Resolve-Path $Html).Path
$Pdf = [IO.Path]::GetFullPath($Pdf)
if (Test-Path $Pdf) { Remove-Item $Pdf }
$perfil = Join-Path $env:TEMP "utsim-guia-$PID"
$uri = ([Uri]$Html).AbsoluteUri
Start-Process $nav -Wait -WindowStyle Hidden -ArgumentList '--headless=new', '--disable-gpu', "--user-data-dir=`"$perfil`"", '--no-pdf-header-footer', "--print-to-pdf=`"$Pdf`"", "`"$uri`""
Remove-Item -Recurse -Force $perfil -ErrorAction SilentlyContinue
if (-not (Test-Path $Pdf)) { throw "O PDF não saiu: $Pdf" }
exit 0

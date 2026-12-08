# Instala o launcher Runtime Xbox num Windows zerado, a partir do ultimo release do GitHub.
#
#   irm https://raw.githubusercontent.com/RianViegas/runtimexbox-launcher/main/instalar.ps1 | iex
#
# Com opcoes (ex.: um icone .ico seu para os atalhos):
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/RianViegas/runtimexbox-launcher/main/instalar.ps1))) -Icone C:\caminho\icone.ico
#
# O que faz: baixa RuntimeXbox.exe do ultimo release, confere o sha256 publicado junto, instala em
# %LOCALAPPDATA%\RuntimeXbox\launcher (por usuario, sem admin e fora do OneDrive), guarda o exe anterior
# em dados\backup-launcher-<data>, cria os atalhos na Area de Trabalho e no Iniciar e abre o launcher.
# O proprio launcher segue com o resto (Git, Rust, Build Tools, Syncthing, ports).
param(
    [string]$Pasta = (Join-Path $env:LOCALAPPDATA 'RuntimeXbox'),
    [string]$Icone = '',
    [string]$Repo = 'RianViegas/runtimexbox-launcher',
    [string]$Versao = 'latest',
    [switch]$SemAtalhos,
    [switch]$SemAbrir
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

function Escrever($t) { Write-Host "[Runtime Xbox] $t" }

if ($Icone -and -not (Test-Path -LiteralPath $Icone -PathType Leaf)) { throw "Icone nao encontrado: $Icone" }

$api = if ($Versao -eq 'latest') { "https://api.github.com/repos/$Repo/releases/latest" } else { "https://api.github.com/repos/$Repo/releases/tags/$Versao" }
Escrever "procurando o release em github.com/$Repo ..."
$rel = Invoke-RestMethod -Uri $api -Headers @{ 'User-Agent' = 'RuntimeXbox-Instalador'; 'Accept' = 'application/vnd.github+json' }
$exeUrl = ($rel.assets | Where-Object name -eq 'RuntimeXbox.exe').browser_download_url
$shaUrl = ($rel.assets | Where-Object name -eq 'RuntimeXbox.exe.sha256').browser_download_url
if (-not $exeUrl -or -not $shaUrl) { throw "o release $($rel.tag_name) nao tem RuntimeXbox.exe e RuntimeXbox.exe.sha256" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("RuntimeXbox-" + [guid]::NewGuid().ToString('n'))
New-Item -ItemType Directory -Force $tmp | Out-Null
try {
    Escrever "baixando $($rel.tag_name) ..."
    Invoke-WebRequest -Uri $exeUrl -OutFile "$tmp\RuntimeXbox.exe" -UseBasicParsing -Headers @{ 'User-Agent' = 'RuntimeXbox-Instalador' }
    Invoke-WebRequest -Uri $shaUrl -OutFile "$tmp\RuntimeXbox.exe.sha256" -UseBasicParsing -Headers @{ 'User-Agent' = 'RuntimeXbox-Instalador' }
    $esperado = ((Get-Content "$tmp\RuntimeXbox.exe.sha256" -Raw).Trim() -split '\s+')[0].ToLower()
    $obtido = (Get-FileHash "$tmp\RuntimeXbox.exe" -Algorithm SHA256).Hash.ToLower()
    if ($esperado.Length -ne 64 -or $obtido -ne $esperado) { throw "sha256 nao confere (esperado $esperado, baixado $obtido): nada foi instalado" }
    Escrever "sha256 confere: $obtido"

    $dirExe = Join-Path $Pasta 'launcher'
    New-Item -ItemType Directory -Force $dirExe, (Join-Path $Pasta 'config'), (Join-Path $Pasta 'dados') | Out-Null
    $exe = Join-Path $dirExe 'RuntimeXbox.exe'
    if (Test-Path $exe) {
        $bk = Join-Path $Pasta ("dados\backup-launcher-" + (Get-Date -Format 'yyyyMMdd-HHmmss'))
        New-Item -ItemType Directory -Force $bk | Out-Null
        Copy-Item $exe $bk
        Escrever "versao anterior guardada em $bk"
        # se estiver aberto, o Windows deixa renomear o exe em uso
        $velho = Join-Path $dirExe 'RuntimeXbox.old.exe'
        Remove-Item $velho -Force -ErrorAction SilentlyContinue
        Move-Item $exe $velho -Force
    }
    Copy-Item "$tmp\RuntimeXbox.exe" $exe -Force
    Unblock-File $exe -ErrorAction SilentlyContinue
    Escrever "instalado em $exe"

    $icoAtalho = "$exe,0"
    if ($Icone) {
        # tambem usado pela autoatualizacao do launcher ao recompilar nesta maquina
        Copy-Item -LiteralPath $Icone (Join-Path $dirExe 'icone.ico') -Force
        $icoAtalho = (Join-Path $dirExe 'icone.ico') + ',0'
    }

    if (-not $SemAtalhos) {
        $sh = New-Object -ComObject WScript.Shell
        foreach ($d in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {
            $l = $sh.CreateShortcut((Join-Path $d 'Runtime Xbox.lnk'))
            $l.TargetPath = $exe; $l.WorkingDirectory = $dirExe; $l.IconLocation = $icoAtalho
            $l.Description = 'Runtime Xbox - ports de GTA VI'; $l.Save()
            Escrever "atalho: $($l.FullName)"
        }
    }

    if (-not $SemAbrir) {
        Escrever 'abrindo o launcher: ele instala o que faltar (Git, Rust, Build Tools) e compila os ports.'
        Start-Process $exe -WorkingDirectory $dirExe
    }
    Escrever 'pronto.'
}
finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

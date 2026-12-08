# Troca o Painel.ps1 antigo pelo launcher novo, sem apagar nada.
#  1. Backup de Painel.ps1, scripts e atalhos antigos em dados\backup-painel-<data>.
#  2. Copia o launcher (exe, icone, patches) para <raiz>\launcher e <raiz>\config\patches.
#  3. Troca o Painel.ps1 por um stub que so abre o launcher (quem usar o caminho antigo cai no novo).
#  4. Recria os atalhos "Runtime Xbox" (area de trabalho e menu Iniciar) apontando para o exe.
param(
    [string]$Raiz = "$env:USERPROFILE\RuntimeXbox",
    [Parameter(Mandatory)][string]$Origem   # pasta com RuntimeXbox.exe, icone.ico (opcional) e patches\
)
$ErrorActionPreference = 'Stop'

if (Get-Process -Name game_scarlett_master, larp, MiniXS -ErrorAction SilentlyContinue) {
    throw 'O jogo esta aberto. Feche antes de migrar.'
}

$data = Get-Date -Format 'yyyyMMdd-HHmm'
$bk = Join-Path $Raiz "dados\backup-painel-$data"
New-Item -ItemType Directory -Force $bk | Out-Null

$desk = [Environment]::GetFolderPath('Desktop')
$progs = [Environment]::GetFolderPath('Programs')
$itens = @(
    "$Raiz\Painel.ps1", "$Raiz\Iniciar-Larp.ps1", "$Raiz\Manter-Tela.ps1", "$Raiz\config\icone.ico",
    "$desk\Runtime Xbox.lnk", "$desk\larp.lnk", "$progs\Runtime Xbox.lnk"
)
foreach ($i in $itens) {
    if (Test-Path -LiteralPath $i) {
        $nome = if ($i -like "$progs*") { 'menu-' + (Split-Path $i -Leaf) } else { Split-Path $i -Leaf }
        Copy-Item -LiteralPath $i -Destination (Join-Path $bk $nome) -Force
        "backup: $i"
    }
}
# historico de fps e saves ficam onde estao (o launcher le dados\fps\historico.csv e dados\saves).

$dest = Join-Path $Raiz 'launcher'
New-Item -ItemType Directory -Force $dest, "$Raiz\config\patches" | Out-Null
$exe = Join-Path $dest 'RuntimeXbox.exe'
if (Test-Path $exe) { Copy-Item $exe (Join-Path $bk 'RuntimeXbox-anterior.exe') -Force }
Copy-Item (Join-Path $Origem 'RuntimeXbox.exe') $exe -Force
if (Test-Path (Join-Path $Origem 'icone.ico')) { Copy-Item (Join-Path $Origem 'icone.ico') $dest -Force }
if (Test-Path (Join-Path $Origem 'patches')) {
    Get-ChildItem (Join-Path $Origem 'patches') -Filter *.patch | ForEach-Object {
        $alvo = Join-Path "$Raiz\config\patches" $_.Name
        if ((Test-Path $alvo) -and ((Get-FileHash $alvo).Hash -ne (Get-FileHash $_.FullName).Hash)) {
            Copy-Item $alvo (Join-Path $bk $_.Name) -Force
        }
        Copy-Item $_.FullName $alvo -Force
    }
}
"launcher: $exe"

$stub = @"
# Substituido pelo launcher RuntimeXbox em $data. Original em dados\backup-painel-$data\Painel.ps1
Start-Process -FilePath '$exe'
"@
Set-Content -LiteralPath "$Raiz\Painel.ps1" -Value $stub -Encoding UTF8
'Painel.ps1 agora abre o launcher.'

Start-Process -FilePath $exe -ArgumentList '--atalhos' -Wait
"backup em $bk"

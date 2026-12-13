param(
    [ValidateSet('jogar', 'ajustes', 'ports', 'desempenho', 'coop', 'ajuda', 'manutencao')][string]$Aba = 'jogar',
    [ValidateSet('1920x1080', '1280x720')][string]$Tamanho = '1920x1080',
    [ValidateSet('visual', 'primeiro-uso', 'diagnostico', 'compilando', 'atualizacoes')][string]$Cena = 'visual',
    [int]$Rolagem = 0,
    [string]$Sufixo = '',
    [switch]$Release
)
$ErrorActionPreference = 'Stop'
$projetoRxl = Split-Path $PSScriptRoot -Parent
$raizRxl = Join-Path $projetoRxl 'target/revisao-visual'
$capturasRxl = Join-Path $projetoRxl 'docs/capturas'
New-Item -ItemType Directory -Force (Join-Path $raizRxl 'config'), (Join-Path $raizRxl 'dados'), $capturasRxl | Out-Null
$utf8Rxl = [Text.UTF8Encoding]::new($false)
$configRxl = [IO.File]::ReadAllText((Join-Path $projetoRxl 'config/launcher.exemplo.toml')).Replace('verificar_ao_abrir = true', 'verificar_ao_abrir = false')
[IO.File]::WriteAllText((Join-Path $raizRxl 'config/launcher.toml'), $configRxl, $utf8Rxl)
# Dados sintéticos; não lê preferências, logs, saves nem credenciais da instalação real.
[IO.File]::WriteAllText((Join-Path $raizRxl 'dados/privacidade.json'), '{"consentimento":1,"consultas_automaticas":false,"reduzir_movimento":true}', $utf8Rxl)
$nomeRxl = "depois-$Aba-$Tamanho-$Cena$Sufixo"
$env:RXL_RAIZ = $raizRxl
$env:RXL_DEMO = $Cena
$env:RXL_ABA = $Aba
$env:RXL_TAMANHO = $Tamanho
$env:RXL_ROLAGEM = [string]$Rolagem
$env:RXL_CAPTURA = Join-Path $capturasRxl "$nomeRxl.bmp"
$perfilRxl = if ($Release) { 'release' } else { 'debug' }
$processoRxl = Start-Process -FilePath (Join-Path $projetoRxl "target/$perfilRxl/RuntimeXbox.exe") -WindowStyle Hidden -PassThru
try {
    if (-not $processoRxl.WaitForExit(25000)) { throw 'A captura não terminou em 25 segundos.' }
    if (-not (Test-Path -LiteralPath $env:RXL_CAPTURA)) { throw 'O framebuffer não foi capturado.' }
    Add-Type -AssemblyName System.Drawing
    $imagemRxl = [Drawing.Image]::FromFile($env:RXL_CAPTURA)
    try {
        $realRxl = "$($imagemRxl.Width)x$($imagemRxl.Height)"
        if ($realRxl -ne $Tamanho) { throw "Tamanho real $realRxl; esperado $Tamanho." }
        $imagemRxl.Save((Join-Path $capturasRxl "$nomeRxl.png"), [Drawing.Imaging.ImageFormat]::Png)
    } finally { $imagemRxl.Dispose() }
    Write-Output "$nomeRxl.png"
} finally {
    if (-not $processoRxl.HasExited) { Stop-Process -Id $processoRxl.Id }
    'RXL_RAIZ','RXL_DEMO','RXL_ABA','RXL_TAMANHO','RXL_ROLAGEM','RXL_CAPTURA' | ForEach-Object { Remove-Item -LiteralPath "Env:$_" -ErrorAction SilentlyContinue }
}

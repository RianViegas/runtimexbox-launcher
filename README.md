# RuntimeXbox launcher

Launcher pessoal dos ports de GTA VI (RuntimeXbox). Ele substitui o antigo `Painel.ps1`.

## Instalar num PC novo

Cole no PowerShell (sem admin):

```powershell
irm https://raw.githubusercontent.com/RianViegas/runtimexbox-launcher/main/instalar.ps1 | iex
```

Ele baixa o `RuntimeXbox.exe` do [último release](https://github.com/RianViegas/runtimexbox-launcher/releases/latest), confere o sha256, instala em `%LOCALAPPDATA%\RuntimeXbox`, cria os atalhos na Área de Trabalho e no Iniciar e abre o launcher. O launcher instala o resto (Git, Rust, Build Tools, ports).

Com um ícone seu para os atalhos (o exe publicado usa um ícone neutro):

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/RianViegas/runtimexbox-launcher/main/instalar.ps1))) -Icone C:\caminho\icone.ico
```

Manual: baixe `RuntimeXbox.exe` e `RuntimeXbox.exe.sha256` na página de [Releases](https://github.com/RianViegas/runtimexbox-launcher/releases), confira com `Get-FileHash RuntimeXbox.exe`, ponha o exe em `%LOCALAPPDATA%\RuntimeXbox\launcher\`, crie a pasta `%LOCALAPPDATA%\RuntimeXbox\config` e abra o exe.

O exe do release é compilado pelo GitHub Actions a partir do código da tag (`.github/workflows/release.yml`), com atestado de origem: `gh attestation verify RuntimeXbox.exe --repo RianViegas/runtimexbox-launcher`.

É um executável único em Rust com interface egui. Ao abrir, ele faz o seguinte:

1. **Confere as dependências** e instala o que faltar por fontes oficiais. O UAC só aparece quando é preciso:
   - Git, rustup e VS Build Tools (C++ e Windows SDK) via winget;
   - toolchain 1.98.1;
   - DXC, da Microsoft;
   - PresentMon, da Intel.
2. **Se atualiza** a partir deste repositório. Ele compila o próprio código-fonte e troca o exe, guardando backup da versão anterior.
3. **Atualiza cada port** da lista confiável. Baixa o **código-fonte** do repositório original, aplica os patches locais, roda `cargo build --release --locked` e instala.
   - Antes de instalar, guarda backup da versão anterior.
   - Se a compilação falhar, a versão anterior continua instalada e o commit é marcado como falho.
   - Nunca usa binário pronto nem release.
4. **Jogar**:
   - sempre em tela cheia (`borderless` exato);
   - esconde o cursor enquanto se joga no controle e o devolve quando o mouse mexe;
   - mantém a tela acordada;
   - faz backup e sincroniza os saves;
   - mede o fps com o PresentMon e grava em `dados\fps\historico.csv`.

> Depois de cada build nova o jogo aquece ~84 mil pipelines na primeira abertura. Isso é normal.

## Co-op (opcional, desligado por padrão)

Aba **Co-op**: até 4 amigos no mesmo mapa, cada um no próprio modo história.

- **LDR Menu**: o botão *Preparar o LDR Menu* baixa só as pastas `mods/zrox` e `mods/rafa-loader` do
  [Launcher do Rafa](https://github.com/RParagon/Launcher-do-rafa) no commit fixo `c1b0c15`, o Haxe 4.3.7
  oficial (sha256 conferido) e compila tudo do código-fonte em `fontes\ldr-menu` (menu.gfx incluído).
  Nada pronto de terceiros é baixado. Liga/desliga por port; desligado, o carregador sai da pasta do jogo.
- **Sala**: um cria a sala e manda o convite `RX1-...`; os outros colam em *Entrar*. Ligação direta UDP
  (porta 47810, ChaCha20-Poly1305 com a chave do convite), sem servidor: use a mesma VPN
  (ZeroTier, Radmin, Tailscale) ou libere a porta no roteador do anfitrião.
- **No jogo**: F4 (controle: RB + seta para a esquerda) > Co-op.
- **Privacidade**: os PCs veem o IP um do outro; o convite leva os IPs do anfitrião.

Créditos: a ponte com o jogo segue o protocolo do Launcher do Rafa (MIT), reescrita em Rust. O LDR Menu e o
Z-ROX são GPL-3.0: compilados no seu PC a partir do código original e não redistribuídos por este repositório.

## Estrutura no PC

```
%USERPROFILE%\RuntimeXbox\
  launcher\RuntimeXbox.exe   (+ icone.ico)
  config\launcher.toml       configuração (criada do exemplo na 1ª execução)
  config\jogo-exe.txt        caminho do game_scarlett_master.exe
  config\patches\*.patch     patches locais
  fontes\<port>\             código-fonte de cada port
  larp\bin, ports\<id>\bin   instalação
  dados\                     log, estado, backups, runtimes oficiais, fps
```

## Perfis de hardware e pré-carga de shaders

Em **Configurações do jogo**, o perfil de hardware aplica os ajustes de uma vez:

| Perfil | Hardware | Ajustes |
|---|---|---|
| PC Rian | RTX 5060 Ti 16 GB, Xeon E5-2680 v4, 32 GB | Series X, 1440p, DLSS equilibrado, 100 fps, 8 threads de pré-carga, 1024 MB de blobs |
| PC Henrik | RTX 3050 8 GB, Ryzen 5 5500 | Series S, 1080p, DLSS desempenho, 60 fps, 4 threads de pré-carga, 256 MB de blobs |

- Os dois perfis deixam a geração de quadros desligada.
- Na primeira abertura, o launcher lê a placa de vídeo e escolhe o perfil. RTX 3050 escolhe PC Henrik; RTX 5060 ou placa de 12 GB ou mais escolhe PC Rian.
- Se você mudar um ajuste à mão, o perfil passa a ser **Personalizado**.

A caixa **Pré-carregar shaders e pipelines** fica na tela Jogar e em Configurações do jogo. Ela liga o `LARP_QUAD_PREWARM`, que aquece também as variantes de shader ainda não usadas. O `LARP_PRELOAD` fica sempre desligado, porque com ele ligado o larp só compila e fecha o jogo.

## Aba Ports (catálogo do PortWatch)

Lista os ports do [PortWatch](https://portwatch-vi.xyz/) com os mesmos números do site (`data/community.json`): nota, etapas (exe rodando, primeiro frame, menu, no mundo, jogável) em %, fps médio e por GPU, fidelidade gráfica, memória, testadores e quedas por hora. Filtros por GPU (NVIDIA, AMD, Intel), RT e busca. Sem rede, usa a cópia em `dados\portwatch.json`.

**Incluir** (no cartão ou colando o endereço git) só acrescenta um `[[port]]` ao `launcher.toml`, **desativado**, com o modelo do port principal: nada é baixado nem compilado. Antes de **Ativar**, confira `build` e `exe` no código do projeto.

## Ports confiáveis

A lista fica em [`config/launcher.exemplo.toml`](config/launcher.exemplo.toml). Só entram ports com repositório original:

| id | repositório | observação |
|---|---|---|
| larp | `larpcity/larp` (antigo `gamingwithhomie/larp`) | principal; patch `larp-painel2.patch` |
| larp-amd | `iceboerg00/larp-amd` | FSR/XeSS |
| minixs | `Androtim/MiniXS` | `MiniXS play ...` |

O launcher recusa uma pasta de fonte cujo `origin` não seja o repositório listado. A única exceção são os nomes antigos em `repos_antigos`: nesse caso ele corrige o `origin`.

Campos por port:
- `repo`, `ramo`, `fonte`, `instalacao`, `dados`;
- `build` (args do cargo), `exe`, `copiar` (pastas de `target\release`);
- `patches`, `runtimes`, `args`, `processos`, `env`, `[port.saves]`.

Placeholders aceitos: `{raiz}`, `{bin}`, `{dados}`, `{jogo}`, `{jogo_dir}` e `%VAR%`.

### Runtimes (DLLs que não estão no código dos ports)

Baixados só da fonte oficial. A assinatura Authenticode de cada um é conferida.

| id | fonte | assinatura |
|---|---|---|
| agility | NuGet `Microsoft.Direct3D.D3D12` 1.620.2 | Microsoft |
| dlss | `github.com/NVIDIA/DLSS` | NVIDIA |
| fsr | `github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK` | Advanced Micro Devices |
| xess | `github.com/intel/xess` v3.0.2 | Intel |

## Ícone

O ícone é o logo do GTA VI, marca de terceiros, e por isso **não vai para o repositório**. Para gerar:

1. Coloque a imagem de origem em `recursos\icone-origem.jpg`.
2. Rode:
   ```powershell
   .\ferramentas\gerar-icone.ps1 -Origem recursos\icone-origem.jpg -Destino recursos\icone.ico
   ```
   O ícone sai com tamanhos 16/32/48/256 e fundo branco removido.

O `build.rs` embute `recursos\icone.ico` (ou o arquivo em `RXL_ICONE`) no exe. Sem o arquivo, compila sem ícone.

Na autoatualização, o launcher usa `<raiz>\launcher\icone.ico`.

## Token do GitHub (opcional)

O repositório é público: a autoatualização baixa o código-fonte e compila **sem token**.
O token só serve para ganhar limite de requisições no GitHub; sem ele nada muda.

Se quiser um: GitHub → Settings → Developer settings → **Fine-grained tokens**, só o repositório `runtimexbox-launcher`, **Contents: Read-only**, validade de 90 dias. Salve em **Manutenção → Token do GitHub → Salvar → Testar**.

O token fica no Gerenciador de Credenciais do Windows (`RuntimeXbox-Launcher/github`). Ele vai só no cabeçalho Authorization das chamadas ao GitHub e nunca aparece em arquivo nem em log.

## Linha de comando

```
RuntimeXbox.exe                 interface
RuntimeXbox.exe --verificar     dependências + autoatualização + ports
RuntimeXbox.exe --simular       mostra o que faria, sem instalar nem baixar
RuntimeXbox.exe --recompilar ID força a recompilação de um port
RuntimeXbox.exe --jogar [ID]    abre o jogo direto
RuntimeXbox.exe --atalhos       cria os atalhos (área de trabalho e menu Iniciar)
RuntimeXbox.exe --token         lê o token da entrada padrão e guarda no cofre
```

Variáveis de ambiente:
- `RXL_RAIZ` troca a pasta raiz.
- `RXL_FINGIR_AUSENTE=*` (ou uma lista como `git,rustup,vs,dxc`) finge que as dependências faltam. Junto com `--simular`, valida o bootstrap de um Windows novo sem instalar nada.

## Compilar

```powershell
cargo build --release   # toolchain 1.98.1 via rust-toolchain.toml
cargo test
```

## Migrar do Painel.ps1

```powershell
.\ferramentas\migrar-painel.ps1 -Origem <pasta com RuntimeXbox.exe, icone.ico e patches\>
```

O script guarda backup de `Painel.ps1`, dos scripts e dos atalhos antigos em `dados\backup-painel-<data>`. Depois copia o launcher e troca o `Painel.ps1` por um stub que abre o exe. Por fim recria os atalhos. Nada é apagado.

# RuntimeXbox launcher

Launcher pessoal dos ports de GTA VI (RuntimeXbox). Ele substitui o antigo `Painel.ps1`.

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

## Compartilhar com outro PC

A tela **Compartilhar com outro PC** (card no fim da lista de ports) leva a pasta do jogo (~210 GB) para outro PC pela internet, com Syncthing. O tutorial está na própria tela.

| Botão | O que faz |
|---|---|
| Baixar Syncthing 2.2.0 | Baixa o zip fixado do release oficial `syncthing/syncthing`, confere o sha256 com o `sha256sum.txt.asc` do mesmo release e extrai em `ferramentas\syncthing`. Mostra a versão e o resultado da conferência. |
| Compartilhar este PC | Instala o Syncthing se faltar (winget; sem winget, o release oficial). Liga o início com o Windows (tarefa `RuntimeXbox-Syncthing` ou a chave Run do usuário). Compartilha a pasta como `sendonly` (id `gta6-jogo`). Mostra o ID grande, com Copiar e QR code. |
| Conectar a outro PC | Adiciona o ID colado e libera a pasta para ele. |
| Receber de outro PC | Lado do PC novo. Instala o Syncthing, confere se há pelo menos ~215 GB livres e cria a pasta como `receiveonly` no caminho escolhido. Se o tamanho real passar do espaço livre, a cópia é pausada. |

O progresso (%, GB e velocidade) vem da API REST local (`127.0.0.1:8384`), com a chave lida do `config.xml` do Syncthing. A chave nunca vai para log. Quando a cópia termina, o launcher grava `config\jogo-exe.txt` sozinho.

Num PC zerado, basta copiar o `RuntimeXbox.exe` para ele, receber o jogo por essa tela e deixar o launcher compilar os ports.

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

## Token do GitHub (autoatualização)

O repositório é privado, então a autoatualização precisa de um token **só-leitura**. Sem token, ela é pulada e o resto funciona.

1. GitHub → Settings → Developer settings → **Fine-grained tokens** → Generate new token.
2. Preencha:
   - Repository access: *Only select repositories* → `runtimexbox-launcher`.
   - Permissions: **Contents: Read-only**. Nada mais.
3. No launcher, use o botão **Token do GitHub** → colar → Guardar. Outra opção:
   ```powershell
   Get-Clipboard | & "$env:USERPROFILE\RuntimeXbox\launcher\RuntimeXbox.exe" --token
   ```

O token fica no Gerenciador de Credenciais do Windows (`RuntimeXbox/github-token`). Ele vai para o git por variável de ambiente e nunca aparece em arquivo nem em log.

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

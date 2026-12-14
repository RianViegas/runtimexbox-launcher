# Revisão do RuntimeXbox — 13/12/2026

## Diagnóstico antes da implementação

- Branco no botão rosa não chega a 4,5:1. Transparência dos cartões faz o contraste depender da cena.
- Margens de 6, 10, 14, 26 e 28 pontos competem com a escala de 8; textos auxiliares chegam a 11 pontos.
- Abas usam a largura global das pílulas de configuração, escondendo destinos em uma faixa horizontal.
- Biblioteca muda o tamanho do cartão selecionado. Configurações empilham quantidades diferentes de grupos por coluna, desalinhando linhas.
- Rótulos de presets extensos são truncados; detalhes técnicos ocupam a interface sem ajudar a escolher.
- Repaint ocorre permanentemente a 20 Hz; falta reduzir movimento, transição de aba e progresso de compilação.
- Salvar não apresenta conflitos; não há revisão de diagnóstico, primeiro uso nem navegação do launcher por controle.

## Decisões e especificação

Manter a cena original e a identidade roxa/rosa/dourada. Usar cartões opacos para leitura previsível, cena visível nas margens, grade central de até 1600 pontos. Prioridade: título, ação Jogar, estado, biblioteca; configurações em linhas uniformes com 3/2/1 colunas.

| Papel | Hex | Uso |
|---|---|---|
| Fundo | #0E0620 | Cena e texto do botão primário |
| Superfície | #1B1030 | Cartões |
| Elevado | #281A40 | Campos e grupos |
| Linha | #79658F | Contorno dos controles |
| Texto | #F4ECF7 | Conteúdo |
| Secundário | #C5B4D6 | Rótulos e ajuda |
| Primária | #FF4F88 | Ação principal e seleção |
| Seleção | #48203E | Fundo das pílulas ativas |
| Aviso | #FFD166 | Atenção, com texto explicativo |
| Erro | #FF9A9A | Conflitos, com texto explicativo |
| Sucesso | #7CE09A | Confirmação, com texto explicativo |

Contrastes calculados por luminância sRGB/WCAG, documentados na validação ao fim. Texto normal exige 4,5:1; foco e contornos exigem 3:1. Cor nunca é o único indicador: seleção tem marca e mensagens têm descrição.

Espaços: 4/8/16/24; raios 8/16; corpo 16, auxiliar 13, seção 20, título 28, destaque 40. Botões 44 de altura, pílulas 40, alvos focados com anel dourado de 2 pontos. Configurações: uma grade de blocos por linha, largura de coluna uniforme e altura igual dentro da linha. Presets curtos, explicação em texto abaixo.

Animações: brilho de hover a 1 Hz, entrada/saída de 160 ms, troca de aba de 180 ms, elevação visual sem mover o alvo de clique; progresso indeterminado durante compilação, sem porcentagem inventada. Reduzir movimento congela a cena e elimina pulsos/transições. Repaint solicitado por animação visível, entrada ou atualização assíncrona.

## Validação, diagnóstico e consentimento

Conflitos impeditivos: frame gen sem DLSS; Series S com saída diferente de 1080p; modos fora dos valores aceitos. Avisos heurísticos: RT na RTX 3050, orçamento de VRAM (1080p: 6 GB, 1440p: 8 GB, 4K: 12 GB), GPU incompatível com frame gen e Streamline ausente. GPU desconhecida não é inventada; estimativas não prometem desempenho. Correções são explícitas, não silenciosas.

Diagnóstico: versão, port, ajustes tipados, GPU e trecho limitado do último log. Revisão editável seguida de prévia final sanitizada; só depois do consentimento há POST ao repositório fixo RianViegas/runtimexbox-launcher. Token somente do Cofre; falhas de rede nunca imprimem resposta, token ou corpo. Nenhum envio automático. A filtragem conservadora pode remover detalhes úteis; o usuário vê exatamente o texto enviado.

Primeiro uso bloqueia a rede automática até a escolha. Preferências em dados/privacidade.json: telemetria inexistente/desligada, consultas automáticas opcionais, reduzir movimento e consentimentos de rede separados. Co-op expõe IPs, nome e estado da partida a participantes; convite contém endereços e chave. Streaming expõe imagem, áudio e comandos ao PC pareado. Revogar co-op encerra a sala; serviços externos de streaming continuam sob controle dos seus próprios aplicativos.

## Controle

Usar `windows-sys` 0.101 já presente (Microsoft, MIT/Apache-2.0), habilitando apenas XboxController. Binding de XInputGetState e structs revisados no fonte local de crates.io; não há código de download, driver novo ou binário de terceiros. Evita nova dependência e funciona offline. Limitação: controles XInput; DualSense/DualShock nativos requerem suporte futuro ou mapeamento XInput existente.

Mapa planejado: D-pad/analógico navegam; A confirma; B fecha modal/volta; LB/RB mudam de aba; Start joga apenas sem modal e quando disponível. Edição de campos e rolagem têm atalhos complementares documentados na interface. Repetição com atraso e zona morta; ações destrutivas não repetem por botão segurado; entrada é ignorada com janela sem foco.

## Referências e restrições

Tentativas somente de leitura: https://github.com/RParagon/Launcher-do-rafa (README acessível), árvore/src/ui.rs/Cargo.toml pelo GitHub e raw, https://portwatch-vi.xyz/mods/ e API pública do GitHub. Fonte e lista de Mods indisponíveis: ferramenta web retornou Internal Error, HTTPS local falhou no recebimento. Não foi possível comparar implementações ou identificar de forma confiável os outros launchers; nenhuma afirmação de revisão de código externo. Ideias do README do Rafa: ação Jogar por port, estado de instalação e presets próximos das opções; adotadas porque reduzem a distância entre escolha e ação. Não copiar implementação nem baixar binários.

Sem versão nova, commit, tag, push, release, acesso remoto ou jogo executado. Raiz de teste dentro de target, sem saves reais. Baseline: 34 testes aprovados; aviso preexistente `linker_messages` ao gerar .lib/.exp.

## Tela inicial no estilo launcher de loja (v1.10.0)

Referência pedida pelo Rian: TanTanTanS/larp-launcher (só as capturas do README; nenhum código ou arte copiados).

- Fundo em tela cheia: a cena animada original ou uma imagem do próprio usuário (Configurações › Imagem de fundo…, copiada para `dados\fundo.jpg|png`, nunca para o repositório). Degradês escuros só atrás do texto: topo, base e lateral esquerda.
- Topo: selo RX + "Runtime Xbox" e as estrelas; à direita, Atualizações e Configurações como botões discretos.
- Base esquerda: Jogar 420x76 rosa com texto branco 30 pt (3,5:1, AA para texto grande) e halo pulsando a 1 Hz; ao lado, Configurar jogo (⚙) e Recompilar (⟳). Acima: estado do port, última partida e seletor de port quando há mais de um ativo.
- Base direita: "Este PC" com placa de vídeo, processador, memória, memória de vídeo e Windows (registro e GlobalMemoryStatusEx, só leitura local).
- Todas as outras abas abrem numa gaveta à direita (62% da largura, 760–1240 pontos; tela cheia abaixo de 1100), com título grande, abas sublinhadas e Fechar. Entra em 180 ms; B no controle e Esc fecham.
- Linhas do bloco de baixo para cima nascem com a altura final para não invadir o rodapé.
## Personalização por pasta (v1.11.0)

- `personalizar\icone`: um .png ou .ico vira o ícone ao lado de Runtime Xbox, da janela, da barra de tarefas, dos atalhos e do exe recompilado (convertido para `dados\icone-personalizado.ico`). Sem arquivo, volta o selo RX.
- `personalizar\fundo`: um .png, .jpg ou .ico vira o fundo padrão. Sem arquivo, volta a cena animada. O antigo `dados\fundo.*` é movido para lá.
- O launcher confere as pastas a cada 2 s; trocar o arquivo não exige reabrir.


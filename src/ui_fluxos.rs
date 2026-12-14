//! Fluxos de consentimento, diagnóstico e acessibilidade do launcher.
use super::*;
use crate::controle::{Acao, tecla};
use crate::privacidade::VERSAO_CONSENTIMENTO;
use std::sync::atomic::Ordering;

#[derive(Default)]
pub(super) struct DiagnosticoUi {
    pub aberto: bool,
    titulo: String,
    corpo: String,
    revisado: Option<crate::diagnostico::Revisado>,
    consentiu: bool,
    enviando: bool,
    enviado: bool,
    resultado: Arc<Mutex<Option<Result<String, String>>>>,
}

#[derive(Default)]
pub(super) struct Teclado {
    pub campo_texto: bool,
    aberto: bool,
    alvo: Option<egui::Id>,
    selecao: usize,
    maiusculas: bool,
    eventos: Vec<egui::Event>,
}

const TECLAS: &str = "1234567890qwertyuiopasdfghjklçzxcvbnm.,@:/\\-_+=!?()[]{};#%&*'\" ";

impl Teclado {
    fn escolher(&mut self) {
        if let Some(c) = TECLAS.chars().nth(self.selecao) {
            self.eventos.push(egui::Event::Text(if self.maiusculas { c.to_uppercase().collect() } else { c.to_string() }));
        }
    }
    pub fn mostrar(&mut self, ctx: &egui::Context) {
        if !self.aberto {
            return;
        }
        egui::Area::new(egui::Id::unique("teclado-controle")).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -24.0]).show(ctx, |ui| {
            quadro(16.0).show(ui, |ui| {
                ui.label(semi("Teclado · A digita · X apaga · Y maiúsculas · B conclui", 16.0));
                egui::Grid::new("teclas").spacing([4.0, 4.0]).show(ui, |ui| {
                    for (i, c) in TECLAS.chars().enumerate() {
                        let texto = if c == ' ' {
                            "␣".into()
                        } else if self.maiusculas {
                            c.to_uppercase().collect()
                        } else {
                            c.to_string()
                        };
                        let b = egui::Button::new(texto)
                            .fill(if self.selecao == i { ACENTO_FUNDO } else { ELEVADO })
                            .stroke(Stroke::new(if self.selecao == i { 2.0 } else { 1.0 }, if self.selecao == i { OURO } else { LINHA }));
                        if ui.add_sized([44.0, 40.0], b).clicked() {
                            self.selecao = i;
                            self.escolher();
                        }
                        if i % 10 == 9 {
                            ui.end_row();
                        }
                    }
                });
                if ui.button("Concluir entrada").clicked() {
                    self.aberto = false;
                }
            });
        });
    }
}

impl App {
    pub(super) fn iniciar_servicos(&mut self, ctx: &egui::Context) {
        if self.controle.is_none() {
            self.controle = Some(crate::controle::Controle::novo(ctx.clone()));
        }
        if self.servicos_iniciados || !self.privacidade.aceita() {
            return;
        }
        self.servicos_iniciados = true;
        if std::env::var_os("RXL_DEMO").is_some() {
            return;
        }
        if self.privacidade.consultas_automaticas {
            let (mut c, r, pp, aviso, ctx) = (self.cfg.clone(), self.raiz.clone(), self.p.clone(), self.escolha_jogo.clone(), ctx.clone());
            std::thread::spawn(move || {
                if let Some(m) = crate::catalogo::seguir_top1(&r, &c) {
                    if let Ok(novo) = crate::config::carregar(&r) {
                        c = novo;
                    }
                    *aviso.lock().unwrap() = Some(m);
                }
                if c.verificar_ao_abrir {
                    crate::ao_abrir(&c, &r, &pp);
                }
                ctx.request_repaint();
            });
        }
        let (c, a, ctx) = (self.cfg.clone(), self.jogo_aberto.clone(), ctx.clone());
        std::thread::spawn(move || {
            loop {
                let aberto = crate::jogo_aberto_algum(&c);
                if a.swap(aberto, Ordering::Relaxed) != aberto {
                    ctx.request_repaint();
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }

    pub(super) fn entrada_controle(&mut self, ctx: &egui::Context, entrada: &mut egui::RawInput) {
        let Some(controle) = &self.controle else { return };
        let acoes = controle.ler(entrada.focused);
        if !entrada.focused {
            self.teclado.aberto = false;
            self.teclado.eventos.clear();
            self.controle_editar = false;
            return;
        }
        if !self.teclado.eventos.is_empty() {
            if let Some(id) = self.teclado.alvo {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            entrada.events.append(&mut self.teclado.eventos);
        }
        for a in acoes {
            if self.teclado.aberto {
                let n = TECLAS.chars().count();
                match a {
                    Acao::Cima => self.teclado.selecao = (self.teclado.selecao + n - 10) % n,
                    Acao::Baixo => self.teclado.selecao = (self.teclado.selecao + 10) % n,
                    Acao::Esquerda => self.teclado.selecao = (self.teclado.selecao + n - 1) % n,
                    Acao::Direita => self.teclado.selecao = (self.teclado.selecao + 1) % n,
                    Acao::Confirmar => self.teclado.escolher(),
                    Acao::Editar => tecla(&mut self.teclado.eventos, egui::Key::Backspace, false),
                    Acao::Teclado => self.teclado.maiusculas = !self.teclado.maiusculas,
                    Acao::Voltar | Acao::Jogar => {
                        self.teclado.aberto = false;
                        if let Some(id) = self.teclado.alvo {
                            ctx.memory_mut(|m| m.request_focus(id));
                        }
                    }
                    _ => {}
                }
                ctx.request_repaint();
                continue;
            }
            match a {
                Acao::Cima | Acao::Baixo | Acao::Esquerda | Acao::Direita => {
                    if self.controle_editar {
                        let k = match a {
                            Acao::Cima => egui::Key::ArrowUp,
                            Acao::Baixo => egui::Key::ArrowDown,
                            Acao::Esquerda => egui::Key::ArrowLeft,
                            _ => egui::Key::ArrowRight,
                        };
                        tecla(&mut entrada.events, k, false);
                    } else {
                        tecla(&mut entrada.events, egui::Key::Tab, matches!(a, Acao::Cima | Acao::Esquerda));
                    }
                }
                Acao::Confirmar => tecla(&mut entrada.events, egui::Key::Enter, false),
                Acao::Editar => self.controle_editar = !self.controle_editar,
                Acao::Teclado => {
                    if self.teclado.campo_texto {
                        self.teclado.alvo = ctx.memory(|m| m.focused());
                        self.teclado.aberto = self.teclado.alvo.is_some();
                    } else {
                        self.aviso = "Selecione um campo de texto para abrir o teclado com Y.".into();
                    }
                }
                Acao::RolarCima | Acao::RolarBaixo => {
                    let pos = ctx.content_rect().center();
                    entrada.events.push(egui::Event::PointerMoved(pos));
                    entrada.events.push(egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: vec2(0.0, if a == Acao::RolarCima { 120.0 } else { -120.0 }),
                        phase: egui::TouchPhase::Move,
                        source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::NONE,
                    });
                }
                _ => self.eventos_controle.push(a),
            }
        }
    }

    pub(super) fn acoes_controle(&mut self, ctx: &egui::Context) {
        // Escape tem o mesmo comportamento de B. Não confirma nem dispara Jogar em modais.
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.eventos_controle.push(Acao::Voltar);
        }
        for a in std::mem::take(&mut self.eventos_controle) {
            let modal = self.privacidade_aberta || self.diagnostico.aberto || self.janela_aberta;
            match a {
                Acao::Voltar => {
                    if self.controle_editar {
                        self.controle_editar = false;
                    } else if self.teclado.aberto {
                        self.teclado.aberto = false;
                    } else if self.diagnostico.aberto && !self.diagnostico.enviando {
                        self.diagnostico.aberto = false;
                    } else if self.privacidade_aberta && self.privacidade.aceita() {
                        self.privacidade = crate::privacidade::Preferencias::carregar(&self.raiz);
                        self.privacidade_aberta = false;
                    } else if self.janela_aberta {
                        self.janela_aberta = false;
                    } else if !modal {
                        self.aba = Aba::Jogar;
                    }
                }
                Acao::Anterior | Acao::Proxima if !modal => {
                    let abas = Self::abas();
                    let i = abas.iter().position(|(a, _)| *a == self.aba).unwrap_or(0);
                    self.aba = abas[(i + if a == Acao::Proxima { 1 } else { abas.len() - 1 }) % abas.len()].0;
                }
                Acao::Jogar if !modal => {
                    if let Some(port) = self.cfg.port(&self.sel).cloned() {
                        self.pedir_save = Some(port);
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn abrir_diagnostico(&mut self) {
        self.diagnostico = DiagnosticoUi {
            aberto: true,
            titulo: "Diagnóstico RuntimeXbox".into(),
            corpo: crate::diagnostico::montar(self.cfg.port(&self.sel), &self.raiz, &self.gpu),
            ..Default::default()
        };
    }

    pub(super) fn janelas_privacidade_diagnostico(&mut self, ctx: &egui::Context) {
        if self.privacidade_aberta {
            let primeiro = !self.privacidade.aceita();
            egui::Modal::new(egui::Id::unique("privacidade")).show(ctx, |ui| {
                ui.set_width(620.0_f32.min(ctx.content_rect().width() - 64.0));
                ui.label(semi(if primeiro { "Seu launcher, suas escolhas" } else { "Privacidade e acessibilidade" }, 28.0));
                egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 200.0).max(180.0)).show(ui, |ui| {
                    ui.label("Telemetria desligada: este launcher não tem coleta de uso. Logs e medições de FPS ficam neste PC.");
                    ui.label("Enviar diagnóstico cria uma issue pública no GitHub, associada à sua conta. Cada envio exige editar/revisar o conteúdo e consentir. Nenhum envio automático.");
                    ui.separator();
                    ui.checkbox(&mut self.privacidade.consultas_automaticas, "Consultar GitHub e PortWatch automaticamente ao abrir");
                    ui.label(RichText::new("Esses serviços recebem seu IP nas consultas. As atualizações seguem a opção escolhida em Manutenção. Desligado: use Verificar atualizações quando quiser.").color(SUAVE));
                    ui.checkbox(&mut self.privacidade.reduzir_movimento, "Reduzir movimento (fundo estático, sem pulsos)");
                    ui.separator();
                    ui.label(semi("Co-op", 20.0));
                    ui.label("Os participantes recebem seu IP, nome e estado da partida. O convite contém endereços e a chave de acesso. Quem tiver o convite pode entrar enquanto a sala estiver aberta. Não compartilhe publicamente.");
                    ui.checkbox(&mut self.privacidade.permitir_coop, "Entendi e permito criar ou entrar em salas neste PC");
                    ui.label(semi("Jogar remoto", 20.0));
                    ui.label("Sunshine transmite imagem e áudio ao PC pareado; Moonlight envia comandos e ambos conhecem os endereços de rede. O convidado pode controlar a sessão transmitida. Pareie somente PCs confiáveis. O launcher não abre portas do roteador.");
                    ui.checkbox(&mut self.privacidade.permitir_remoto, "Entendi e permito usar o streaming neste PC");
                    ui.label(RichText::new("Revogar co-op encerra a sala. Revogar streaming bloqueia os botões do launcher; encerre transmissões, remova pareamentos e ajuste serviços no Sunshine/Moonlight.").color(SUAVE));
                });
                ui.horizontal_wrapped(|ui| {
                    if botao_principal(ui, "Salvar escolhas", true).clicked() {
                        let mut prefs = self.privacidade.clone(); prefs.consentimento = VERSAO_CONSENTIMENTO;
                        match prefs.salvar(&self.raiz) {
                            Ok(()) => {
                                self.privacidade = prefs; self.privacidade_aberta = false;
                                if !self.privacidade.permitir_coop { self.sala = None; }
                                self.aviso = "Preferências salvas. Consultas automáticas valem na próxima abertura.".into();
                            }
                            Err(e) => self.aviso = e,
                        }
                    }
                    if botao(ui, if primeiro { "Sair" } else { "Cancelar" }, true) {
                        if primeiro { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                        else { self.privacidade = crate::privacidade::Preferencias::carregar(&self.raiz); self.privacidade_aberta = false; }
                    }
                });
                if !self.aviso.is_empty() { ui.label(&self.aviso); }
            });
        }
        if !self.diagnostico.aberto {
            return;
        }
        let d = &mut self.diagnostico;
        egui::Modal::new(egui::Id::unique("diagnostico")).show(ctx, |ui| {
            ui.set_width(720.0_f32.min(ctx.content_rect().width() - 64.0));
            ui.label(semi(if d.revisado.is_some() { "Confira o envio público" } else { "Enviar diagnóstico" }, 28.0));
            ui.label(format!("Destino: github.com/{}/issues · issue pública, vinculada à conta do token no Cofre.", crate::diagnostico::REPOSITORIO));
            ui.label(RichText::new("A filtragem remove padrões de caminhos, IPs e credenciais. Confira também nomes e informações pessoais: nenhum filtro identifica todo segredo escrito em texto livre.").color(OURO));
            let altura = (ctx.content_rect().height() - 360.0).max(120.0);
            if let Some(r) = &d.revisado {
                egui::ScrollArea::vertical().max_height(altura).show(ui, |ui| {
                    ui.label(semi(&r.titulo, 20.0));
                    ui.add(egui::Label::new(RichText::new(&r.corpo).monospace()).wrap());
                });
                ui.add_enabled(!d.enviando && !d.enviado, egui::Checkbox::new(&mut d.consentiu, "Li o conteúdo acima e autorizo publicar exatamente este título e relatório."));
            } else {
                ui.label("Título");
                ui.add(egui::TextEdit::singleline(&mut d.titulo).desired_width(f32::INFINITY).char_limit(120));
                egui::ScrollArea::vertical().max_height(altura).show(ui, |ui| {
                    ui.add(egui::TextEdit::multiline(&mut d.corpo).desired_width(f32::INFINITY).desired_rows(10).char_limit(24000));
                });
            }
            if let Some(resultado) = d.resultado.lock().unwrap().as_ref() {
                d.enviando = false;
                match resultado {
                    Ok(url) => { d.enviado = true; ui.label(RichText::new("Diagnóstico enviado.").color(SUCESSO)); if ui.button("Abrir issue criada").clicked() { abrir_url(url); } }
                    Err(e) => { ui.label(RichText::new(e).color(ERRO)); }
                }
            }
            ui.horizontal_wrapped(|ui| {
                if d.revisado.is_none() {
                    if botao_principal(ui, "Revisar envio", !d.titulo.trim().is_empty() && !d.corpo.trim().is_empty()).clicked() {
                        d.revisado = Some(crate::diagnostico::Revisado::novo(&d.titulo, &d.corpo)); d.consentiu = false;
                    }
                } else {
                    if botao_principal(ui, if d.enviando { "Enviando…" } else { "Publicar diagnóstico" }, d.consentiu && !d.enviando && !d.enviado && std::env::var_os("RXL_DEMO").is_none()).clicked() {
                        let r = d.revisado.clone().unwrap(); let saida = d.resultado.clone(); let ctx = ctx.clone();
                        *saida.lock().unwrap() = None; d.enviando = true;
                        std::thread::spawn(move || { let resultado = crate::diagnostico::enviar(&r); *saida.lock().unwrap() = Some(resultado); ctx.request_repaint(); });
                    }
                    if botao(ui, "Editar", !d.enviando && !d.enviado) { d.revisado = None; d.consentiu = false; }
                }
                if botao(ui, if d.enviado { "Fechar" } else { "Cancelar" }, !d.enviando) { d.aberto = false; d.corpo.clear(); d.revisado = None; }
            });
            if d.enviando { ui.spinner(); }
        });
    }
}

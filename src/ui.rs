//! Janela do launcher (egui).
use crate::config::{Config, Raiz};
use crate::{Compartilhado, autoatualiza, cofre, fps, jogar, ports, util};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::time::{Duration, Instant};

const ROSA: Color32 = Color32::from_rgb(255, 92, 160);
const LARANJA: Color32 = Color32::from_rgb(255, 170, 60);
const FUNDO: Color32 = Color32::from_rgb(12, 6, 24);
const CARTAO: Color32 = Color32::from_rgb(28, 14, 48);
const SUAVE: Color32 = Color32::from_rgb(185, 166, 201);
const TELA_COMPARTILHAR: &str = "__compartilhar";

struct App {
    cfg: Config,
    raiz: Raiz,
    p: Compartilhado,
    sel: String,
    token: String,
    mostrar_token: bool,
    historico: Vec<fps::Partida>,
    lido_hist: Instant,
    icone_ok: bool,
    aviso: String,
    compartilhar: crate::compartilhar::Tela,
}

pub fn abrir(cfg: Config, raiz: Raiz, p: Compartilhado) {
    let sel = if cfg.port(&cfg.port_padrao).is_some() {
        cfg.port_padrao.clone()
    } else {
        cfg.ativos().next().map(|x| x.id.clone()).unwrap_or_default()
    };
    for port in cfg.ativos() {
        p.lock().unwrap().status.insert(port.id.clone(), ports::descricao_instalada(&raiz, port));
    }
    if cfg.verificar_ao_abrir {
        let (c, r, pp) = (cfg.clone(), raiz.clone(), p.clone());
        std::thread::spawn(move || crate::verificar_tudo(&c, &r, &pp, None, false, false));
    }
    {
        let r = raiz.clone();
        std::thread::spawn(move || crate::syncthing::religar_se_configurado(&r));
    }
    let historico = fps::historico(&raiz);
    let compartilhar = crate::compartilhar::Tela::nova(raiz.clone(), cfg.jogo(&raiz));
    let app = App {
        cfg,
        raiz,
        p,
        sel,
        token: String::new(),
        mostrar_token: false,
        historico,
        lido_hist: Instant::now(),
        icone_ok: false,
        aviso: String::new(),
        compartilhar,
    };
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Runtime Xbox")
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Runtime Xbox",
        opcoes,
        Box::new(|cc| {
            let mut v = egui::Visuals::dark();
            v.panel_fill = FUNDO;
            v.window_fill = CARTAO;
            v.selection.bg_fill = ROSA.gamma_multiply(0.6);
            v.widgets.hovered.weak_bg_fill = Color32::from_rgb(70, 30, 90);
            v.widgets.inactive.weak_bg_fill = Color32::from_rgb(45, 22, 70);
            cc.egui_ctx.set_visuals(v);
            Ok(Box::new(app))
        }),
    );
}

pub fn erro_fatal(msg: &str) {
    let m: Vec<u16> = format!("Runtime Xbox: {msg}").encode_utf16().chain([0]).collect();
    let t: Vec<u16> = "Runtime Xbox".encode_utf16().chain([0]).collect();
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), 0x10);
    }
}

/// Poe o icone embutido no exe na janela (barra de tarefas e Alt+Tab).
fn aplicar_icone() -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LoadImageW, SendMessageW, WM_SETICON,
    };
    let titulo: Vec<u16> = "Runtime Xbox".encode_utf16().chain([0]).collect();
    unsafe {
        let h = FindWindowW(std::ptr::null(), titulo.as_ptr());
        if h.is_null() {
            return false;
        }
        let m = GetModuleHandleW(std::ptr::null());
        let grande = LoadImageW(m, 1 as _, IMAGE_ICON, 256, 256, LR_DEFAULTSIZE);
        let pequeno = LoadImageW(m, 1 as _, IMAGE_ICON, 32, 32, 0);
        if !grande.is_null() {
            SendMessageW(h, WM_SETICON, ICON_BIG as usize, grande as isize);
        }
        if !pequeno.is_null() {
            SendMessageW(h, WM_SETICON, ICON_SMALL as usize, pequeno as isize);
        }
        true
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.icone_ok {
            self.icone_ok = aplicar_icone();
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        if self.lido_hist.elapsed() > Duration::from_secs(10) {
            self.historico = fps::historico(&self.raiz);
            self.lido_hist = Instant::now();
        }
        let (ocupado, jogando, novo, erro, status) = {
            let g = self.p.lock().unwrap();
            (g.ocupado.clone(), g.jogando.clone(), g.launcher_novo.clone(), g.erro.clone(), g.status.clone())
        };

        egui::Panel::top("topo").frame(egui::Frame::new().fill(FUNDO).inner_margin(14)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("RUNTIME XBOX").size(28.0).strong().color(ROSA));
                ui.label(RichText::new("ports de GTA VI, compilados do codigo-fonte").color(SUAVE));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("v{} · {}", env!("CARGO_PKG_VERSION"), autoatualiza::COMMIT)).color(SUAVE));
                });
            });
            if let Some(c) = &novo {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Launcher atualizado para {c}.")).color(LARANJA));
                    if ui.add_enabled(jogando.is_none(), egui::Button::new("Reiniciar agora")).clicked() {
                        reiniciar();
                    }
                });
            }
            if let Some(e) = &erro {
                ui.label(RichText::new(e).color(Color32::from_rgb(255, 120, 120)));
            }
        });

        egui::Panel::bottom("log").resizable(true).default_size(170.0).frame(egui::Frame::new().fill(CARTAO).inner_margin(8)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Registro").strong());
                if let Some(o) = &ocupado {
                    ui.spinner();
                    ui.label(RichText::new(o).color(LARANJA));
                }
            });
            egui::ScrollArea::vertical().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                for l in util::linhas_log() {
                    ui.label(RichText::new(l).monospace().size(12.0).color(SUAVE));
                }
            });
        });

        egui::Panel::left("ports").exact_size(330.0).frame(egui::Frame::new().fill(FUNDO).inner_margin(12)).show(ui, |ui| {
            ui.label(RichText::new("PORTS").strong().color(SUAVE));
            ui.add_space(6.0);
            for port in self.cfg.ativos() {
                let escolhido = self.sel == port.id;
                let fill = if escolhido { Color32::from_rgb(60, 24, 80) } else { CARTAO };
                let r = egui::Frame::new()
                    .fill(fill)
                    .corner_radius(8)
                    .stroke(egui::Stroke::new(1.0, if escolhido { ROSA } else { Color32::from_rgb(70, 40, 90) }))
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&port.nome).size(18.0).strong());
                        ui.label(RichText::new(port.repo.trim_start_matches("https://github.com/").trim_end_matches(".git")).size(12.0).color(SUAVE));
                        let st = status.get(&port.id).cloned().unwrap_or_default();
                        let cor = if st.starts_with("falhou") { Color32::from_rgb(255, 120, 120) } else if st.starts_with("ATUALIZADO") { LARANJA } else { SUAVE };
                        ui.label(RichText::new(st).size(12.0).color(cor));
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    self.sel = port.id.clone();
                }
                ui.add_space(6.0);
            }
            ui.add_space(10.0);
            let escolhido = self.sel == TELA_COMPARTILHAR;
            let r = egui::Frame::new()
                .fill(if escolhido { Color32::from_rgb(60, 24, 80) } else { CARTAO })
                .corner_radius(8)
                .stroke(egui::Stroke::new(1.0, if escolhido { LARANJA } else { Color32::from_rgb(70, 40, 90) }))
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Compartilhar com outro PC").size(16.0).strong().color(LARANJA));
                    ui.label(RichText::new("levar ou receber o jogo pela internet").size(12.0).color(SUAVE));
                })
                .response
                .interact(egui::Sense::click());
            if r.clicked() {
                self.sel = TELA_COMPARTILHAR.into();
            }
        });

        egui::CentralPanel::default().frame(egui::Frame::new().fill(FUNDO).inner_margin(16)).show(ui, |ui| {
            if self.sel == TELA_COMPARTILHAR {
                self.compartilhar.mostrar(ui);
                return;
            }
            self.compartilhar.ocultar();
            let Some(port) = self.cfg.port(&self.sel).cloned() else {
                ui.label("Nenhum port ativo na config.");
                return;
            };
            let construindo = ocupado.as_deref().is_some_and(|o| o.contains(&port.nome));
            ui.label(RichText::new(&port.nome).size(34.0).strong());
            ui.label(RichText::new(format!("Instalado: {}", ports::descricao_instalada(&self.raiz, &port))).color(SUAVE));
            ui.add_space(12.0);
            let pode = jogando.is_none() && !construindo && port.exe_instalado(&self.raiz).is_file();
            let botao = egui::Button::new(RichText::new(if jogando.is_some() { "JOGANDO..." } else { "JOGAR" }).size(30.0).strong().color(Color32::WHITE))
                .fill(ROSA)
                .corner_radius(10)
                .min_size(Vec2::new(280.0, 64.0));
            if ui.add_enabled(pode, botao).clicked() {
                self.jogar(&ctx, port.clone());
            }
            if construindo {
                ui.label(RichText::new("Compilando este port: o Jogar libera quando terminar.").color(LARANJA));
            }
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                let livre = ocupado.is_none() && jogando.is_none();
                if ui.add_enabled(livre, egui::Button::new("Verificar atualizacoes")).clicked() {
                    self.rodar(None, false);
                }
                if ui.add_enabled(livre, egui::Button::new("Recompilar este port")).clicked() {
                    self.rodar(Some(port.id.clone()), true);
                }
                if ui.button("Pasta do port").clicked() {
                    abrir_pasta(&port.bin(&self.raiz));
                }
                if ui.button("Configuracao").clicked() {
                    abrir_pasta(&self.raiz.config());
                }
                if ui.button("Token do GitHub").clicked() {
                    self.mostrar_token = !self.mostrar_token;
                }
                if ui.button("Criar atalhos").clicked() {
                    self.aviso = criar_atalhos().unwrap_or_else(|e| format!("atalhos: {e}"));
                }
            });
            if self.mostrar_token {
                ui.add_space(6.0);
                ui.label(RichText::new(format!(
                    "Token fine-grained SO-LEITURA (Contents: Read) do repositorio do launcher. Fica no Gerenciador de Credenciais ({}). {}",
                    cofre::ALVO,
                    if cofre::ler().is_some() { "Ja existe um guardado." } else { "Nenhum guardado ainda." }
                )).size(12.0).color(SUAVE));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.token).password(true).desired_width(360.0));
                    if ui.button("Guardar").clicked() {
                        self.aviso = match cofre::gravar(&self.token) {
                            Ok(()) => "Token guardado no Cofre do Windows.".into(),
                            Err(e) => e,
                        };
                        self.token.clear();
                        self.mostrar_token = false;
                    }
                    if ui.button("Apagar").clicked() {
                        cofre::apagar();
                        self.aviso = "Token removido do Cofre.".into();
                    }
                });
            }
            if !self.aviso.is_empty() {
                ui.label(RichText::new(&self.aviso).color(LARANJA));
            }
            ui.add_space(14.0);
            ui.label(RichText::new("DESEMPENHO (dados\\fps\\historico.csv)").strong().color(SUAVE));
            let meus: Vec<&fps::Partida> = self
                .historico
                .iter()
                .filter(|h| h.fork.eq_ignore_ascii_case(&port.id) || h.fork.eq_ignore_ascii_case(&port.nome))
                .collect();
            if meus.is_empty() {
                ui.label(RichText::new("Nenhuma partida medida ainda com este port.").color(SUAVE));
            } else {
                egui::Grid::new("fps").striped(true).spacing([18.0, 4.0]).show(ui, |ui| {
                    for c in ["data", "min", "fps medio", "1% low", "na tela", "obs"] {
                        ui.label(RichText::new(c).strong());
                    }
                    ui.end_row();
                    for h in meus.iter().rev().take(10) {
                        ui.label(&h.data);
                        ui.label(&h.minutos);
                        ui.label(RichText::new(&h.media).color(ROSA).strong());
                        ui.label(&h.low);
                        ui.label(&h.tela);
                        ui.label(RichText::new(&h.perfil).size(12.0).color(SUAVE));
                        ui.end_row();
                    }
                });
            }
        });
    }
}

impl App {
    fn rodar(&mut self, so: Option<String>, forcar: bool) {
        let (c, r, pp) = (self.cfg.clone(), self.raiz.clone(), self.p.clone());
        pp.lock().unwrap().erro = None;
        std::thread::spawn(move || crate::verificar_tudo(&c, &r, &pp, so.as_deref(), forcar, false));
    }

    fn jogar(&mut self, ctx: &egui::Context, port: crate::config::Port) {
        let (c, r, pp, ctx2) = (self.cfg.clone(), self.raiz.clone(), self.p.clone(), ctx.clone());
        pp.lock().unwrap().jogando = Some(port.id.clone());
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        std::thread::spawn(move || {
            let pm = pp.lock().unwrap().ferramentas.as_ref().and_then(|f| f.presentmon.clone());
            let pm = pm.or_else(|| {
                let p = r.0.join(r"ferramentas\PresentMon\PresentMon.exe");
                p.is_file().then_some(p)
            });
            if let Err(e) = jogar::jogar(&c, &port, &r, pm.as_deref()) {
                util::log(format!("jogar: {e}"));
                pp.lock().unwrap().erro = Some(e);
            }
            pp.lock().unwrap().jogando = None;
            ctx2.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx2.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx2.request_repaint();
        });
    }
}

fn abrir_pasta(p: &std::path::Path) {
    let _ = std::process::Command::new("explorer.exe").arg(p).spawn();
}

fn reiniciar() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
    std::process::exit(0);
}

/// Atalhos "Runtime Xbox" na area de trabalho e no menu Iniciar, com o icone embutido no exe.
pub fn criar_atalhos() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_s = exe.to_string_lossy().replace('\'', "''");
    let dir = exe.parent().unwrap().to_string_lossy().replace('\'', "''");
    let script = format!(
        "$sh = New-Object -ComObject WScript.Shell; $feitos = @(); \
         foreach ($pasta in @([Environment]::GetFolderPath('Desktop'), (Join-Path ([Environment]::GetFolderPath('Programs')) ''))) {{ \
           $l = $sh.CreateShortcut((Join-Path $pasta 'Runtime Xbox.lnk')); $l.TargetPath = '{exe_s}'; $l.WorkingDirectory = '{dir}'; \
           $l.IconLocation = '{exe_s},0'; $l.Description = 'Runtime Xbox - ports de GTA VI'; $l.Save(); $feitos += $l.FullName }}; \
         'atalhos: ' + ($feitos -join ' | ')"
    );
    let s = util::rodar(util::cmd("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]));
    if s.ok { Ok(s.texto.trim().to_string()) } else { Err(s.texto.trim().to_string()) }
}

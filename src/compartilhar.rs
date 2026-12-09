//! Tela "Compartilhar com outro PC": tutorial, compartilhar/conectar/receber e progresso da copia.
use crate::config::Raiz;
use crate::syncthing::{self as st, Info};
use crate::util;
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ROSA: Color32 = Color32::from_rgb(255, 92, 160);
const LARANJA: Color32 = Color32::from_rgb(255, 170, 60);
const SUAVE: Color32 = Color32::from_rgb(185, 166, 201);
const CARTAO: Color32 = Color32::from_rgb(28, 14, 48);
const VERDE: Color32 = Color32::from_rgb(120, 220, 150);

#[derive(Default)]
struct Comum {
    info: Info,
    ocupado: Option<String>,
    msg: String,
    erro: bool,
    visivel: bool,
}

pub struct Tela {
    raiz: Raiz,
    c: Arc<Mutex<Comum>>,
    id_outro: String,
    id_origem: String,
    caminho: String,
    qr: Option<(String, usize, Vec<bool>)>,
    iniciado: bool,
}

impl Tela {
    pub fn nova(raiz: Raiz, jogo: Option<PathBuf>) -> Tela {
        // Padrao para receber: a pasta acima da pasta do jogo (ex.: C:\Users\x\GTA), senao %USERPROFILE%\GTA.
        let caminho = jogo
            .and_then(|j| j.parent().and_then(|p| p.parent()).map(|p| p.to_path_buf()))
            .unwrap_or_else(|| util::home().join("GTA"));
        Tela {
            raiz,
            c: Arc::default(),
            id_outro: String::new(),
            id_origem: String::new(),
            caminho: caminho.display().to_string(),
            qr: None,
            iniciado: false,
        }
    }

    /// Leitura periodica do Syncthing enquanto a tela esta aberta.
    fn iniciar_leitura(&mut self) {
        if self.iniciado {
            return;
        }
        self.iniciado = true;
        let (c, raiz) = (self.c.clone(), self.raiz.clone());
        std::thread::spawn(move || {
            let mut ant = None;
            let mut apontado = false;
            loop {
                if c.lock().unwrap().visivel {
                    let i = st::ler(&raiz, &mut ant);
                    if !apontado && i.tipo == "receiveonly" && i.progresso.first().is_some_and(|p| p.total > 0 && p.feito >= p.total) {
                        apontado = true;
                        if let Some(e) = st::apontar_jogo(&raiz, std::path::Path::new(&i.caminho)) {
                            let mut g = c.lock().unwrap();
                            g.msg = format!("Jogo recebido. Caminho do jogo gravado: {}", e.display());
                            g.erro = false;
                        }
                    }
                    let mut g = c.lock().unwrap();
                    if !i.aviso.is_empty() {
                        g.msg = i.aviso.clone();
                        g.erro = true;
                    }
                    g.info = i;
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }

    fn tarefa(&self, rotulo: &str, f: impl FnOnce(&Raiz) -> Result<String, String> + Send + 'static) {
        let (c, raiz) = (self.c.clone(), self.raiz.clone());
        {
            let mut g = c.lock().unwrap();
            if g.ocupado.is_some() {
                return;
            }
            g.ocupado = Some(rotulo.to_string());
        }
        std::thread::spawn(move || {
            let r = f(&raiz);
            if let Err(e) = &r {
                util::log(format!("compartilhar: {e}"));
            }
            let mut g = c.lock().unwrap();
            g.ocupado = None;
            (g.msg, g.erro) = match r {
                Ok(m) => (m, false),
                Err(e) => (e, true),
            };
        });
    }

    /// ID deste PC no Syncthing (vazio se ainda nao configurado), para o tutorial da aba Como usar.
    pub fn meu_id(&mut self) -> String {
        self.iniciar_leitura();
        let mut g = self.c.lock().unwrap();
        g.visivel = true;
        g.info.meu_id.clone()
    }

    pub fn ocultar(&self) {
        self.c.lock().unwrap().visivel = false;
    }

    pub fn mostrar(&mut self, ui: &mut egui::Ui) {
        self.iniciar_leitura();
        let (info, ocupado, msg, erro) = {
            let mut g = self.c.lock().unwrap();
            g.visivel = true;
            (g.info.clone(), g.ocupado.clone(), g.msg.clone(), g.erro)
        };
        let livre = ocupado.is_none();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Compartilhar com outro PC").size(30.0).strong());
            ui.label(RichText::new("Leva a pasta do jogo para outro PC pela internet, direto e criptografado (Syncthing).").color(SUAVE));
            ui.add_space(8.0);

            egui::CollapsingHeader::new(RichText::new("Como levar o jogo para outro PC").strong().color(LARANJA))
                .default_open(info.tipo.is_empty())
                .show(ui, |ui| {
                    for (n, t) in [
                        ("1", "Neste PC (o que tem o jogo): clique em Compartilhar este PC e copie o ID que aparece."),
                        ("2", "No PC novo: copie so o RuntimeXbox.exe para ele (OneDrive, e-mail ou WhatsApp para voce mesmo) e abra."),
                        ("3", "No PC novo, nesta mesma tela: escolha a pasta, cole o ID deste PC em Receber de outro PC e clique Receber. Copie o ID do PC novo."),
                        ("4", "De volta aqui: cole o ID do PC novo em Conectar a outro PC."),
                        ("5", "Deixe os dois ligados. Sao ~210 GB: pode levar horas; se desligar, continua de onde parou."),
                        ("6", "Quando terminar, o launcher do PC novo acha o jogo sozinho e compila os ports."),
                    ] {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(n).strong().color(ROSA));
                            ui.label(t);
                        });
                    }
                });
            ui.add_space(10.0);

            // Syncthing e ID deste PC
            cartao(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ESTE PC").strong().color(SUAVE));
                    let (txt, cor) = match (&info.instalado, info.rodando) {
                        (None, _) => ("Syncthing nao instalado".to_string(), LARANJA),
                        (Some(_), false) => ("Syncthing instalado, parado".to_string(), LARANJA),
                        (Some(_), true) => (format!("Syncthing rodando{}", if info.tipo.is_empty() { String::new() } else { format!(" · pasta {} ({})", info.caminho, info.tipo) }), VERDE),
                    };
                    ui.label(RichText::new(txt).color(cor));
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(livre, egui::Button::new(format!("Baixar Syncthing {}", st::VERSAO))).clicked() {
                        self.tarefa("baixando o Syncthing", |r| {
                            if let Some(e) = st::exe(r) {
                                return Ok(format!("Syncthing {} ja esta instalado: {}", st::versao(&e), e.display()));
                            }
                            st::baixar_oficial(r).map(|(_, m)| m)
                        });
                    }
                    let pasta = self.caminho.clone();
                    let botao = egui::Button::new(RichText::new("Compartilhar este PC").strong().color(Color32::WHITE)).fill(ROSA);
                    if ui.add_enabled(livre, botao).clicked() {
                        self.tarefa("preparando o compartilhamento", move |r| compartilhar(r, &pasta));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Pasta do jogo:");
                    ui.add(egui::TextEdit::singleline(&mut self.caminho).desired_width(380.0));
                    if let Some(l) = st::espaco_livre(std::path::Path::new(&self.caminho)) {
                        ui.label(RichText::new(format!("{} livres", st::gb(l))).color(SUAVE));
                    }
                });
                if !info.meu_id.is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("ID deste PC").color(SUAVE));
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&info.meu_id).monospace().size(20.0).strong().color(Color32::WHITE));
                        if ui.button("Copiar").clicked() {
                            ui.ctx().copy_text(info.meu_id.clone());
                            self.c.lock().unwrap().msg = "ID copiado.".into();
                        }
                    });
                    self.desenhar_qr(ui, &info.meu_id);
                }
            });
            ui.add_space(8.0);

            // Origem: conectar o PC novo
            cartao(ui, |ui| {
                ui.label(RichText::new("CONECTAR A OUTRO PC (este PC envia)").strong().color(SUAVE));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.id_outro).hint_text("cole o ID do PC novo").desired_width(560.0).font(egui::TextStyle::Monospace));
                    if ui.add_enabled(livre && !self.id_outro.trim().is_empty(), egui::Button::new("Conectar")).clicked() {
                        let (id, pasta) = (self.id_outro.clone(), self.caminho.clone());
                        self.tarefa("conectando ao outro PC", move |r| conectar(r, &id, &pasta));
                    }
                });
            });
            ui.add_space(8.0);

            // Destino: receber
            cartao(ui, |ui| {
                ui.label(RichText::new("RECEBER DE OUTRO PC (este e o PC novo)").strong().color(SUAVE));
                ui.label(RichText::new("O jogo vai para a Pasta do jogo acima. Precisa de ~210 GB livres; o launcher confere antes de copiar.").size(12.0).color(SUAVE));
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.id_origem).hint_text("cole o ID do PC que tem o jogo").desired_width(560.0).font(egui::TextStyle::Monospace));
                    if ui.add_enabled(livre && !self.id_origem.trim().is_empty(), egui::Button::new("Receber")).clicked() {
                        let (id, pasta) = (self.id_origem.clone(), self.caminho.clone());
                        self.tarefa("preparando para receber", move |r| receber(r, &id, &pasta));
                    }
                });
            });

            if let Some(o) = &ocupado {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(o).color(LARANJA));
                });
            }
            if !msg.is_empty() {
                ui.label(RichText::new(&msg).color(if erro { Color32::from_rgb(255, 120, 120) } else { LARANJA }));
            }

            // Progresso
            if !info.progresso.is_empty() {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("PROGRESSO").strong().color(SUAVE));
                    ui.label(RichText::new(format!("recebendo {}/s · enviando {}/s", mb(info.vel_rx), mb(info.vel_tx))).color(SUAVE));
                    if info.pausada {
                        if ui.button("Retomar").clicked() {
                            self.tarefa("retomando", |_| st::Api::abrir()?.pausar(false).map(|_| "Copia retomada.".into()));
                        }
                    } else if ui.button("Parar").on_hover_text("Pausa a copia sem perder o que ja foi enviado; Retomar continua de onde parou.").clicked() {
                        self.tarefa("parando", |_| st::Api::abrir()?.pausar(true).map(|_| "Copia parada. O que ja foi copiado fica guardado; clique Retomar para continuar.".into()));
                    }
                });
                for p in &info.progresso {
                    let total = if p.total > 0 { st::gb(p.total) } else { "tamanho ainda desconhecido".into() };
                    ui.label(format!(
                        "{} · {} · {} de {}",
                        p.nome,
                        if p.conectado { "conectado" } else { "desconectado (o outro PC precisa estar ligado)" },
                        st::gb(p.feito),
                        total
                    ));
                    ui.add(egui::ProgressBar::new((p.pct / 100.0) as f32).text(format!("{:.1}%", p.pct)).fill(ROSA).desired_width(640.0));
                }
                if !info.estado.is_empty() {
                    ui.label(RichText::new(format!("estado: {}", info.estado)).size(12.0).color(SUAVE));
                }
            }
        });
    }

    fn desenhar_qr(&mut self, ui: &mut egui::Ui, id: &str) {
        if self.qr.as_ref().is_none_or(|(s, _, _)| s != id) {
            self.qr = qrcode::QrCode::new(id.as_bytes())
                .ok()
                .map(|q| (id.to_string(), q.width(), q.to_colors().into_iter().map(|c| c == qrcode::Color::Dark).collect()));
        }
        let Some((_, n, m)) = &self.qr else { return };
        let lado = 4.0;
        let borda = 4.0 * lado;
        let tam = *n as f32 * lado + 2.0 * borda;
        let (r, _) = ui.allocate_exact_size(Vec2::splat(tam), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, 4.0, Color32::WHITE);
        for (i, escuro) in m.iter().enumerate() {
            if *escuro {
                let (x, y) = ((i % n) as f32, (i / n) as f32);
                let min = r.min + Vec2::new(borda + x * lado, borda + y * lado);
                p.rect_filled(egui::Rect::from_min_size(min, Vec2::splat(lado)), 0.0, Color32::BLACK);
            }
        }
    }
}

fn cartao(ui: &mut egui::Ui, f: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(CARTAO).corner_radius(8).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        f(ui);
    });
}

fn mb(b: f64) -> String {
    format!("{:.1} MB", b / 1e6)
}

/// Instala se faltar, liga o inicio automatico e sobe o Syncthing.
fn preparar(raiz: &Raiz) -> Result<(PathBuf, String), String> {
    let (exe, instalado) = st::instalar(raiz)?;
    let auto = st::iniciar_com_windows(&exe)?;
    st::garantir_rodando(&exe)?;
    Ok((exe, format!("{instalado}; {auto}")))
}

fn compartilhar(raiz: &Raiz, pasta: &str) -> Result<String, String> {
    let (_, prep) = preparar(raiz)?;
    let api = st::Api::abrir()?;
    let existente = api.pasta();
    if existente.as_ref().is_some_and(|f| f["type"] == "receiveonly") {
        return Err("Este PC esta configurado para RECEBER o jogo; nao da para compartilhar ao mesmo tempo.".into());
    }
    // Se a pasta ja esta compartilhada, mantem o caminho dela.
    let p = PathBuf::from(existente.as_ref().and_then(|f| f["path"].as_str()).unwrap_or(pasta.trim()));
    if !p.is_dir() {
        return Err(format!("a pasta {} nao existe", p.display()));
    }
    api.garantir_pasta(&p, "sendonly", None)?;
    util::log(format!("syncthing: pasta {} compartilhada (sendonly)", p.display()));
    Ok(format!("{prep}. Pasta {} compartilhada. Copie o ID abaixo e cole no PC novo.", p.display()))
}

fn conectar(raiz: &Raiz, id: &str, pasta: &str) -> Result<String, String> {
    let id = st::normalizar_id(id)?;
    let (_, _) = preparar(raiz)?;
    let api = st::Api::abrir()?;
    if id == api.meu_id()? {
        return Err("Esse e o ID deste proprio PC. Cole o ID do outro PC.".into());
    }
    api.adicionar_dispositivo(&id, "PC novo")?;
    match api.pasta() {
        Some(f) if f["type"] == "receiveonly" => return Err("Este PC esta configurado para receber; use Receber de outro PC.".into()),
        Some(f) => api.garantir_pasta(&PathBuf::from(f["path"].as_str().unwrap_or(pasta)), "sendonly", Some(&id))?,
        None => {
            let p = PathBuf::from(pasta.trim());
            if !p.is_dir() {
                return Err(format!("a pasta {} nao existe", p.display()));
            }
            api.garantir_pasta(&p, "sendonly", Some(&id))?
        }
    }
    util::log(format!("syncthing: {} conectado e com acesso a pasta do jogo", &id[..7]));
    Ok(format!("Conectado a {}. A copia comeca quando o PC novo estiver com o Receber feito e os dois ligados.", &id[..7]))
}

fn receber(raiz: &Raiz, id: &str, pasta: &str) -> Result<String, String> {
    let id = st::normalizar_id(id)?;
    let p = PathBuf::from(pasta.trim());
    if !p.is_absolute() {
        return Err("Informe a pasta completa (ex.: D:\\GTA).".into());
    }
    let livre = st::espaco_livre(&p).ok_or("nao consegui ler o espaco livre do disco")?;
    const MINIMO: u64 = 215_000_000_000;
    if livre < MINIMO {
        return Err(format!("So ha {} livres em {}. O jogo precisa de ~210 GB (mais folga). Escolha outro disco ou libere espaco.", st::gb(livre), p.display()));
    }
    std::fs::create_dir_all(&p).map_err(|e| format!("criar {}: {e}", p.display()))?;
    let (_, prep) = preparar(raiz)?;
    let api = st::Api::abrir()?;
    if id == api.meu_id()? {
        return Err("Esse e o ID deste proprio PC. Cole o ID do PC que tem o jogo.".into());
    }
    if api.pasta().is_some_and(|f| f["type"] == "sendonly") {
        return Err("Este PC ja compartilha o jogo (envia); nao vai receber por cima.".into());
    }
    api.adicionar_dispositivo(&id, "PC de origem")?;
    api.garantir_pasta(&p, "receiveonly", Some(&id))?;
    util::log(format!("syncthing: recebendo de {} em {} (receiveonly)", &id[..7], p.display()));
    Ok(format!(
        "{prep}. Pronto para receber em {} ({} livres). Agora cole o ID deste PC no outro, em Conectar a outro PC.",
        p.display(),
        st::gb(livre)
    ))
}

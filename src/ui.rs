//! Dashboard do launcher: superficies neutras, acento unico e home com hero e biblioteca.
use crate::cena::Cena;
use crate::config::{Config, Port, Raiz};
use crate::{Compartilhado, autoatualiza, cofre, fps, jogar, ports, util};
use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// Sistema visual compartilhado por todas as abas e pelo modal.
// Paleta das versoes ate a 1.8.2 (roxo escuro, rosa e laranja), a pedido do dono.
// Superficies translucidas (pre-multiplicadas) deixam a cena de fundo aparecer, como antes.
const FUNDO: Color32 = Color32::from_rgb(0x0E, 0x06, 0x20);
const SUPERFICIE: Color32 = Color32::from_rgba_premultiplied(4, 1, 8, 0x59); // 0x0B0418 a 35%
const ELEVADO: Color32 = Color32::from_rgba_premultiplied(15, 8, 27, 0x8C); // 0x1B0E30 a 55%
const LINHA: Color32 = Color32::from_rgba_premultiplied(102, 43, 63, 0x66); // 0xFF6B9D a 40%
const TEXTO: Color32 = Color32::from_rgb(0xF4, 0xEC, 0xF7);
const TEXTO2: Color32 = Color32::from_rgb(0xE6, 0xE8, 0xEC);
const SUAVE: Color32 = Color32::from_rgb(0xB9, 0xA6, 0xC9);
const CINZA: Color32 = Color32::from_rgb(0x8A, 0x93, 0xA3);
const DESTAQUE: Color32 = Color32::from_rgb(0xFF, 0x4F, 0x88);
const ACENTO_FUNDO: Color32 = Color32::from_rgba_premultiplied(176, 29, 75, 0xB0); // 0xFF2A6D a 69%
const OURO: Color32 = Color32::from_rgb(0xFF, 0xD1, 0x66);
const ERRO: Color32 = Color32::from_rgb(255, 120, 120);
const SUCESSO: Color32 = Color32::from_rgb(0x7C, 0xE0, 0x9A);
const AZUL: Color32 = Color32::from_rgb(0x3B, 0x9C, 0xF5);
const VIOLETA: Color32 = Color32::from_rgb(0x7B, 0x6C, 0xF6);
const PASSO: f32 = 8.0;

fn branco(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, a)
}
fn cartao_fill() -> Color32 {
    SUPERFICIE
}
fn borda() -> Color32 {
    LINHA
}
fn quadro(margem: f32) -> egui::Frame {
    egui::Frame::new().fill(SUPERFICIE).stroke(Stroke::new(1.0, LINHA)).corner_radius(16).inner_margin(margem)
}

fn rolagem(id: &'static str) -> egui::ScrollArea {
    let area = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
    #[cfg(debug_assertions)]
    if let Some(y) = std::env::var("RXL_ROLAGEM").ok().and_then(|s| s.parse::<f32>().ok()) {
        return area.vertical_scroll_offset(y.max(0.0));
    }
    area
}

#[derive(PartialEq, Clone, Copy)]
enum Aba {
    Jogar,
    Ports,
    Desempenho,
    Manutencao,
    Ajustes,
    Coop,
    Ajuda,
}

struct App {
    cfg: Config,
    raiz: Raiz,
    p: Compartilhado,
    sel: String,
    aba: Aba,
    token: String,
    historico: Vec<fps::Partida>,
    lido_hist: Instant,
    icone_ok: bool,
    aviso: String,
    cena: Option<Cena>,
    inicio: Instant,
    hover_estrelas: Option<Instant>,
    escolha_jogo: Arc<Mutex<Option<String>>>,
    tem_token: bool,
    /// janela "Atualizacoes disponiveis": item -> marcado
    marcados: std::collections::BTreeMap<String, bool>,
    janela_aberta: bool,
    jogo_aberto_na_janela: bool,
    teste_token: Arc<Mutex<Option<String>>>,
    /// tela "Configuracoes do jogo": port em edicao e os valores na tela
    ajuste: Option<(String, crate::config::Ajustes)>,
    ajuste_msg: (String, bool),
    /// aba Co-op: a sala aberta, as preferencias, o convite colado e a compilacao do LDR Menu
    sala: Option<crate::coop::Sala>,
    coop_prefs: crate::coop::Prefs,
    coop_convite: String,
    coop_msg: (String, bool),
    ldr_rodando: Arc<std::sync::atomic::AtomicBool>,
    ldr_msg: Arc<Mutex<Option<(String, bool)>>>,
    /// aba Co-op, Jogar remoto: endereco do anfitriao, PIN do pareamento e a instalacao em andamento
    remoto_host: String,
    remoto_pin: String,
    remoto_rodando: Arc<std::sync::atomic::AtomicBool>,
    remoto_msg: Arc<Mutex<(String, bool)>>,
    /// jogo aberto? conferido a cada 2 s numa thread (tasklist e lento demais para cada quadro)
    jogo_aberto: Arc<std::sync::atomic::AtomicBool>,
    /// aba Ports: catalogo do PortWatch, filtros e o campo Incluir
    cat: Arc<Mutex<Option<Result<crate::catalogo::Catalogo, String>>>>,
    cat_pedido: bool,
    cat_gpu: String,
    cat_rt: u8,
    cat_aposentados: bool,
    cat_busca: String,
    cat_url: String,
    cat_msg: (String, bool),
}

pub fn abrir(cfg: Config, raiz: Raiz, p: Compartilhado) {
    let coop_prefs = crate::coop::ler_prefs(&raiz);
    let sel = if cfg.port(&cfg.port_padrao).is_some_and(|p| p.ativo) {
        cfg.port_padrao.clone()
    } else {
        cfg.ativos().next().map(|x| x.id.clone()).unwrap_or_default()
    };
    for port in cfg.ativos() {
        p.lock().unwrap().status.insert(port.id.clone(), ports::descricao_instalada(&raiz, port));
    }
    let escolha_jogo: Arc<Mutex<Option<String>>> = Arc::default();
    {
        // o principal acompanha o top 1 do PortWatch antes da checagem (que atualiza o principal)
        let (mut c, r, pp, aviso) = (cfg.clone(), raiz.clone(), p.clone(), escolha_jogo.clone());
        let verificar = cfg.verificar_ao_abrir;
        std::thread::spawn(move || {
            if let Some(m) = crate::catalogo::seguir_top1(&r, &c) {
                if let Ok(novo) = crate::config::carregar(&r) {
                    c = novo;
                }
                *aviso.lock().unwrap() = Some(m);
            }
            if verificar {
                crate::ao_abrir(&c, &r, &pp);
            }
        });
    }
    let jogo_aberto: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    {
        let (c, a) = (cfg.clone(), jogo_aberto.clone());
        std::thread::spawn(move || {
            loop {
                a.store(crate::jogo_aberto_algum(&c), std::sync::atomic::Ordering::Relaxed);
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }
    // So para conferir o visual da janela de atualizacoes sem rede (prints): RXL_DEMO=atualizacoes.
    if std::env::var("RXL_DEMO").as_deref() == Ok("atualizacoes") {
        let item = |id: &str, nome: &str, inst: &str, novo: &str, n: Option<usize>, resumo: &[&str]| crate::ports::Checagem {
            id: id.into(),
            nome: nome.into(),
            instalado: inst.into(),
            novo: novo.into(),
            commits: n,
            resumo: resumo.iter().map(|s| s.to_string()).collect(),
            novidade: n.is_some(),
            erro: None,
        };
        let mut g = p.lock().unwrap();
        g.checagem = vec![
            item(
                "launcher",
                "Launcher (este programa)",
                "v1.1.0 (9951f7c00)",
                "v1.2.0 (abc123def)",
                Some(4),
                &["Botao Verificar atualizacoes", "Janela para escolher o que atualizar"],
            ),
            item(
                "larp",
                "LarpCity",
                "4cca837a1",
                "7d21e90b4",
                Some(12),
                &["fix: crash ao trocar de missao", "perf: menos engasgos no centro", "ui: overlay compacto"],
            ),
            item("larp-amd", "larp-amd", "6b5c936f0", "91aa03c7e", Some(3), &["amd: shader cache novo"]),
            item("minixs", "MiniXS", "92e2f33d1", "92e2f33d1", None, &[]),
        ];
        g.janela = true;
    }
    let historico = fps::historico(&raiz);
    let remoto_host = cfg.remoto_host.clone();
    let app = App {
        cfg,
        raiz,
        p,
        sel,
        // So para prints e testes: RXL_ABA=ajustes|ajuda abre direto nessa aba.
        aba: match std::env::var("RXL_ABA").as_deref() {
            Ok("ajustes") => Aba::Ajustes,
            Ok("ajuda") => Aba::Ajuda,
            Ok("coop") => Aba::Coop,
            Ok("ports") => Aba::Ports,
            Ok("desempenho") => Aba::Desempenho,
            Ok("manutencao") => Aba::Manutencao,
            _ => Aba::Jogar,
        },
        token: String::new(),
        historico,
        lido_hist: Instant::now(),
        icone_ok: false,
        aviso: String::new(),
        cena: None,
        inicio: Instant::now(),
        hover_estrelas: None,
        escolha_jogo,
        tem_token: cofre::ler().is_some(),
        marcados: Default::default(),
        janela_aberta: false,
        jogo_aberto_na_janela: false,
        teste_token: Arc::default(),
        ajuste: None,
        ajuste_msg: (String::new(), false),
        coop_prefs,
        sala: None,
        coop_convite: String::new(),
        coop_msg: (String::new(), false),
        ldr_rodando: Arc::default(),
        ldr_msg: Arc::default(),
        remoto_host,
        remoto_pin: String::new(),
        remoto_rodando: Arc::default(),
        remoto_msg: Arc::default(),
        jogo_aberto,
        cat: Arc::default(),
        cat_pedido: false,
        cat_gpu: String::new(),
        cat_rt: 0,
        cat_aposentados: false,
        cat_busca: String::new(),
        cat_url: String::new(),
        cat_msg: (String::new(), false),
    };
    let tamanho = std::env::var("RXL_TAMANHO")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some([w.parse::<f32>().ok()?.clamp(1040.0, 2560.0), h.parse::<f32>().ok()?.clamp(680.0, 1440.0)])
        })
        .unwrap_or([1280.0, 880.0]);
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Runtime Xbox").with_inner_size(tamanho).with_min_inner_size([1040.0, 680.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Runtime Xbox",
        opcoes,
        Box::new(|cc| {
            fontes(&cc.egui_ctx);
            estilo(&cc.egui_ctx);
            // so para conferir o layout de telas maiores num monitor menor (ex.: RXL_ZOOM=0.75 = 1440p numa tela 1080p)
            if let Some(z) = std::env::var("RXL_ZOOM").ok().and_then(|z| z.parse::<f32>().ok()) {
                cc.egui_ctx.set_zoom_factor(z.clamp(0.5, 2.0));
            }
            Ok(Box::new(app))
        }),
    );
}

/// Segoe UI (do proprio Windows, nao vai no exe): normal, semibold e black.
fn fontes(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let dir = std::path::Path::new(r"C:\Windows\Fonts");
    let mut carregar = |nome: &str, arq: &str| -> bool {
        match std::fs::read(dir.join(arq)) {
            Ok(b) => {
                f.font_data.insert(nome.into(), Arc::new(egui::FontData::from_owned(b)));
                true
            }
            Err(_) => false,
        }
    };
    let normal = carregar("segoe", "segoeui.ttf");
    let semi = carregar("segoe-semi", "seguisb.ttf");
    let black = carregar("segoe-black", "seguibl.ttf");
    let simbolos = carregar("segoe-simbolos", "seguisym.ttf");
    let mut base: Vec<String> = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    if simbolos {
        base.insert(0, "segoe-simbolos".into());
    }
    let prop = f.families.get_mut(&FontFamily::Proportional).unwrap();
    if simbolos {
        prop.insert(0, "segoe-simbolos".into());
    }
    if normal {
        prop.insert(0, "segoe".into());
    }
    let familia = |principal: Option<&str>| {
        let mut v: Vec<String> = principal.map(|s| vec![s.to_string()]).unwrap_or_default();
        if normal {
            v.push("segoe".into());
        }
        v.extend(base.iter().cloned());
        v
    };
    f.families.insert(FontFamily::Name("semi".into()), familia(semi.then_some("segoe-semi")));
    f.families.insert(FontFamily::Name("black".into()), familia(black.then_some("segoe-black")));
    ctx.set_fonts(f);
}

fn semi(t: impl Into<String>, tam: f32) -> RichText {
    RichText::new(t).font(FontId::new(tam, FontFamily::Name("semi".into())))
}

fn estilo(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXTO2);
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::from_rgba_unmultiplied(0x0E, 0x06, 0x20, 0xF2);
    v.window_stroke = Stroke::new(1.0, LINHA);
    v.extreme_bg_color = branco(0x14);
    v.faint_bg_color = branco(0x0D);
    v.selection.bg_fill = ACENTO_FUNDO;
    v.selection.stroke = Stroke::new(1.0, DESTAQUE);
    v.hyperlink_color = DESTAQUE;
    for (w, a) in [(&mut v.widgets.inactive, 0x22u8), (&mut v.widgets.hovered, 0x30), (&mut v.widgets.active, 0x3A), (&mut v.widgets.open, 0x30)] {
        w.weak_bg_fill = branco(a);
        w.bg_fill = branco(a);
        w.bg_stroke = Stroke::NONE;
        w.corner_radius = 10.into();
        w.fg_stroke = Stroke::new(1.0, TEXTO2);
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, borda());
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXTO2);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = PASSO;
        s.spacing.button_padding = vec2(16.0, PASSO);
        s.spacing.item_spacing = vec2(PASSO, PASSO);
        s.spacing.interact_size.y = 30.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(15.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.5));
    });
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
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LoadImageW, SendMessageW, WM_SETICON};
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

// ---------- pecas visuais ----------

/// Cartao de pagina; os cartoes internos usam quadro() e crescem com o conteudo.
fn cartao<R>(ui: &mut egui::Ui, margem: f32, f: impl FnOnce(&mut egui::Ui) -> R) -> R {
    quadro(margem)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            f(ui)
        })
        .inner
}

fn rotulo(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(11.0).color(SUAVE));
}

fn linha_status(ui: &mut egui::Ui, texto: &str, cor: Color32) {
    ui.add(egui::Label::new(RichText::new(texto).size(12.0).color(cor)).truncate()).on_hover_text(texto);
}

/// Acao primaria: contraste alto e foco/teclado fornecidos pelo egui.
fn botao_principal(ui: &mut egui::Ui, texto: &str, ativo: bool) -> egui::Response {
    ui.add_enabled(ativo, egui::Button::new(semi(texto, 16.0).color(Color32::WHITE)).fill(DESTAQUE).corner_radius(10).min_size(tam_botao(ui)))
}

fn botao_atualizar(ui: &mut egui::Ui, pendentes: usize, ativo: bool) -> egui::Response {
    let texto = if pendentes > 0 { format!("⟳  {pendentes} atualizações") } else { "⟳  Verificar atualizações".into() };
    ui.add_enabled(
        ativo,
        egui::Button::new(semi(texto, 14.0))
            .fill(ELEVADO)
            .stroke(Stroke::new(1.0, if pendentes > 0 { OURO } else { LINHA }))
            .min_size(tam_botao(ui))
            .corner_radius(10),
    )
    .on_hover_text("Confere o launcher e todos os ports e mostra o que mudou")
}

const TAM_BOTAO: [f32; 2] = [230.0, 44.0];

/// Todos os botoes do mesmo tamanho; em tela estreita ocupam a largura disponivel.
fn tam_botao(ui: &egui::Ui) -> egui::Vec2 {
    vec2(TAM_BOTAO[0].min(ui.available_width().max(120.0)), TAM_BOTAO[1])
}

fn botao(ui: &mut egui::Ui, texto: &str, ativo: bool) -> bool {
    // todos do mesmo tamanho: tela limpa e alinhada
    let b = egui::Button::new(RichText::new(texto).size(15.0)).corner_radius(10).truncate().min_size(tam_botao(ui));
    ui.add_enabled(ativo, b).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn titulo(ui: &mut egui::Ui) {
    ui.label(semi("RUNTIME", 24.0).color(TEXTO));
    ui.label(semi("XBOX", 24.0).color(DESTAQUE));
}

fn estrela_pts(c: Pos2, tam: f32) -> Vec<Pos2> {
    // mesma estrela de 24x24 do Painel
    let d = [(12.0, 1.0), (15.1, 8.3), (23.0, 9.0), (17.0, 14.2), (18.8, 22.0), (12.0, 17.9), (5.2, 22.0), (7.0, 14.2), (1.0, 9.0), (8.9, 8.3)];
    d.iter().map(|(x, y)| c + vec2(x - 12.0, y - 11.5) * (tam / 22.0)).collect()
}

// ---------- dados ----------

fn num(s: &str) -> Option<f64> {
    s.trim().replace(',', ".").parse().ok()
}

fn media(v: impl Iterator<Item = f64>) -> Option<f64> {
    let v: Vec<f64> = v.collect();
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

fn fmt1(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1}").replace('.', ",")).unwrap_or_else(|| "-".into())
}

struct Resumo {
    port: String,
    partidas: usize,
    fps: Option<f64>,
    low: Option<f64>,
    tela: Option<f64>,
    minutos: f64,
    ultima: String,
}

fn resumo(h: &[&fps::Partida], port: &str) -> Resumo {
    Resumo {
        port: port.into(),
        partidas: h.len(),
        fps: media(h.iter().filter_map(|x| num(&x.media))),
        low: media(h.iter().filter_map(|x| num(&x.low))),
        tela: media(h.iter().filter_map(|x| num(&x.tela))),
        minutos: h.iter().filter_map(|x| num(&x.minutos)).sum(),
        ultima: h.last().map(|x| x.data.clone()).unwrap_or_default(),
    }
}

impl App {
    fn partidas_do(&self, port: &Port) -> Vec<&fps::Partida> {
        self.historico.iter().filter(|h| h.fork.eq_ignore_ascii_case(&port.id) || h.fork.eq_ignore_ascii_case(&port.nome)).collect()
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.icone_ok {
            self.icone_ok = aplicar_icone();
        }
        if self.cena.is_none() {
            self.cena = Some(Cena::nova(&ctx));
        }
        if self.lido_hist.elapsed() > Duration::from_secs(10) {
            self.historico = fps::historico(&self.raiz);
            self.lido_hist = Instant::now();
        }
        if let Some(m) = self.escolha_jogo.lock().unwrap().take() {
            if let Ok(c) = crate::config::carregar(&self.raiz) {
                self.cfg = c;
            }
            self.aviso = m;
        }
        let (ocupado, jogando, novo, erro, status, checagem, agendado, abrir_janela) = {
            let mut g = self.p.lock().unwrap();
            let abrir = std::mem::take(&mut g.janela);
            (g.ocupado.clone(), g.jogando.clone(), g.launcher_novo.clone(), g.erro.clone(), g.status.clone(), g.checagem.clone(), g.agendado.clone(), abrir)
        };
        if abrir_janela {
            let principal = self.cfg.principal().map(|x| x.id.clone()).unwrap_or_default();
            self.marcados =
                checagem.iter().filter(|c| c.novidade && c.erro.is_none()).map(|c| (c.id.clone(), c.id == "launcher" || c.id == principal)).collect();
            self.jogo_aberto_na_janela = jogando.is_some() || self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed);
            self.janela_aberta = true;
        }
        // anima a cena (~20 qps) so com a janela a vista
        ctx.request_repaint_after(Duration::from_millis(if jogando.is_some() { 1000 } else { 50 }));

        let tela = ui.max_rect();
        let t = self.inicio.elapsed().as_secs_f32();
        if let Some(c) = &self.cena {
            c.desenhar(ui.painter(), tela, t);
            // Veu roxo das versoes anteriores: a cena aparece, mas sem atrapalhar a leitura.
            ui.painter().rect_filled(tela, 0.0, Color32::from_rgba_unmultiplied(0x0E, 0x06, 0x20, 0xA6));
        }

        let inner = Rect::from_min_max(tela.min + vec2(24.0, 16.0), tela.max - vec2(24.0, 16.0));
        let cab = Rect::from_min_size(inner.min, vec2(inner.width(), if novo.is_some() { 104.0 } else { 72.0 }));
        let abas = Rect::from_min_size(pos2(inner.min.x, cab.max.y + 8.0), vec2(inner.width(), 46.0));
        let rod = Rect::from_min_max(pos2(inner.min.x, inner.max.y - 26.0), inner.max);
        let corpo = Rect::from_min_max(pos2(inner.min.x, abas.max.y + 16.0), pos2(inner.max.x, rod.min.y - 10.0));

        let pendentes = checagem.iter().filter(|c| c.novidade).count();
        ui.scope_builder(egui::UiBuilder::new().max_rect(cab), |ui| {
            self.cabecalho(ui, &status, novo.as_deref(), jogando.is_some(), ocupado.is_none(), pendentes)
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(abas), |ui| self.barra_abas(ui));
        ui.scope_builder(egui::UiBuilder::new().max_rect(corpo), |ui| match self.aba {
            Aba::Jogar => self.aba_jogar(ui, &ctx, &status, ocupado.as_deref(), jogando.as_deref()),
            Aba::Ports => self.aba_ports(ui),
            Aba::Desempenho => self.aba_desempenho(ui),
            Aba::Manutencao => self.aba_manutencao(ui, ocupado.as_deref(), jogando.as_deref()),
            Aba::Ajustes => self.aba_ajustes(ui, jogando.as_deref()),
            Aba::Coop => self.aba_coop(ui, jogando.as_deref()),
            Aba::Ajuda => self.aba_ajuda(ui),
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(rod), |ui| {
            ui.horizontal(|ui| {
                if !agendado.is_empty() {
                    ui.label(RichText::new(format!("Jogo aberto: {} atualiza(m) quando ele fechar.", agendado.join(", "))).size(13.0).color(OURO));
                    if ui.small_button("Cancelar").clicked() {
                        self.p.lock().unwrap().agendado.clear();
                        self.aviso = "Atualizações agendadas canceladas.".into();
                    }
                    ui.add_space(12.0);
                }
                if let Some(o) = &ocupado {
                    ui.spinner();
                    linha_status(ui, o, DESTAQUE);
                } else if let Some(e) = &erro {
                    linha_status(ui, e, ERRO);
                } else if !self.aviso.is_empty() {
                    linha_status(ui, &self.aviso, DESTAQUE);
                } else if let Some(l) = util::linhas_log().last() {
                    linha_status(ui, l, SUAVE);
                }
            });
        });
        if self.janela_aberta {
            self.janela_atualizacoes(&ctx, &checagem, ocupado.is_none());
        }
        #[cfg(debug_assertions)]
        capturar_debug(&ctx, self.inicio);
    }
}

/// Captura real do framebuffer, util quando CopyFromScreen nao acessa o desktop isolado.
/// Apenas debug, opt-in via RXL_CAPTURA=<arquivo.bmp>; encerra a janela apos capturar.
#[cfg(debug_assertions)]
fn capturar_debug(ctx: &egui::Context, inicio: Instant) {
    static PEDIDA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if inicio.elapsed() < Duration::from_secs(3) {
        return;
    }
    let Some(caminho) = std::env::var_os("RXL_CAPTURA") else { return };
    if PEDIDA.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let ctx = ctx.clone();
    ctx.clone().request_screenshot(move |imagem| {
        // BMP 32 bits, linhas de cima para baixo: sem crate de imagem adicional.
        let [w, h] = imagem.resolution().map(|v| v as u32);
        let mut bytes = Vec::with_capacity(54 + (w * h * 4) as usize);
        bytes.extend(b"BM");
        bytes.extend((54 + w * h * 4).to_le_bytes());
        bytes.extend([0u8; 4]);
        bytes.extend(54u32.to_le_bytes());
        bytes.extend(40u32.to_le_bytes());
        bytes.extend(w.to_le_bytes());
        bytes.extend((-(h as i32)).to_le_bytes());
        bytes.extend(1u16.to_le_bytes());
        bytes.extend(32u16.to_le_bytes());
        bytes.extend([0u8; 24]);
        for cor in imagem.pixels() {
            bytes.extend([cor.b(), cor.g(), cor.r(), 255]);
        }
        let caminho = std::path::Path::new(&caminho);
        if let Err(e) = std::fs::write(caminho, bytes) {
            util::log(format!("Captura de debug falhou: {e}"));
        }
        let pontos = ctx.content_rect().size();
        let _ = std::fs::write(caminho.with_extension("txt"), format!("Layout: {}x{} pontos; framebuffer: {w}x{h} pixels.\n", pontos.x, pontos.y));
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    });
}

impl App {
    fn cabecalho(
        &mut self,
        ui: &mut egui::Ui,
        status: &std::collections::BTreeMap<String, String>,
        novo: Option<&str>,
        jogando: bool,
        livre: bool,
        pendentes: usize,
    ) {
        ui.horizontal(|ui| {
            titulo(ui);
            ui.add_space(PASSO);
            self.estrelas(ui, status);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_sized([144.0, 40.0], egui::Button::new("Escolher jogo...")).clicked() {
                    self.escolher_jogo();
                }
                if botao_atualizar(ui, pendentes, livre).clicked() {
                    if pendentes > 0 {
                        self.p.lock().unwrap().janela = true;
                    } else {
                        self.verificar_atualizacoes();
                    }
                }
                ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).size(12.0).color(CINZA)).on_hover_text(autoatualiza::COMMIT);
            });
        });
        let jogo = self.cfg.jogo(&self.raiz);
        let txt = match &jogo {
            Some(j) if j.is_file() => format!("Jogo: {}", j.display()),
            _ => "Escolha o game_scarlett_master.exe para começar a jogar.".into(),
        };
        ui.add(egui::Label::new(RichText::new(&txt).size(12.0).color(SUAVE)).truncate()).on_hover_text(txt);
        if let Some(c) = novo {
            let b = egui::Button::new(RichText::new(format!("Launcher atualizado ({c}) · Reiniciar agora")).size(12.0).color(FUNDO)).fill(OURO);
            if ui.add_enabled(!jogando, b).clicked() {
                reiniciar();
            }
        }
    }

    /// Seis estrelas de "procurado": acesas = ports atualizados nesta abertura. Mouse em cima acende em sequencia.
    fn estrelas(&mut self, ui: &mut egui::Ui, status: &std::collections::BTreeMap<String, String>) {
        let nivel = status.values().filter(|s| s.starts_with("ATUALIZADO")).count().min(6);
        let tam = vec2(6.0 * 22.0 + 18.0, 34.0);
        let (r, resp) = ui.allocate_exact_size(tam, Sense::hover());
        let p = ui.painter();
        p.rect(r, 8.0, branco(0x14), Stroke::new(1.0, branco(0x33)), egui::StrokeKind::Inside);
        let agora = Instant::now();
        if resp.hovered() {
            if self.hover_estrelas.is_none() {
                self.hover_estrelas = Some(agora);
            }
        } else {
            self.hover_estrelas = None;
        }
        let passo = self.hover_estrelas.map(|t0| (agora - t0).as_secs_f32() / 0.11);
        for i in 0..6 {
            let c = pos2(r.min.x + 9.0 + 11.0 + i as f32 * 22.0, r.center().y);
            let (acesa, escala) = match passo {
                Some(s) => {
                    let k = s - (i + 1) as f32;
                    (k >= 0.0, if (0.0..2.4).contains(&k) { 1.45 - 0.45 * (k / 2.4) } else { 1.0 })
                }
                None => (i < nivel, 1.0),
            };
            let pts = estrela_pts(c, 17.0 * escala);
            if acesa {
                p.circle_filled(c, 9.0 * escala, Color32::from_rgba_unmultiplied(0xFF, 0xD1, 0x66, 40));
                p.add(egui::Shape::closed_line(pts.clone(), Stroke::new(1.2, OURO)));
                // estrela cheia: leque a partir do centro
                let mut m = egui::Mesh::default();
                m.colored_vertex(c, OURO);
                for q in &pts {
                    m.colored_vertex(*q, OURO);
                }
                for k in 0..pts.len() as u32 {
                    m.add_triangle(0, 1 + k, 1 + (k + 1) % pts.len() as u32);
                }
                p.add(m);
            } else {
                p.add(egui::Shape::closed_line(pts, Stroke::new(1.2, branco(0x99))));
            }
        }
        resp.on_hover_text(if nivel > 0 {
            format!("Nivel de procurado: {nivel} port(s) atualizado(s) e compilado(s) nesta abertura.")
        } else {
            "Nivel de procurado: tudo em dia.".into()
        });
    }

    fn barra_abas(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::horizontal().id_salt("navegacao").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (a, nome) in [
                    (Aba::Jogar, "Jogar"),
                    (Aba::Ports, "Ports"),
                    (Aba::Desempenho, "Desempenho"),
                    (Aba::Manutencao, "Manutenção"),
                    (Aba::Ajustes, "Configurações do jogo"),
                    (Aba::Coop, "Co-op"),
                    (Aba::Ajuda, "Como usar"),
                ] {
                    chip(ui, &mut self.aba, a, nome);
                }
            });
        });
    }

    fn aba_jogar(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        status: &std::collections::BTreeMap<String, String>,
        ocupado: Option<&str>,
        jogando: Option<&str>,
    ) {
        rolagem("home").show(ui, |ui| {
            let Some(port) = self.cfg.port(&self.sel).cloned() else {
                ui.label("Nenhum port ativo. Inclua ou ative um port na aba Ports.");
                return;
            };
            let construindo = ocupado.is_some_and(|o| o.contains(&port.nome));
            let pode = jogando.is_none() && !construindo && port.exe_instalado(&self.raiz).is_file();
            quadro(24.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    rotulo(ui, "SUA PRÓXIMA PARTIDA");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(if self.cfg.port_padrao == port.id { "★  PORT PADRÃO" } else { "PORT SELECIONADO" }).size(11.0).color(DESTAQUE));
                    });
                });
                ui.add_space(PASSO);
                ui.columns(2, |col| {
                    let [esq, dir] = col else { return };
                    esq.label(semi(&port.nome, 40.0).color(TEXTO));
                    esq.add(egui::Label::new(RichText::new(&port.repo).size(12.0).color(SUAVE)).truncate()).on_hover_text(&port.repo);
                    let st = if construindo {
                        "Compilando agora…".into()
                    } else {
                        status.get(&port.id).cloned().unwrap_or_else(|| ports::descricao_instalada(&self.raiz, &port))
                    };
                    esq.label(RichText::new(st).color(if construindo { OURO } else { SUAVE }));
                    esq.add_space(16.0);
                    if botao_principal(esq, if jogando.is_some() { "Jogando…" } else { "▶  JOGAR" }, pode).clicked() {
                        self.jogar(ctx, port.clone());
                    }
                    esq.horizontal_wrapped(|ui| {
                        if ui.add_enabled(ocupado.is_none() && jogando.is_none(), egui::Button::new("Recompilar")).clicked() {
                            self.rodar(Some(port.id.clone()), true);
                        }
                        if ui.button("Configurar jogo").clicked() {
                            self.aba = Aba::Ajustes;
                        }
                    });
                    if !port.exe_instalado(&self.raiz).is_file() {
                        esq.label(RichText::new("Compile o código-fonte para liberar o Jogar.").size(12.0).color(SUAVE));
                    }
                    let partidas = self.partidas_do(&port);
                    let ultima = partidas.last();
                    quadro(16.0).fill(ELEVADO).show(dir, |ui| {
                        ui.set_width(ui.available_width());
                        rotulo(ui, "ÚLTIMA PARTIDA");
                        ui.horizontal(|ui| {
                            ui.label(semi(ultima.map(|p| p.media.as_str()).filter(|s| !s.is_empty()).unwrap_or("—"), 36.0).color(TEXTO));
                            ui.label(RichText::new("FPS médio").color(SUAVE));
                        });
                        ui.label(
                            RichText::new(format!("1% low: {}  ·  {} partidas medidas", ultima.map(|p| p.low.as_str()).unwrap_or("—"), partidas.len()))
                                .color(SUAVE),
                        );
                        ui.label(RichText::new(ultima.map(|p| p.data.as_str()).unwrap_or("Jogue para registrar o desempenho")).size(12.0).color(CINZA));
                    });
                    dir.add_space(PASSO);
                    let a = port.ajustes_efetivos();
                    dir.label(RichText::new(if port.usa_larp() { a.perfil_pc.nome() } else { "Ajustes próprios do port" }).color(DESTAQUE));
                    dir.horizontal_wrapped(|ui| {
                        for (k, v) in graficos(&port) {
                            ui.label(RichText::new(format!("{k}: {v}")).size(12.0).color(SUAVE));
                        }
                    });
                });
                ui.add_space(16.0);
                ui.separator();
                let mut a = port.ajustes_efetivos();
                let antes = a.clone();
                if controle_precarga(ui, &mut a, port.usa_larp()) {
                    a.marcar_personalizado_se_mudou(&antes);
                    match crate::config::gravar_ajustes(&self.raiz, &port.id, &a) {
                        Ok(()) => {
                            if let Some(p) = self.cfg.ports.iter_mut().find(|p| p.id == port.id) {
                                p.ajustes = Some(a.clone());
                            }
                            // Conserva outras edicoes ainda nao salvas na aba Configuracoes.
                            if let Some((id, edicao)) = &mut self.ajuste {
                                if *id == port.id {
                                    edicao.precarregar = a.precarregar;
                                    edicao.perfil_pc = crate::config::PerfilPc::Personalizado;
                                }
                            }
                            self.aviso = "Pré-carga salva. Vale na próxima abertura do jogo.".into();
                        }
                        Err(e) => self.aviso = format!("Não salvei a pré-carga: {e}"),
                    }
                }
                egui::CollapsingHeader::new("Instalação e detalhes do port").show(ui, |ui| {
                    ui.label(format!("Compilado: {}", ports::descricao_instalada(&self.raiz, &port)));
                    ui.label(format!("Patches: {}", if port.patches.is_empty() { "nenhum".into() } else { port.patches.join(", ") }));
                    ui.label(lancador(&port));
                    ui.label(
                        RichText::new("O FPS é medido automaticamente quando a medição está ligada. Tela e cursor seguem as configurações do jogo.")
                            .color(SUAVE),
                    );
                });
            });
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                ui.label(semi("Sua biblioteca", 20.0).color(TEXTO));
                ui.label(RichText::new(format!("{} ports ativos", self.cfg.ativos().count())).size(12.0).color(SUAVE));
            });
            egui::ScrollArea::horizontal().id_salt("tiles-ports").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for port in self.cfg.ativos().cloned().collect::<Vec<_>>() {
                        let selecionado = self.sel == port.id;
                        let tamanho = if selecionado { vec2(256.0, 144.0) } else { vec2(248.0, 136.0) };
                        let rotulo = format!(
                            "{}{}\n\n{}",
                            if self.cfg.port_padrao == port.id { "★  " } else { "" },
                            port.nome,
                            if selecionado { "Selecionado" } else { "Selecionar port" }
                        );
                        let b = egui::Button::new(semi(rotulo, 16.0).color(TEXTO))
                            .fill(if selecionado { ACENTO_FUNDO } else { SUPERFICIE })
                            .stroke(Stroke::new(if selecionado { 2.0 } else { 1.0 }, if selecionado { DESTAQUE } else { LINHA }))
                            .corner_radius(16);
                        if ui.add_sized(tamanho, b).on_hover_text(status.get(&port.id).cloned().unwrap_or_default()).clicked() {
                            self.sel = port.id;
                        }
                    }
                });
            });
        });
    }

    fn carregar_catalogo(&mut self) {
        *self.cat.lock().unwrap() = None;
        self.cat_pedido = true;
        let (c, r) = (self.cat.clone(), self.raiz.clone());
        std::thread::spawn(move || {
            // Capturas de teste usam somente o cache local, sem consultas ao PortWatch.
            let res = if std::env::var_os("RXL_DEMO").is_some() {
                std::fs::read_to_string(r.dados().join("portwatch.json"))
                    .map_err(|e| format!("Cache de demonstracao: {e}"))
                    .and_then(|txt| crate::catalogo::interpretar(&txt))
                    .map(|mut c| {
                        c.do_cache = true;
                        c
                    })
            } else {
                crate::catalogo::carregar(&r)
            };
            *c.lock().unwrap() = Some(res);
        });
    }

    fn recarregar_cfg(&mut self) {
        if let Ok(c) = crate::config::carregar(&self.raiz) {
            self.cfg = c;
        }
        if !self.cfg.port(&self.sel).is_some_and(|p| p.ativo) {
            self.sel = self.cfg.ativos().next().map(|p| p.id.clone()).unwrap_or_default();
        }
        let mut g = self.p.lock().unwrap();
        for port in self.cfg.ativos() {
            g.status.entry(port.id.clone()).or_insert_with(|| ports::descricao_instalada(&self.raiz, port));
        }
    }

    fn incluir_port(&mut self, entrada: &str, nome: Option<&str>) {
        self.cat_msg = match crate::catalogo::incluir(&self.raiz, &self.cfg, entrada, nome) {
            Ok(id) => {
                self.recarregar_cfg();
                (format!("Port \"{id}\" incluído no launcher, desativado (nada foi baixado nem compilado). Ative quando quiser usar."), false)
            }
            Err(e) => (e, true),
        };
    }

    /// Aba Ports: os ports do PortWatch com os numeros do site, filtros e "Incluir".
    fn aba_ports(&mut self, ui: &mut egui::Ui) {
        use crate::catalogo::{ETAPAS, Item, URL_SITE};
        if !self.cat_pedido {
            self.carregar_catalogo();
        }
        let estado = self.cat.lock().unwrap().clone();
        let mut acao: Option<(u8, String, String)> = None; // (1 incluir | 2 ativar | 3 desativar, repo/id, nome)

        rolagem("ports-pagina").show(ui, |ui| {
            quadro(16.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    rotulo(ui, "PORTS DO PORTWATCH (mesmos números do site)");
                    if let Some(Ok(c)) = &estado {
                        let quando = c.atualizado.get(..16).unwrap_or(&c.atualizado).replace('T', " ");
                        ui.label(
                            RichText::new(format!(
                                "{} ports · dados de {quando} UTC{}",
                                c.itens.len(),
                                if c.do_cache { " (cópia local, sem rede)" } else { "" }
                            ))
                            .size(12.0)
                            .color(CINZA),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Abrir o site").clicked() {
                            abrir_url(URL_SITE);
                        }
                        if ui.add_enabled(estado.is_some(), egui::Button::new("Atualizar lista").small()).clicked() {
                            self.carregar_catalogo();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("GPU").size(12.0).color(SUAVE));
                    chip(ui, &mut self.cat_gpu, String::new(), "Todas");
                    chip(ui, &mut self.cat_gpu, "NVIDIA".into(), "NVIDIA");
                    chip(ui, &mut self.cat_gpu, "AMD".into(), "AMD");
                    chip(ui, &mut self.cat_gpu, "Intel".into(), "Intel");
                    ui.add_space(14.0);
                    ui.label(RichText::new("RT").size(12.0).color(SUAVE));
                    chip(ui, &mut self.cat_rt, 0, "Todos");
                    chip(ui, &mut self.cat_rt, 1, "Com RT");
                    chip(ui, &mut self.cat_rt, 2, "Sem RT");
                    ui.add_space(14.0);
                    ui.checkbox(&mut self.cat_aposentados, "Mostrar aposentados");
                    ui.add(egui::TextEdit::singleline(&mut self.cat_busca).hint_text("Buscar nome ou repositório").desired_width(200.0));
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Incluir port pelo git").size(12.0).color(SUAVE));
                    ui.add(egui::TextEdit::singleline(&mut self.cat_url).hint_text("https://github.com/dono/projeto").desired_width(360.0));
                    if botao(ui, "Incluir", !self.cat_url.trim().is_empty()) {
                        acao = Some((1, self.cat_url.trim().to_string(), String::new()));
                    }
                    if !self.cat_msg.0.is_empty() {
                        ui.label(RichText::new(&self.cat_msg.0).size(12.0).color(if self.cat_msg.1 { ERRO } else { SUCESSO }));
                    }
                });
            });
            ui.add_space(16.0);
            ui.scope(|ui| {
                let itens: Vec<Item> = match &estado {
                    None => {
                        ui.horizontal_wrapped(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Buscando os ports no PortWatch...").color(SUAVE));
                        });
                        return;
                    }
                    Some(Err(e)) => {
                        ui.label(RichText::new(e).color(ERRO));
                        return;
                    }
                    Some(Ok(c)) => c.itens.clone(),
                };
                let busca = self.cat_busca.trim().to_lowercase();
                let gpu = self.cat_gpu.clone();
                let filtrados: Vec<&Item> = itens
                    .iter()
                    .filter(|i| self.cat_aposentados || i.status != "retired")
                    .filter(|i| gpu.is_empty() || i.tem_gpu(&gpu))
                    .filter(|i| match self.cat_rt {
                        1 => i.rt,
                        2 => !i.rt,
                        _ => true,
                    })
                    .filter(|i| busca.is_empty() || i.nome.to_lowercase().contains(&busca) || i.repo.to_lowercase().contains(&busca))
                    .collect();
                if filtrados.is_empty() {
                    ui.label(RichText::new("Nenhum port com esses filtros.").color(SUAVE));
                    return;
                }
                ui.vertical(|ui| {
                    for (n, it) in filtrados.iter().enumerate() {
                        let no = crate::catalogo::no_launcher(&self.cfg, &it.repo);
                        egui::Frame::new()
                            .fill(cartao_fill())
                            .stroke(Stroke::new(1.0, borda()))
                            .corner_radius(12)
                            .inner_margin(egui::Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(semi(format!("{}", n + 1), 18.0).color(CINZA));
                                    ui.label(semi(&it.nome, 18.0).color(TEXTO));
                                    ui.label(RichText::new(&it.repo).size(12.0).color(CINZA));
                                    if let Some(s) = it.nota {
                                        ui.label(semi(format!("{s:.0}%"), 16.0).color(OURO));
                                    }
                                    ui.label(RichText::new(it.etapa_txt()).size(13.0).color(SUCESSO));
                                    ui.label(RichText::new(if it.rt { "RT ligado" } else { "RT desligado" }).size(13.0).color(if it.rt {
                                        DESTAQUE
                                    } else {
                                        SUAVE
                                    }));
                                    if let Some(so) = it.por_so.first().filter(|x| x.1 > 0) {
                                        ui.label(RichText::new(&so.0).size(13.0).color(SUAVE));
                                    }
                                    if let Some(g) = it.gpu_principal() {
                                        ui.label(RichText::new(g).size(13.0).color(SUAVE));
                                    }
                                    if !it.status_txt().is_empty() {
                                        ui.label(RichText::new(it.status_txt()).size(12.0).color(CINZA));
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    match no {
                                        Some(p) if p.ativo => {
                                            if ui.small_button("Desativar").clicked() {
                                                acao = Some((3, p.id.clone(), String::new()));
                                            }
                                            ui.label(RichText::new(format!("No launcher ({}), ativo", p.id)).size(12.0).color(SUCESSO));
                                        }
                                        Some(p) => {
                                            if ui
                                                .small_button("Ativar")
                                                .on_hover_text("Confira build e exe em config\\launcher.toml antes de compilar")
                                                .clicked()
                                            {
                                                acao = Some((2, p.id.clone(), String::new()));
                                            }
                                            ui.label(RichText::new(format!("No launcher ({}), desativado", p.id)).size(12.0).color(SUAVE));
                                        }
                                        None => {
                                            if ui
                                                .small_button("Incluir")
                                                .on_hover_text("Só acrescenta ao launcher.toml, desativado; não baixa nem compila")
                                                .clicked()
                                            {
                                                acao = Some((1, it.repo.clone(), it.nome.clone()));
                                            }
                                        }
                                    }
                                    if ui.small_button("GitHub").clicked() {
                                        abrir_url(&it.url());
                                    }
                                });
                                // barra da nota, como no site, e as etapas embaixo (alcancadas acesas)
                                ui.add_space(4.0);
                                barra(ui, ui.available_width(), 12.0, it.nota.unwrap_or(0.0) as f32 / 100.0, AZUL);
                                ui.horizontal_wrapped(|ui| {
                                    for (i, (_, nome)) in ETAPAS.iter().enumerate() {
                                        let feita = it.etapas[i] > 0.0;
                                        let (r, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
                                        ui.painter().circle_filled(r.center(), 3.5, if feita { DESTAQUE } else { branco(0x40) });
                                        ui.label(RichText::new(*nome).size(12.0).color(if feita { TEXTO } else { CINZA }));
                                        ui.add_space(8.0);
                                    }
                                });
                                ui.add_space(4.0);
                                // tres barras: taxa de quadros, fidelidade e memoria
                                let fps = if gpu.is_empty() { it.fps } else { it.fps_gpu(&gpu).or(it.fps) };
                                let mem = match (it.vram, it.ram) {
                                    (Some(v), Some(r)) => format!("{v:.1} GB de vídeo | {r:.0} GB de RAM"),
                                    (Some(v), None) => format!("{v:.1} GB de vídeo"),
                                    _ => "–".into(),
                                };
                                let faixa = it.fps_faixa.map(|(a, b)| format!("{a:.1}–{b:.1} fps")).unwrap_or_default();
                                let trilhas = [
                                    ("Taxa de quadros", fps.map(|f| format!("{f:.1} fps")).unwrap_or("–".into()), it.barra_fps, faixa),
                                    (
                                        "Fidelidade gráfica",
                                        it.fidelidade.map(|f| format!("{:.0}%", f * 100.0)).unwrap_or("–".into()),
                                        it.barra_fid,
                                        String::new(),
                                    ),
                                    ("Uso de memória", mem, it.barra_mem, String::new()),
                                ];
                                let larg = (ui.available_width() - 4.0 * PASSO) / 3.0;
                                ui.horizontal_wrapped(|ui| {
                                    for (i, (nome, valor, frac, dica)) in trilhas.iter().enumerate() {
                                        if i > 0 {
                                            ui.add_space(0.0);
                                        }
                                        let resp = ui.allocate_ui_with_layout(vec2(larg, 34.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                            ui.set_width(larg);
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(RichText::new(*nome).size(12.0).color(TEXTO2));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(RichText::new(valor).size(12.0).color(SUAVE));
                                                });
                                            });
                                            barra(ui, larg, 5.0, *frac as f32, VIOLETA);
                                        });
                                        if !dica.is_empty() {
                                            resp.response.on_hover_text(dica);
                                        }
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    let quedas = it.quedas_h.map(|q| format!("{q:.2} quedas/h")).unwrap_or("– quedas/h".into());
                                    ui.label(
                                        RichText::new(format!("{} testadores · {} relatos · {quedas}", it.relatos, it.testadores)).size(12.0).color(CINZA),
                                    );
                                    let por: Vec<String> =
                                        it.por_gpu.iter().filter(|x| x.1 > 0).filter_map(|(g, _, f)| f.map(|f| format!("{g} {f:.1} fps"))).collect();
                                    if !por.is_empty() {
                                        ui.label(RichText::new(format!("· {}", por.join(" · "))).size(12.0).color(CINZA));
                                    }
                                });
                            });
                        ui.add_space(8.0);
                    }
                });
            });
        });

        match acao {
            Some((1, repo, nome)) => {
                self.incluir_port(&repo, if nome.is_empty() { None } else { Some(&nome) });
                if !self.cat_msg.1 {
                    self.cat_url.clear();
                }
            }
            Some((k, id, _)) => {
                let ativo = k == 2;
                self.cat_msg = match crate::catalogo::gravar_ativo(&self.raiz, &id, ativo) {
                    Ok(()) => {
                        self.recarregar_cfg();
                        (format!("Port \"{id}\" {}.", if ativo { "ativado: aparece em Jogar e nas atualizações" } else { "desativado" }), false)
                    }
                    Err(e) => (e, true),
                };
            }
            None => {}
        }
    }

    fn aba_desempenho(&mut self, ui: &mut egui::Ui) {
        let r = ui.max_rect();
        let alto = (r.height() * 0.42).clamp(160.0, 320.0);
        let cima = Rect::from_min_size(r.min, vec2(r.width(), alto));
        let baixo = Rect::from_min_max(pos2(r.min.x, cima.max.y + 16.0), r.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(cima), |ui| {
            cartao(ui, 18.0, |ui| {
                rotulo(ui, "MÉDIA POR PORT (PresentMon, sem o 1º minuto de carregamento)");
                ui.add_space(4.0);
                let mut res: Vec<Resumo> = Vec::new();
                let mut forks: Vec<String> = self.historico.iter().map(|h| h.fork.clone()).collect();
                forks.sort();
                forks.dedup();
                for f in forks {
                    let h: Vec<&fps::Partida> = self.historico.iter().filter(|x| x.fork == f).collect();
                    res.push(resumo(&h, &f));
                }
                egui::ScrollArea::both().id_salt("resumo").auto_shrink([false, false]).show(ui, |ui| {
                    tabela(
                        ui,
                        "t-resumo",
                        &["PORT", "PARTIDAS", "FPS MÉDIO", "1% LOW", "NA TELA (FG)", "MINUTOS", "ÚLTIMA"],
                        res.iter()
                            .map(|x| {
                                vec![
                                    x.port.clone(),
                                    x.partidas.to_string(),
                                    fmt1(x.fps),
                                    fmt1(x.low),
                                    fmt1(x.tela),
                                    format!("{:.0}", x.minutos),
                                    x.ultima.clone(),
                                ]
                            })
                            .collect(),
                        2,
                    );
                });
            });
        });
        ui.scope_builder(egui::UiBuilder::new().max_rect(baixo), |ui| {
            cartao(ui, 18.0, |ui| {
                rotulo(ui, "ÚLTIMAS PARTIDAS");
                ui.add_space(4.0);
                egui::ScrollArea::both().id_salt("partidas").auto_shrink([false, false]).show(ui, |ui| {
                    tabela(
                        ui,
                        "t-partidas",
                        &["DATA", "PORT", "MODO", "MIN", "FPS", "1% LOW", "TELA"],
                        self.historico
                            .iter()
                            .rev()
                            .take(60)
                            .map(|h| vec![h.data.clone(), h.fork.clone(), h.perfil.clone(), h.minutos.clone(), h.media.clone(), h.low.clone(), h.tela.clone()])
                            .collect(),
                        4,
                    );
                });
            });
        });
    }

    fn aba_manutencao(&mut self, ui: &mut egui::Ui, ocupado: Option<&str>, jogando: Option<&str>) {
        cartao(ui, 24.0, |ui| {
            rolagem("manutencao-pagina").show(ui, |ui| {
                let livre = ocupado.is_none() && jogando.is_none();
                let port = self.cfg.port(&self.sel).cloned();
                rotulo(ui, &format!("PORT SELECIONADO{}", port.as_ref().map(|p| format!(" ({})", p.nome)).unwrap_or_default()));
                ui.horizontal_wrapped(|ui| {
                    if let Some(port) = &port {
                        if botao(ui, "Atualizar e compilar", livre) {
                            self.rodar(Some(port.id.clone()), false);
                        }
                        if botao(ui, "Recompilar mesmo em dia", livre) {
                            self.rodar(Some(port.id.clone()), true);
                        }
                        if botao(ui, "Abrir pasta do port", true) {
                            abrir_pasta(&port.bin(&self.raiz));
                        }
                        if botao(ui, "Código-fonte", true) {
                            abrir_pasta(&port.fonte(&self.raiz));
                        }
                    }
                });
                rotulo(ui, "TODOS");
                ui.horizontal_wrapped(|ui| {
                    if botao(ui, "Verificar atualizações", livre) {
                        self.verificar_atualizacoes();
                    }
                });
                rotulo(ui, "CONFIGURAÇÕES: AO ABRIR O LAUNCHER");
                ui.vertical(|ui| {
                    let principal = self.cfg.principal().map(|x| x.nome.clone()).unwrap_or_else(|| "nenhum".into());
                    let mut avisar = self.cfg.so_avisar();
                    let antes = avisar;
                    ui.radio_value(&mut avisar, false, format!("Atualizar sozinho o launcher e o port principal ({principal}); os outros só aviso"));
                    ui.radio_value(&mut avisar, true, "Só avisar e abrir a janela para eu escolher");
                    if avisar != antes {
                        let v = if avisar { "avisar" } else { "principal" };
                        self.aviso = match crate::config::gravar_opcao(&self.raiz, "ao_abrir", &format!("\"{v}\"")) {
                            Ok(()) => {
                                self.cfg.ao_abrir = v.into();
                                "Configuração salva em config\\launcher.toml.".into()
                            }
                            Err(e) => format!("Não consegui salvar: {e}"),
                        };
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Port principal:");
                    let atual = self.cfg.principal().map(|x| x.id.clone()).unwrap_or_default();
                    let mut esc = atual.clone();
                    let nome = self.cfg.port(&atual).map(|x| x.nome.clone()).unwrap_or_else(|| "nenhum".into());
                    egui::ComboBox::from_id_salt("port_principal").selected_text(nome).show_ui(ui, |ui| {
                        for p in self.cfg.ativos() {
                            ui.selectable_value(&mut esc, p.id.clone(), p.nome.as_str());
                        }
                    });
                    if esc != atual {
                        self.aviso = match crate::config::gravar_principal(&self.raiz, &esc) {
                            Ok(()) => {
                                for p in self.cfg.ports.iter_mut() {
                                    p.principal = p.id == esc;
                                }
                                "Port principal salvo em config\\launcher.toml.".into()
                            }
                            Err(e) => format!("Não consegui salvar: {e}"),
                        };
                    }
                });
                ui.label(RichText::new("O principal é o que atualiza sozinho ao abrir e serve de modelo para os ports incluídos.").size(12.0).color(SUAVE));
                rotulo(ui, "PASTAS");
                ui.horizontal_wrapped(|ui| {
                    let jogo = self.cfg.jogo(&self.raiz).and_then(|j| j.parent().map(|p| p.to_path_buf()));
                    if botao(ui, "Jogo", jogo.is_some()) {
                        abrir_pasta(jogo.as_ref().unwrap());
                    }
                    for (nome, rel) in [
                        ("Ports", "fontes"),
                        ("Saves", r"dados\saves"),
                        ("Medições de fps", r"dados\fps"),
                        ("Backups", "dados"),
                        ("Configuração", "config"),
                        ("Runtime Xbox", ""),
                    ] {
                        if botao(ui, nome, true) {
                            abrir_pasta(&self.raiz.0.join(rel));
                        }
                    }
                });
                rotulo(ui, "LAUNCHER");
                ui.horizontal_wrapped(|ui| {
                    if botao(ui, "Criar atalhos", true) {
                        self.aviso = criar_atalhos().unwrap_or_else(|e| format!("atalhos: {e}"));
                    }
                    if botao(ui, "Desinstalar Syncthing", livre) {
                        let arq = self.raiz.0.join(r"arquivo\syncthing");
                        let jogo = self.cfg.jogo(&self.raiz).and_then(|j| j.parent().map(|p| p.to_path_buf()));
                        self.aviso = "Desinstalando o Syncthing; o resultado aparece no registro abaixo.".into();
                        std::thread::spawn(move || desinstalar_syncthing(&arq, jogo.as_deref()));
                    }
                });
                ui.add_space(4.0);
                egui::Frame::new().fill(branco(0x0D)).stroke(Stroke::new(1.0, borda())).corner_radius(12).inner_margin(egui::Margin::symmetric(16, 12)).show(
                    ui,
                    |ui| {
                        ui.set_width(ui.available_width());
                        rotulo(ui, "TOKEN DO GITHUB (OPCIONAL, SÓ LEITURA)");
                        ui.label(RichText::new(if self.tem_token {
                    "Guardado no Gerenciador de Credenciais do Windows."
                } else {
                    "Nenhum, e não precisa: o launcher se atualiza sozinho pelo repositório público. O token só aumenta o limite de consultas ao GitHub."
                }).color(SUAVE));
                        ui.horizontal_wrapped(|ui| {
                            ui.add(egui::TextEdit::singleline(&mut self.token).password(true).hint_text("colar o token aqui").desired_width(300.0));
                            if botao(ui, "Salvar token", !self.token.trim().is_empty()) {
                                self.aviso = match cofre::gravar(&self.token) {
                                    Ok(()) => "Token salvo no Gerenciador de Credenciais do Windows.".into(),
                                    Err(e) => e,
                                };
                                self.token.clear();
                                self.tem_token = cofre::ler().is_some();
                                *self.teste_token.lock().unwrap() = None;
                            }
                            let testando = self.teste_token.lock().unwrap().as_deref() == Some("testando...");
                            let pode = (self.tem_token || !self.token.trim().is_empty()) && !testando;
                            if botao(ui, "Testar token", pode) {
                                let token = if self.token.trim().is_empty() { cofre::ler().unwrap_or_default() } else { self.token.trim().to_string() };
                                let (saida, url, ctx) = (self.teste_token.clone(), self.cfg.launcher.repo.clone(), ui.ctx().clone());
                                *saida.lock().unwrap() = Some("testando...".into());
                                std::thread::spawn(move || {
                                    let r = cofre::testar(&token, &url).unwrap_or_else(|e| e);
                                    *saida.lock().unwrap() = Some(r);
                                    ctx.request_repaint();
                                });
                            }
                            if botao(ui, "Apagar token", self.tem_token) {
                                cofre::apagar();
                                self.tem_token = false;
                                *self.teste_token.lock().unwrap() = None;
                                self.aviso = "Token removido do Gerenciador de Credenciais.".into();
                            }
                            if let Some(r) = self.teste_token.lock().unwrap().clone() {
                                let cor = if r == "ok" {
                                    SUCESSO
                                } else if r == "testando..." {
                                    SUAVE
                                } else {
                                    ERRO
                                };
                                ui.label(RichText::new(r).color(cor));
                            }
                        });
                        ui.label(RichText::new("Como criar o token: aba Como usar > Token do GitHub.").size(12.0).color(SUAVE));
                    },
                );
                ui.add_space(8.0);
                egui::Frame::new().fill(ELEVADO).corner_radius(10).inner_margin(14).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("log").max_height(240.0).stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                        for l in util::linhas_log() {
                            ui.label(RichText::new(l).monospace().size(12.0).color(SUAVE));
                        }
                    });
                });
            });
        });
    }

    fn aba_ajuda(&mut self, ui: &mut egui::Ui) {
        cartao(ui, 28.0, |ui| {
            rolagem("ajuda").show(ui, |ui| {
                for (t, linhas) in [
                    ("Jogar", vec![
                        "Escolha um tile da biblioteca em Jogar e clique em ▶ JOGAR. O modo de tela segue Configurações do jogo.",
                        "No controle, o cursor some sozinho; mexa o mouse e ele volta. A tela não apaga enquanto joga.",
                        "Os saves são copiados antes e depois de cada partida (backup em dados\\backup-saves).",
                        "O larp traduz shaders e aquece os pipelines conhecidos antes de liberar o menu. Depois de uma build nova, é normal demorar mais.",
                        "Pré-carregar shaders e pipelines também prepara variantes extras. O cache aprende conforme você joga; shaders inéditos ainda podem causar engasgos.",
                    ]),
                    ("Atualizações", vec![
                        "Ao abrir, o launcher confere a si mesmo e cada port no repositório original (públicos, sem token), baixa o código-fonte, compila e instala.",
                        "Se a compilação falhar, a versão anterior continua instalada. Nada de binário pronto.",
                        "As estrelas acendem com os ports atualizados nesta abertura.",
                    ]),
                    ("Desempenho", vec!["Cada partida é medida com o PresentMon; a aba Desempenho mostra a média por port e as últimas partidas."]),
                    ("Token do GitHub (opcional)", vec![
                        "Não é preciso: o launcher se atualiza sozinho pelo repositório público, sem token.",
                        "Só se o GitHub reclamar de limite de consultas: crie um token fine-grained (Settings > Developer settings > Fine-grained tokens), só do repositório runtimexbox-launcher, Contents: Read-only, validade de 90 dias, e salve em Manutenção > Token do GitHub > Salvar > Testar.",
                        "O token fica no Gerenciador de Credenciais do Windows e só vai no cabeçalho Authorization das chamadas ao GitHub. Não cole em chat, e-mail nem arquivo.",
                    ]),
                    ("Co-op (opcional)", vec![
                        "Aba Co-op: compile o LDR Menu uma vez (do código-fonte), ligue-o no port, crie a sala e mande o convite RX1-... ao amigo; ele cola em Entrar.",
                        "Cada um clica em Jogar e carrega o próprio modo história. No jogo: F4 (controle: RB + seta para a esquerda) > Co-op.",
                        "A ligação é direta entre os PCs (VPN como ZeroTier/Radmin/Tailscale, ou porta UDP liberada no roteador do anfitrião). Os PCs veem o IP um do outro.",
                    ]),
                    ("Configurações do jogo", vec![
                        "Controle, modo de tela, resolução, limite de fps, DLSS, painel de desempenho, mouse e tela acordada: aba Configurações do jogo, por port.",
                        "Ficam em config\\launcher.toml [port.ajustes]. Escolha PC Rian ou PC Henrik e clique em Salvar. Uma edição manual muda o perfil para Personalizado. Mudanças valem na próxima abertura do jogo.",
                    ]),
                ] {
                    ui.label(semi(t, 18.0).color(DESTAQUE));
                    for l in linhas {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("•").color(DESTAQUE));
                            ui.label(l);
                        });
                    }
                    ui.add_space(10.0);
                }
            });
        });
    }

    /// Tela "Configuracoes do jogo": como o port abre, salvo em [port.ajustes] do launcher.toml.
    fn aba_ajustes(&mut self, ui: &mut egui::Ui, jogando: Option<&str>) {
        use crate::config::{Ajustes, PerfilPc};
        let Some(port) = self.cfg.port(&self.sel).cloned().or_else(|| self.cfg.ativos().next().cloned()) else {
            cartao(ui, 28.0, |ui| ui.label("Nenhum port na configuração."));
            return;
        };
        if self.ajuste.as_ref().is_none_or(|(id, _)| *id != port.id) {
            self.ajuste = Some((port.id.clone(), port.ajustes_efetivos()));
            self.ajuste_msg = (String::new(), false);
        }
        let salvo = port.ajustes_efetivos();
        let larp = port.usa_larp();
        let aberto = jogando.is_some() || self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed);
        cartao(ui, 24.0, |ui| {
            rolagem("ajustes-pagina").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(semi("Configurações do jogo", 26.0).color(TEXTO));
                    ui.label(RichText::new("Como o jogo abre neste port. Vale a partir da próxima vez que ele abrir.").color(SUAVE));
                });
            });
            ui.add_space(6.0);
            rotulo(ui, "PORT");
            largura_chips(ui);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(ESPACO_CHIP, ESPACO_CHIP);
                for p in self.cfg.ativos().cloned().collect::<Vec<_>>() {
                    let sel = p.id == port.id;
                    if chip_sel(ui, sel, &p.nome) && !sel {
                        self.sel = p.id.clone();
                    }
                }
            });
            ui.add_space(8.0);
            let a = &mut self.ajuste.as_mut().unwrap().1;
            grupo(ui, "PERFIL DE HARDWARE", "Um preset aplica ajustes graficos a este port. Alteracoes manuais viram Personalizado; clique em Salvar para gravar.", |ui| {
                ui.add_enabled_ui(larp, |ui| {
                    for (perfil, texto) in [
                        (PerfilPc::Rian, "PC Rian · RTX 5060 Ti 16 GB · Xeon E5-2680 v4 · 32 GB"),
                        (PerfilPc::Henrik, "PC Henrik · RTX 3050 8 GB · Ryzen 5 5500 · 32 GB"),
                        (PerfilPc::Personalizado, "Personalizado"),
                    ] {
                        if chip_sel(ui, a.perfil_pc == perfil, texto) {
                            a.aplicar_perfil(perfil);
                        }
                    }
                });
            });
            let antes = a.clone();
            grupo(ui, "MENOS ENGASGOS", "LARP_QUAD_PREWARM, LARP_PRELOAD_THREADS, LARP_PIPELINE_BLOBS_MEMORY_MB. A memoria abaixo e RAM, nao VRAM. A precarga normal do port continua quando o extra esta desligado.", |ui| {
                ui.vertical(|ui| {
                    controle_precarga(ui, a, larp);
                    ui.add_enabled_ui(larp, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Threads (0 = automático)");
                            ui.add(egui::DragValue::new(&mut a.threads_precarga).range(0..=32));
                            ui.label("Cache de blobs na RAM");
                            ui.add(egui::DragValue::new(&mut a.blobs_memoria_mb).range(0..=4096).speed(64.0).suffix(" MB"));
                        });
                    });
                });
            });
            ui.scope(|ui| {
                let n = colunas(ui.available_width(), 3);
                ui.columns(n, |c| {
                    // 3 colunas largas; 2 ou 1 em janela estreita (os blocos descem para baixo)
                    let (ie, im, id) = match n { 3 => (0, 1, 2), 2 => (0, 1, 1), _ => (0, 0, 0) };
                    if larp {
                        grupo(&mut c[ie], "CONSOLE", "larp run --console", |ui| {
                            chip(ui, &mut a.console, "series-x".to_string(), "Series X · até 4K");
                            chip(ui, &mut a.console, "series-s".to_string(), "Series S (1080p, mais leve)");
                        });
                        grupo(&mut c[ie], "CONTROLE / BOTÕES NA TELA", "LARP_PROMPTS", |ui| {
                            for (v, t) in [("playstation", "PlayStation"), ("xbox", "Xbox"), ("keys", "Teclado e mouse")] {
                                chip(ui, &mut a.controle, v.to_string(), t);
                            }
                        });
                        grupo(&mut c[ie], "MODO DE TELA", "LARP_DISPLAY_MODE, LARP_BORDERLESS_EXACT", |ui| {
                            chip(ui, &mut a.tela, "borderless".to_string(), "Tela cheia sem borda");
                            chip(ui, &mut a.tela, "windowed".to_string(), "Janela");
                        });
                        grupo(&mut c[ie], "RESOLUÇÃO DE SAÍDA", "LARP_RESOLUTION", |ui| {
                            if a.console == "series-s" {
                                // Series S sai sempre em 1080p (o larp ignora 1440p e 4K nele).
                                ui.add_enabled_ui(false, |ui| chip(ui, &mut "1080p".to_string(), "1080p".to_string(), "1080p (fixa no Series S)"));
                            } else {
                                for (v, t) in [("4k", "4K (padrão do Series X)"), ("1440p", "1440p (menos VRAM)"), ("1080p", "1080p")] {
                                    chip(ui, &mut a.resolucao, v.to_string(), t);
                                }
                            }
                        });
                        grupo(&mut c[im], "LIMITE DE FPS (1 A 1000)", "LARP_FRAME_RATE", |ui| {
                            for n in [60u32, 100, 144] {
                                if chip_sel(ui, a.fps == n, &format!("{n} fps")) {
                                    a.fps = n;
                                }
                            }
                            let cw = ui.data(|d| d.get_temp::<f32>(id_chip())).unwrap_or(CHIP_MIN);
                            ui.add_sized(vec2(cw, ALTURA_CHIP), egui::DragValue::new(&mut a.fps).range(1..=1000).speed(1.0).prefix("outro: ").suffix(" fps"));
                        });
                        grupo(&mut c[im], "DLSS (ESCALA DE RENDER)", "LARP_UPSCALER, LARP_UPSCALER_SCALE", |ui| {
                            // resolucao interna de cada escala, a partir da saida escolhida (Series S sai sempre em 1080p)
                            let saida = crate::config::tamanho_saida(if a.console == "series-s" { "1080p" } else { &a.resolucao }).to_string();
                            let (sw, sh) = saida.split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))).unwrap_or((0.0, 0.0));
                            chip(ui, &mut a.dlss, false, "Desligado");
                            for (v, t) in [("quality", "Qualidade"), ("balanced", "Equilibrado"), ("performance", "Desempenho")] {
                                let sel = a.dlss && a.escala == v;
                                let k: f32 = crate::config::escala_numero(v).parse().unwrap_or(1.0);
                                let t = if sw > 0.0 { format!("{t} · {}x{}", (sw * k).round(), (sh * k).round()) } else { t.to_string() };
                                if chip_sel(ui, sel, &t) {
                                    a.dlss = true;
                                    a.escala = v.to_string();
                                }
                            }
                            ui.label(RichText::new(format!("Resolução interna; o DLSS sobe para a saída {saida}.")).size(12.0).color(SUAVE));
                        });
                        grupo(&mut c[im], "GERAÇÃO DE QUADROS (FRAME GEN)", "LARP_FRAME_GENERATION, LARP_FRAME_GENERATOR=dlss", |ui| {
                            ui.add_enabled_ui(a.dlss, |ui| {
                                for (v, t) in [("off", "Desligada"), ("2x", "2x"), ("3x", "3x"), ("4x", "4x")] {
                                    chip(ui, &mut a.frame_gen, v.to_string(), t);
                                }
                            });
                            if !a.dlss {
                                ui.label(RichText::new("Precisa do DLSS ligado.").color(SUAVE));
                            }
                        });
                        grupo(&mut c[im], "RAY TRACING", "LARP_RT", |ui| {
                            chip(ui, &mut a.rt, true, "Ligado (hardware)");
                            chip(ui, &mut a.rt, false, "Desligado (mais fps)");
                        });
                        grupo(&mut c[im], "PAINEL DE DESEMPENHO", "LARP_PERF_OVERLAY, LARP_PERF_COMPACT, LARP_PANEL_CORNER", |ui| {
                            chip(ui, &mut a.painel, true, "Compacto, canto superior direito");
                            chip(ui, &mut a.painel, false, "Desligado");
                        });
                    } else {
                        c[ie].label(RichText::new(format!("{} tem ajustes gráficos próprios: aqui só valem as opções de mouse e tela acordada.", port.nome)).color(SUAVE));
                    }

                    grupo(&mut c[id], "MOUSE", "launcher: esconder_cursor_seg", |ui| {
                        ui.checkbox(&mut a.esconder_mouse, "Esconder o mouse ao jogar com controle");
                    });
                    grupo(&mut c[id], "TELA", "launcher: SetThreadExecutionState", |ui| {
                        ui.checkbox(&mut a.tela_acordada, "Manter a tela acordada enquanto joga");
                    });
                    if larp {
                        grupo(&mut c[id], "LDR MENU (CO-OP)", "LAUNCHERDORAFA_MODS, LAUNCHERDORAFA_MODMENU", |ui| {
                            ui.checkbox(&mut a.ldr_menu, "Abrir o jogo com o LDR Menu (F4 no jogo; aba Co-op)");
                        });
                    }
                });
            });
            a.marcar_personalizado_se_mudou(&antes);
            let a = self.ajuste.as_ref().unwrap().1.clone();
            let mudou = a != salvo || port.ajustes.is_none();
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if botao_principal(ui, "Salvar", mudou).clicked() {
                    self.ajuste_msg = match crate::config::gravar_ajustes(&self.raiz, &port.id, &a) {
                        Ok(()) => {
                            if let Some(p) = self.cfg.ports.iter_mut().find(|p| p.id == port.id) {
                                p.ajustes = Some(a.clone());
                            }
                            let quando = if aberto { "O jogo está aberto: vale na próxima vez que ele abrir (o launcher não reinicia o jogo)." } else { "Vale na próxima vez que o jogo abrir." };
                            (format!("Salvo em config\\launcher.toml [port.ajustes]. {quando}"), false)
                        }
                        Err(e) => (format!("Não salvei: {e}"), true),
                    };
                }
                ui.add_space(8.0);
                if botao(ui, "Restaurar padrão do Rian", larp && a != Ajustes::padrao_rian()) {
                    self.ajuste.as_mut().unwrap().1.aplicar_perfil(PerfilPc::Rian);
                    self.ajuste_msg = ("Padrão do Rian na tela; clique em Salvar para gravar.".into(), false);
                }
                if botao(ui, "Desfazer", a != salvo) {
                    self.ajuste.as_mut().unwrap().1 = salvo.clone();
                    self.ajuste_msg = (String::new(), false);
                }
            });
            ui.add_space(PASSO);
            {
                let (m, erro) = &self.ajuste_msg;
                if !m.is_empty() {
                    ui.label(RichText::new(m).color(if *erro { ERRO } else { SUCESSO }));
                } else if aberto {
                    ui.label(RichText::new("Jogo aberto: o que salvar agora vale na próxima vez que ele abrir.").color(OURO));
                }
            }
          });
        });
    }

    fn aba_coop(&mut self, ui: &mut egui::Ui, jogando: Option<&str>) {
        use crate::coop::{Convite, Fase, Papel, Sala};
        use std::sync::atomic::Ordering;
        if let Some(m) = self.ldr_msg.lock().unwrap().take() {
            self.coop_msg = m;
        }
        let status = self.sala.as_ref().map(|s| s.ver());
        if self.sala.is_some() || self.ldr_rodando.load(Ordering::SeqCst) || self.remoto_rodando.load(Ordering::SeqCst) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        let aberto = jogando.is_some() || self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed);
        let pronto = crate::ldr::pronto(&self.raiz);
        let compilando = self.ldr_rodando.load(Ordering::SeqCst);
        cartao(ui, 26.0, |ui| {
            ui.label(semi("Co-op", 26.0).color(TEXTO));
            ui.label(
                RichText::new(
                    "Opcional. Até 4 amigos no mesmo mapa, cada um no seu modo história, com o LDR Menu no jogo. Ligação direta entre os PCs, sem servidor.",
                )
                .color(SUAVE),
            );
            ui.add_space(8.0);
            rolagem("coop").show(ui, |ui| {
                ui.columns(colunas(ui.available_width(), 2), |c| {
                    let (ie, id) = if c.len() == 2 { (0, 1) } else { (0, 0) };

                    // 1) o mod
                    grupo(&mut c[ie], "1. LDR MENU (O MOD DO CO-OP)", "fontes\\ldr-menu -> mods\\ldr-menu (RParagon/Launcher-do-rafa, GPL-3.0)", |ui| {
                        ui.vertical(|ui| {
                            match &pronto {
                                Some(c) => ui.label(RichText::new(format!("Compilado do código-fonte (commit {}).", c.get(..9).unwrap_or(c))).color(SUCESSO)),
                                None => ui.label(RichText::new("Ainda não compilado. Na primeira vez baixa o código (só as pastas do mod), o Haxe oficial e as dependências do Rust: uns minutos.").color(SUAVE)),
                            };
                            ui.add_space(4.0);
                            let texto = if compilando { "Compilando..." } else if pronto.is_some() { "Recompilar o LDR Menu" } else { "Preparar o LDR Menu" };
                            if botao(ui, texto, !compilando && !aberto) {
                                self.preparar_ldr();
                            }
                            if aberto {
                                ui.label(RichText::new("Jogo aberto: compile depois de fechar.").color(OURO));
                            }
                            ui.add_space(6.0);
                            ui.label(RichText::new("Ligado por port (o jogo abre com o mod; desligado, o mod sai da pasta do port):").color(SUAVE));
                            for p in self.cfg.ativos().filter(|p| p.usa_larp()).cloned().collect::<Vec<_>>() {
                                let mut aj = p.ajustes_efetivos();
                                if ui.checkbox(&mut aj.ldr_menu, format!("{}", p.nome)).changed() {
                                    aj.perfil_pc = crate::config::PerfilPc::Personalizado;
                                    self.coop_msg = match crate::config::gravar_ajustes(&self.raiz, &p.id, &aj) {
                                        Ok(()) => {
                                            if let Some(x) = self.cfg.ports.iter_mut().find(|x| x.id == p.id) {
                                                x.ajustes = Some(aj.clone());
                                            }
                                            self.ajuste = None;
                                            let q = if aberto { " Vale na próxima vez que o jogo abrir." } else { "" };
                                            (format!("LDR Menu {} no {}.{q}", if aj.ldr_menu { "ligado" } else { "desligado" }, p.nome), false)
                                        }
                                        Err(e) => (format!("Não salvei: {e}"), true),
                                    };
                                }
                            }
                        });
                    });

                    // 2) a sala
                    grupo(&mut c[ie], "2. SALA", "dados\\coop.json (nome e porta)", |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Seu nome no jogo:");
                                ui.add_enabled(self.sala.is_none(), egui::TextEdit::singleline(&mut self.coop_prefs.nome).desired_width(180.0).char_limit(24));
                            });
                            match &status {
                                None => {
                                    ui.add_space(6.0);
                                    ui.label(RichText::new("Criar (você é o anfitrião)").strong());
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Porta UDP:");
                                        ui.add(egui::DragValue::new(&mut self.coop_prefs.porta).range(1024..=65535));
                                        ui.label("IP público (opcional):");
                                        ui.add(egui::TextEdit::singleline(&mut self.coop_prefs.ip_publico).desired_width(130.0).hint_text("só com a porta liberada"));
                                    });
                                    if botao_principal(ui, "Criar sala", true).clicked() {
                                        let ip = self.coop_prefs.ip_publico.trim();
                                        let ip_publico = if ip.is_empty() { Ok(None) } else { ip.parse().map(Some).map_err(|_| format!("IP público inválido: {ip}")) };
                                        self.coop_msg = match ip_publico.and_then(|ip_publico| {
                                            Sala::iniciar(Papel::Anfitriao { porta: self.coop_prefs.porta, ip_publico }, &self.coop_prefs.nome, crate::coop::NOME_MEMORIA)
                                        }) {
                                            Ok(s) => {
                                                self.sala = Some(s);
                                                crate::coop::salvar_prefs(&self.raiz, &self.coop_prefs);
                                                ("Sala criada: copie o convite e mande para os amigos. Se o Windows perguntar, permita o RuntimeXbox na rede.".into(), false)
                                            }
                                            Err(e) => (e, true),
                                        };
                                    }
                                    ui.add_space(8.0);
                                    ui.label(RichText::new("Entrar (cole o convite do amigo)").strong());
                                    ui.add(egui::TextEdit::multiline(&mut self.coop_convite).desired_rows(2).desired_width(f32::INFINITY).hint_text("RX1-..."));
                                    if botao_principal(ui, "Entrar", !self.coop_convite.trim().is_empty()).clicked() {
                                        self.coop_msg = match Convite::ler(&self.coop_convite)
                                            .and_then(|c| Sala::iniciar(Papel::Convidado(c), &self.coop_prefs.nome, crate::coop::NOME_MEMORIA))
                                        {
                                            Ok(s) => {
                                                self.sala = Some(s);
                                                crate::coop::salvar_prefs(&self.raiz, &self.coop_prefs);
                                                ("Procurando o anfitrião...".into(), false)
                                            }
                                            Err(e) => (e, true),
                                        };
                                    }
                                }
                                Some(st) => {
                                    let (fase, cor) = match st.fase {
                                        Fase::Anfitriao => ("Você é o anfitrião: a sala está aberta neste PC.", SUCESSO),
                                        Fase::Entrando => ("Procurando o anfitrião (tenta a cada segundo)...", OURO),
                                        Fase::NaSala => ("Na sala.", SUCESSO),
                                        Fase::SemResposta => ("Sem resposta do anfitrião há mais de 10 s; tentando de novo...", OURO),
                                        Fase::Fora => ("Fora da sala.", SUAVE),
                                    };
                                    ui.label(RichText::new(fase).color(cor));
                                    ui.label(RichText::new(format!("Código da sala: {}  (o mesmo aparece no jogo e no PC dos amigos)", st.codigo)).monospace());
                                    if let Some(a) = &st.aviso {
                                        ui.label(RichText::new(a).color(ERRO));
                                    }
                                    if !st.convite.is_empty() {
                                        ui.add_space(4.0);
                                        ui.label(RichText::new(&st.convite).monospace().size(13.0).color(TEXTO));
                                        if botao(ui, "Copiar convite", true) {
                                            ui.ctx().copy_text(st.convite.clone());
                                            self.coop_msg = ("Convite copiado. Mande só para quem você conhece.".into(), false);
                                        }
                                    }
                                    ui.add_space(4.0);
                                    for j in &st.jogadores {
                                        let quem = if j.eu { format!("{} (você)", j.nome) } else { j.nome.clone() };
                                        let papel = if j.lugar == 0 { " · anfitrião" } else { "" };
                                        let jogo = if j.jogo { "no jogo com o LDR Menu" } else { "fora do jogo" };
                                        ui.label(RichText::new(format!("• {quem}{papel} — {jogo}")).color(if j.jogo { SUCESSO } else { TEXTO }));
                                    }
                                    if !st.jogo_vivo {
                                        ui.label(RichText::new("Abra o jogo com o LDR Menu ligado (Jogar). O launcher precisa ficar aberto durante a partida.").color(SUAVE));
                                    }
                                    ui.add_space(4.0);
                                    if botao(ui, "Sair da sala", true) {
                                        self.sala = None;
                                        self.coop_msg = ("Você saiu da sala.".into(), false);
                                    }
                                }
                            }
                            let (m, erro) = &self.coop_msg;
                            if !m.is_empty() {
                                ui.add_space(4.0);
                                ui.label(RichText::new(m).color(if *erro { ERRO } else { SUCESSO }));
                            }
                        });
                    });

                    // 3) jogar remoto: o jogo roda num PC e e transmitido para o outro
                    grupo(&mut c[ie], "3. JOGAR REMOTO (STREAMING)", "Sunshine no anfitrião, Moonlight no convidado (LizardByte e Moonlight, código aberto, via winget)", |ui| {
                        ui.vertical(|ui| {
                            let ocupado = self.remoto_rodando.load(Ordering::SeqCst);
                            ui.label(RichText::new("O jogo roda no PC do anfitrião e aparece na tela do convidado: o convidado não baixa o jogo, só o launcher. Uma pessoa joga por vez.").color(SUAVE));
                            ui.add_space(4.0);
                            ui.label(RichText::new("Neste PC é o anfitrião (tem o jogo)").strong());
                            ui.horizontal_wrapped(|ui| {
                                if botao(ui, "Preparar este PC para receber", !ocupado) {
                                    self.remoto_tarefa("Instalando e configurando o Sunshine (aceite o pedido do Windows)...", crate::remoto::preparar_anfitriao);
                                }
                                if botao(ui, "Abrir painel do Sunshine", crate::remoto::sunshine().is_some()) {
                                    abrir_url(crate::remoto::PAINEL);
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new("Neste PC é o convidado (joga no PC do outro)").strong());
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Endereço do anfitrião:");
                                let r = ui.add(egui::TextEdit::singleline(&mut self.remoto_host).desired_width(170.0).hint_text("IP ou nome (Tailscale)"));
                                if r.lost_focus() && self.remoto_host.trim() != self.cfg.remoto_host {
                                    let h = self.remoto_host.trim().to_string();
                                    if h.chars().all(|c| c.is_ascii_alphanumeric() || ".-:[]".contains(c)) {
                                        if crate::config::gravar_opcao(&self.raiz, "remoto_host", &format!("\"{h}\"")).is_ok() {
                                            self.cfg.remoto_host = h;
                                        }
                                    }
                                }
                            });
                            let tem_ml = crate::remoto::moonlight().is_some();
                            let host = self.remoto_host.trim().to_string();
                            ui.horizontal_wrapped(|ui| {
                                if botao(ui, if tem_ml { "Moonlight instalado" } else { "Instalar o Moonlight" }, !ocupado && !tem_ml) {
                                    self.remoto_tarefa("Instalando o Moonlight...", crate::remoto::preparar_convidado);
                                }
                                if botao(ui, "Parear", tem_ml && !host.is_empty()) {
                                    let pin = crate::remoto::novo_pin();
                                    *self.remoto_msg.lock().unwrap() = match crate::remoto::parear(&host, &pin) {
                                        Ok(()) => (format!("PIN {pin}: no PC anfitrião, abra o painel do Sunshine > PIN e digite {pin}. Só uma vez por PC."), false),
                                        Err(e) => (e, true),
                                    };
                                    self.remoto_pin = pin;
                                }
                            });
                            if botao_principal(ui, "Jogar no PC do anfitrião", tem_ml && !host.is_empty()).clicked() {
                                *self.remoto_msg.lock().unwrap() = match crate::remoto::jogar(&host) {
                                    Ok(()) => ("Abrindo a transmissão. O jogo abre sozinho no PC anfitrião (port principal).".into(), false),
                                    Err(e) => (e, true),
                                };
                            }
                            ui.label(RichText::new("Fora de casa: os dois PCs no Tailscale e o endereço 100.x do anfitrião. Precisa de uns 20 Mbps de upload no anfitrião.").size(12.0).color(SUAVE));
                            let (m, erro) = self.remoto_msg.lock().unwrap().clone();
                            if !m.is_empty() {
                                ui.label(RichText::new(m).color(if erro { ERRO } else { SUCESSO }));
                            }
                        });
                    });

                    // tutorial, ligacao e privacidade
                    grupo(&mut c[id], "COMO JOGAR", "", |ui| {
                        ui.vertical(|ui| {
                            for l in [
                                "1. Compile o LDR Menu (uma vez) e ligue-o no port. Os amigos fazem o mesmo no launcher deles.",
                                "2. Um cria a sala e manda o convite RX1-... (WhatsApp ou Discord). Os outros colam em Entrar.",
                                "3. Cada um clica em Jogar e carrega o próprio modo história.",
                                "4. No jogo: F4 (controle: RB + seta para a esquerda) > Co-op > o nome do amigo: ir até ele, pegar carona ou marcar no mapa.",
                                "O amigo só aparece a menos de 150 m; nas cenas da história ele some e volta depois.",
                                "O launcher fica aberto (minimizado) durante a partida: é ele que liga o jogo à sala.",
                            ] {
                                ui.label(l);
                            }
                        });
                    });
                    grupo(&mut c[id], "LIGAÇÃO ENTRE OS PCS", "", |ui| {
                        ui.vertical(|ui| {
                            ui.label("Sem servidor: os amigos falam direto com o PC do anfitrião (UDP, cifrado com a chave do convite).");
                            ui.label("• Mais fácil: todos na mesma VPN (ZeroTier, Radmin VPN ou Tailscale). O convite já leva o IP da VPN.");
                            ui.label(format!("• Sem VPN: o anfitrião libera a porta UDP {} no roteador para este PC e informa o IP público antes de criar a sala.", self.coop_prefs.porta));
                            ui.label("• Na primeira vez o Firewall do Windows pergunta: clique em Permitir (rede privada).");
                            ui.label("• Quem tem a melhor internet cria a sala.");
                        });
                    });
                    egui::Frame::new()
                        .fill(ELEVADO)
                        .stroke(Stroke::new(1.0, OURO))
                        .corner_radius(12)
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(&mut c[id], |ui| {
                            ui.set_width(ui.available_width());
                            rotulo(ui, "PRIVACIDADE");
                            ui.label("O anfitrião e os amigos veem o IP um do outro (o convite leva os IPs do anfitrião). Mande o convite só para quem você conhece; quem tem o convite entra na sala enquanto ela estiver aberta.");
                        });
                });
            });
        });
    }

    /// roda uma etapa do Jogar remoto (instalacao via winget) fora da tela
    fn remoto_tarefa(&mut self, aviso: &str, f: fn() -> Result<String, String>) {
        use std::sync::atomic::Ordering;
        if self.remoto_rodando.swap(true, Ordering::SeqCst) {
            return;
        }
        *self.remoto_msg.lock().unwrap() = (aviso.into(), false);
        let (rodando, msg) = (self.remoto_rodando.clone(), self.remoto_msg.clone());
        std::thread::spawn(move || {
            let r = f();
            *msg.lock().unwrap() = match r {
                Ok(m) => (m, false),
                Err(e) => (e, true),
            };
            rodando.store(false, Ordering::SeqCst);
        });
    }

    fn preparar_ldr(&mut self) {
        use std::sync::atomic::Ordering;
        if self.ldr_rodando.swap(true, Ordering::SeqCst) {
            return;
        }
        let (r, rodando, msg) = (self.raiz.clone(), self.ldr_rodando.clone(), self.ldr_msg.clone());
        let f = self.p.lock().unwrap().ferramentas.clone();
        self.coop_msg = ("Compilando o LDR Menu (acompanhe no log da aba Manutenção)...".into(), false);
        std::thread::spawn(move || {
            let git = f.as_ref().map(|f| f.git.clone()).filter(|g| !g.as_os_str().is_empty()).unwrap_or_else(|| "git".into());
            let cargo = f.as_ref().map(|f| f.cargo.clone()).filter(|c| !c.as_os_str().is_empty()).unwrap_or_else(|| util::cargo_bin().join("cargo.exe"));
            let r2 = match crate::ldr::preparar(&r, &git, &cargo) {
                Ok(m) => (m, false),
                Err(e) => {
                    util::log(format!("LDR Menu: {e}"));
                    (format!("LDR Menu não compilou: {e}"), true)
                }
            };
            *msg.lock().unwrap() = Some(r2);
            rodando.store(false, Ordering::SeqCst);
        });
    }

    fn verificar_atualizacoes(&mut self) {
        let (c, r, pp) = (self.cfg.clone(), self.raiz.clone(), self.p.clone());
        pp.lock().unwrap().erro = None;
        std::thread::spawn(move || {
            if !crate::checar_tudo(&c, &r, &pp).is_empty() {
                pp.lock().unwrap().janela = true;
            }
        });
    }

    /// Janela "Atualizacoes disponiveis": o que mudou em cada item e caixas para escolher.
    fn janela_atualizacoes(&mut self, ctx: &egui::Context, checagem: &[crate::ports::Checagem], livre: bool) {
        let quadro = egui::Frame::new().fill(SUPERFICIE).stroke(Stroke::new(1.0, LINHA)).corner_radius(16).inner_margin(26);
        let mut fechar = false;
        let mut atualizar = false;
        let r = egui::Modal::new(egui::Id::unique("janela-atualizacoes")).frame(quadro).show(ctx, |ui| {
            ui.set_width(660.0);
            ui.label(semi("Atualizações", 24.0).color(TEXTO));
            let novas = checagem.iter().filter(|c| c.novidade).count();
            ui.label(
                RichText::new(if novas == 0 { "Tudo em dia.".to_string() } else { format!("{novas} item(ns) com versão nova. Marque o que atualizar.") })
                    .color(SUAVE),
            );
            ui.add_space(10.0);
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 272.0).clamp(120.0, 600.0)).auto_shrink([false, true]).show(ui, |ui| {
                for c in checagem {
                    egui::Frame::new().fill(branco(0x10)).corner_radius(12).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if let Some(m) = self.marcados.get_mut(&c.id) {
                                ui.checkbox(m, "");
                            }
                            ui.label(semi(&c.nome, 16.0).color(TEXTO));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (t, cor) = if c.erro.is_some() {
                                    ("não conferido".to_string(), ERRO)
                                } else if c.novidade {
                                    (c.commits.map(|n| format!("+{n} commit(s)")).unwrap_or_else(|| "nova versão".into()), DESTAQUE)
                                } else {
                                    ("em dia".to_string(), SUCESSO)
                                };
                                ui.label(RichText::new(t).size(13.0).color(cor));
                            });
                        });
                        if let Some(e) = &c.erro {
                            ui.label(RichText::new(e).size(12.0).color(ERRO));
                        } else if c.novidade {
                            ui.label(RichText::new(format!("instalado: {}   →   novo: {}", c.instalado, c.novo)).size(12.5).color(TEXTO2));
                            for l in &c.resumo {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("•").size(12.0).color(DESTAQUE));
                                    ui.label(RichText::new(l).size(12.0).color(SUAVE));
                                });
                            }
                        } else {
                            ui.label(RichText::new(format!("versão {}", c.novo)).size(12.0).color(SUAVE));
                        }
                    });
                    ui.add_space(6.0);
                }
            });
            if self.jogo_aberto_na_janela {
                ui.add_space(6.0);
                ui.label(RichText::new("O jogo está aberto: o que você marcar atualiza quando ele fechar. O launcher nunca fecha o jogo.").color(OURO));
            }
            if !livre {
                ui.label(RichText::new("Já tem uma atualização rodando; espere ela terminar.").color(SUAVE));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let algum = self.marcados.values().any(|m| *m);
                if botao_principal(ui, "Atualizar selecionados", algum && livre).clicked() {
                    atualizar = true;
                }
                ui.add_space(6.0);
                if botao(ui, "Agora não", true) {
                    fechar = true;
                }
            });
        });
        if r.should_close() {
            fechar = true;
        }
        if atualizar {
            let ids: Vec<String> = self.marcados.iter().filter(|(_, m)| **m).map(|(k, _)| k.clone()).collect();
            let (c, r, pp) = (self.cfg.clone(), self.raiz.clone(), self.p.clone());
            pp.lock().unwrap().erro = None;
            self.aviso = if self.jogo_aberto_na_janela {
                format!("Agendado para quando o jogo fechar: {}", ids.join(", "))
            } else {
                format!("Atualizando: {}", ids.join(", "))
            };
            std::thread::spawn(move || crate::atualizar_itens(&c, &r, &pp, &ids, false));
            fechar = true;
        }
        if fechar {
            self.janela_aberta = false;
        }
    }

    fn escolher_jogo(&mut self) {
        let (saida, raiz) = (self.escolha_jogo.clone(), self.raiz.clone());
        let usa_toml = !self.cfg.jogo.trim().is_empty();
        std::thread::spawn(move || {
            let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; \
                $d.Title = 'Escolha o game_scarlett_master.exe'; $d.Filter = 'Jogo (game_scarlett_master.exe)|game_scarlett_master.exe|Programas (*.exe)|*.exe'; \
                if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
            let s = util::rodar(util::cmd("powershell.exe").args(["-NoProfile", "-STA", "-Command", script]));
            let arq = s.texto.trim().to_string();
            if arq.is_empty() {
                return;
            }
            // raiz.config() e o arquivo launcher.toml; o txt fica na pasta config ao lado dele.
            let pasta = raiz.0.join("config");
            let destino = pasta.join("jogo-exe.txt");
            let gravado = std::fs::create_dir_all(&pasta)
                .and_then(|_| std::fs::write(&destino, &arq))
                .map_err(|e| format!("Não consegui gravar {}: {e}", destino.display()));
            // O campo jogo do launcher.toml tem prioridade: atualiza ele tambem.
            let gravado = gravado.and_then(|_| if usa_toml { crate::config::gravar_jogo(&raiz, &arq) } else { Ok(()) });
            let msg = match gravado {
                Ok(()) => format!("Jogo escolhido: {arq}"),
                Err(e) => e,
            };
            util::log(&msg);
            *saida.lock().unwrap() = Some(msg);
        });
    }

    fn rodar(&mut self, so: Option<String>, forcar: bool) {
        let (c, r, pp) = (self.cfg.clone(), self.raiz.clone(), self.p.clone());
        pp.lock().unwrap().erro = None;
        std::thread::spawn(move || crate::verificar_tudo(&c, &r, &pp, so.as_deref(), forcar, false));
    }

    fn jogar(&mut self, ctx: &egui::Context, port: Port) {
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

/// Remove o Syncthing deste PC (sobra da antiga aba Compartilhar): para o processo, tira a tarefa
/// e a chave Run de inicio, desinstala pelo winget e move binario, config e marcadores da pasta do
/// jogo para `arq` (nada e apagado). Cada passo vai para o log.
fn desinstalar_syncthing(arq: &std::path::Path, jogo: Option<&std::path::Path>) {
    let aspas = |p: &std::path::Path| p.display().to_string().replace('\'', "''");
    let raiz = arq.parent().and_then(|p| p.parent()).map(aspas).unwrap_or_default();
    let jogo = jogo.map(aspas).unwrap_or_default();
    let script = format!(
        r#"$ErrorActionPreference = 'Continue'; $arq = '{arq}'; New-Item -ItemType Directory -Force $arq | Out-Null
Get-Process syncthing -EA 0 | Stop-Process -Force; Start-Sleep 2
if (Get-Process syncthing -EA 0) {{ 'processo: nao parou' }} else {{ 'processo: parado' }}
Get-ScheduledTask -EA 0 | ? {{ $_.TaskName -match 'yncthing' }} | % {{ Unregister-ScheduledTask -TaskName $_.TaskName -Confirm:$false; "tarefa removida: $($_.TaskName)" }}
$k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'; (Get-ItemProperty $k -EA 0).PSObject.Properties | ? {{ $_.Name -match 'yncthing' }} | % {{ Remove-ItemProperty $k -Name $_.Name; "inicio removido: $($_.Name)" }}
Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Startup" -EA 0 | ? Name -match 'yncthing' | % {{ Move-Item $_.FullName $arq -Force; "atalho de inicio arquivado: $($_.Name)" }}
if ((winget list --id Syncthing.Syncthing --accept-source-agreements 2>$null | Out-String) -match 'Syncthing\.Syncthing') {{ winget uninstall --id Syncthing.Syncthing --silent --accept-source-agreements | Out-Null; "winget: desinstalado (codigo $LASTEXITCODE)" }} else {{ 'winget: nao estava instalado' }}
$b = '{raiz}\ferramentas\syncthing'; if ('{raiz}' -and (Test-Path $b)) {{ Move-Item $b "$arq\binario" -Force; 'binario arquivado' }}
if (Test-Path "$env:LOCALAPPDATA\Syncthing") {{ Move-Item "$env:LOCALAPPDATA\Syncthing" "$arq\config-$(Get-Date -f yyyyMMdd-HHmmss)" -Force; 'configuracao arquivada' }}
$j = '{jogo}'; if ($j) {{ foreach ($x in '.stignore','.stfolder') {{ if (Test-Path "$j\$x") {{ Move-Item "$j\$x" $arq -Force; "marcador arquivado: $x" }} }} }}
'Syncthing removido. Copia guardada em ' + $arq"#,
        arq = aspas(arq)
    );
    let s = util::rodar(util::cmd("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]));
    for l in s.texto.lines().map(str::trim).filter(|l| !l.is_empty()) {
        util::log(format!("syncthing: {l}"));
    }
}

/// Um bloco da tela de configuracoes: titulo, opcoes e, em texto pequeno, a variavel que muda.
fn grupo(ui: &mut egui::Ui, titulo: &str, var: &str, f: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(branco(0x0A)).stroke(Stroke::new(1.0, borda())).corner_radius(12).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        rotulo(ui, titulo);
        largura_chips(ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(ESPACO_CHIP, ESPACO_CHIP);
            f(ui)
        });
        ui.label(RichText::new("ⓘ Detalhes").size(11.0).color(CINZA)).on_hover_text(var);
    });
    ui.add_space(10.0);
}

fn id_chip() -> egui::Id {
    egui::Id::NULL.with("largura_chip")
}

const ALTURA_CHIP: f32 = 36.0;
const ESPACO_CHIP: f32 = 8.0;
const CHIP_MIN: f32 = 170.0;

/// Largura igual para as pilulas de um bloco: quantas cabem por linha (1 a 4) na largura atual.
fn largura_chips(ui: &mut egui::Ui) {
    let w = ui.available_width().max(1.0);
    let n = ((w + ESPACO_CHIP) / (CHIP_MIN + ESPACO_CHIP)).floor().clamp(1.0, 4.0);
    let cw = ((w - ESPACO_CHIP * (n - 1.0)) / n).floor() - 1.0;
    ui.data_mut(|d| d.insert_temp(id_chip(), cw));
}

/// Pilula compartilhada pela navegacao, filtros e configuracoes: todas do mesmo tamanho no bloco.
fn chip_sel(ui: &mut egui::Ui, sel: bool, texto: &str) -> bool {
    let cw = ui.data(|d| d.get_temp::<f32>(id_chip())).unwrap_or(CHIP_MIN);
    let b = egui::Button::new(RichText::new(texto).size(14.0).color(if sel { Color32::WHITE } else { TEXTO }))
        .fill(if sel { ACENTO_FUNDO } else { branco(0x10) })
        .stroke(Stroke::new(1.0, if sel { DESTAQUE } else { borda() }))
        .truncate()
        .corner_radius(10);
    ui.add_sized(vec2(cw, ALTURA_CHIP), b).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(texto).clicked()
}

fn chip<T: PartialEq + Clone>(ui: &mut egui::Ui, atual: &mut T, valor: T, texto: &str) {
    if chip_sel(ui, *atual == valor, texto) {
        *atual = valor;
    }
}

/// Colunas conforme a largura da janela (no maximo `max`).
fn colunas(w: f32, max: usize) -> usize {
    (if w >= 1100.0 { 3 } else if w >= 720.0 { 2 } else { 1 }).min(max)
}

fn tabela(ui: &mut egui::Ui, id: &str, cab: &[&str], linhas: Vec<Vec<String>>, larga: usize) {
    if linhas.is_empty() {
        ui.label(RichText::new("Nenhuma partida medida ainda.").color(SUAVE));
        return;
    }
    let total = ui.available_width();
    let col = total / (cab.len() as f32 + 1.0);
    egui::Grid::new(id).striped(true).min_col_width(col * 0.8).spacing([12.0, 6.0]).show(ui, |ui| {
        for c in cab {
            ui.label(RichText::new(*c).size(11.0).color(SUAVE));
        }
        ui.end_row();
        for l in linhas {
            for (i, v) in l.iter().enumerate() {
                let cor = if cab[i].starts_with("FPS") {
                    DESTAQUE
                } else if i == larga {
                    TEXTO
                } else {
                    TEXTO2
                };
                ui.label(RichText::new(v).size(14.0).color(cor));
            }
            ui.end_row();
        }
    });
}

/// Resumo dos ajustes de jogo do port (env do launcher.toml).
fn graficos(port: &Port) -> Vec<(String, String)> {
    if port.usa_larp() {
        let a = port.ajustes_efetivos();
        vec![
            ("Saída".into(), if a.console == "series-s" { "1080p".into() } else { a.resolucao }),
            (
                "DLSS".into(),
                if a.dlss {
                    match a.escala.as_str() {
                        "quality" => "qualidade",
                        "balanced" => "equilibrado",
                        _ => "desempenho",
                    }
                    .into()
                } else {
                    "desligado".into()
                },
            ),
            ("Frame gen".into(), if a.dlss { a.frame_gen } else { "off".into() }),
            ("Limite".into(), format!("{} fps", a.fps)),
            ("Tela".into(), if a.tela == "windowed" { "janela" } else { "sem borda" }.into()),
        ]
    } else {
        [("Saída", "--res"), ("DLSS", "--dlss"), ("Frame gen", "--framegen"), ("FPS", "--fps")]
            .iter()
            .filter_map(|(nome, chave)| arg_depois(&port.args, chave).map(|v| (nome.to_string(), v)))
            .collect()
    }
}

/// O mesmo controle no hero e na pagina de configuracoes.
fn controle_precarga(ui: &mut egui::Ui, a: &mut crate::config::Ajustes, larp: bool) -> bool {
    let mudou = ui.add_enabled(larp, egui::Checkbox::new(&mut a.precarregar, "Pré-carregar shaders e pipelines")).changed();
    ui.label(
        RichText::new(if larp {
            "Primeira abertura demora mais; menos engasgos depois. O cache aprende conforme você joga."
        } else {
            "Não suportado por este port."
        })
        .size(12.0)
        .color(SUAVE),
    );
    mudou
}

fn arg_depois(args: &[String], chave: &str) -> Option<String> {
    args.iter().position(|a| a == chave).and_then(|i| args.get(i + 1).cloned())
}

fn lancador(port: &Port) -> String {
    let exe = std::path::Path::new(&port.exe).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    format!("{exe} {}", port.args.join(" "))
}

/// Barra de progresso fina (trilho escuro + preenchimento), no visual do PortWatch.
fn barra(ui: &mut egui::Ui, largura: f32, altura: f32, frac: f32, cor: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(largura.max(10.0), altura), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, altura / 2.0, branco(0x14));
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let cheio = Rect::from_min_size(r.min, vec2((r.width() * f).max(altura), altura));
        p.rect_filled(cheio, altura / 2.0, cor);
    }
}

/// Abre um endereco https no navegador padrao (so https, para nao executar nada).
fn abrir_url(url: &str) {
    if url.starts_with("https://") {
        let _ = std::process::Command::new("explorer.exe").arg(url).spawn();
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

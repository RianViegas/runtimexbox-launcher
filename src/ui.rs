//! Dashboard do launcher: superficies neutras, acento unico e home com hero e biblioteca.
#[path = "ui_fluxos.rs"]
mod fluxos;

use crate::cena::Cena;
use crate::config::{Config, Port, Raiz};
use crate::{Compartilhado, autoatualiza, cofre, fps, jogar, ports, util};
use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, RichText, Sense, Stroke, pos2, vec2};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// Superfícies opacas garantem contraste independentemente da cena original.
const FUNDO: Color32 = Color32::from_rgb(0x0E, 0x06, 0x20);
const SUPERFICIE: Color32 = Color32::from_rgb(0x1B, 0x10, 0x30);
const ELEVADO: Color32 = Color32::from_rgb(0x28, 0x1A, 0x40);
const LINHA: Color32 = Color32::from_rgb(0x79, 0x65, 0x8F);
const TEXTO: Color32 = Color32::from_rgb(0xF4, 0xEC, 0xF7);
const TEXTO2: Color32 = TEXTO;
const SUAVE: Color32 = Color32::from_rgb(0xC5, 0xB4, 0xD6);
const CINZA: Color32 = SUAVE;
const DESTAQUE: Color32 = Color32::from_rgb(0xFF, 0x4F, 0x88);
const ACENTO_FUNDO: Color32 = Color32::from_rgb(0x48, 0x20, 0x3E);
const OURO: Color32 = Color32::from_rgb(0xFF, 0xD1, 0x66);
const ERRO: Color32 = Color32::from_rgb(0xFF, 0x9A, 0x9A);
const SUCESSO: Color32 = Color32::from_rgb(0x7C, 0xE0, 0x9A);
const AZUL: Color32 = Color32::from_rgb(0x85, 0xC5, 0xFF);
const VIOLETA: Color32 = Color32::from_rgb(0xBC, 0xAD, 0xFF);
const PASSO: f32 = 8.0;
/// Gaveta de configuracoes: quase opaca para leitura, ainda deixando a arte aparecer de leve.
const GAVETA: Color32 = Color32::from_rgba_premultiplied(0x11, 0x0A, 0x1C, 0xF2);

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

struct Rolagem(egui::ScrollArea);

impl Rolagem {
    fn max_height(self, altura: f32) -> Self {
        Self(self.0.max_height(altura))
    }

    fn show<R>(self, ui: &mut egui::Ui, conteudo: impl FnOnce(&mut egui::Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
        self.0.show(ui, |ui| {
            let r = conteudo(ui);
            if let Some(foco) = ui.memory(|m| m.focused()).and_then(|id| ui.ctx().read_response(id)) {
                if ui.min_rect().contains(foco.rect.center()) && (foco.gained_focus() || ui.input(|i| i.key_pressed(egui::Key::Tab))) {
                    ui.scroll_to_rect(foco.rect, None);
                }
            }
            r
        })
    }
}

fn rolagem(id: &'static str) -> Rolagem {
    let area = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
    if let Some(y) = std::env::var("RXL_ROLAGEM").ok().and_then(|s| s.parse::<f32>().ok()) {
        return Rolagem(area.vertical_scroll_offset(y.max(0.0)));
    }
    Rolagem(area)
}

#[derive(PartialEq, Clone, Copy)]
enum Aba {
    Jogar,
    Ports,
    Mods,
    Desempenho,
    Manutencao,
    Ajustes,
    Coop,
    Ajuda,
}

struct App {
    ctx: egui::Context,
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
    /// aba Ports: ranking por fps na GPU escolhida em vez da ordem por nota do site
    cat_ranking: bool,
    /// aba Mods: catalogo de mods do PortWatch e filtros
    mods: Arc<Mutex<Option<Result<crate::mods::Catalogo, String>>>>,
    mods_pedido: bool,
    mods_cat: String,
    mods_busca: String,
    mods_do_principal: bool,
    /// tela inicial: data do save mais recente do port escolhido (relido a cada 30 s)
    ultimo_save: Option<(Instant, String, Option<String>)>,
    privacidade: crate::privacidade::Preferencias,
    privacidade_aberta: bool,
    servicos_iniciados: bool,
    gpu: crate::validacao::Gpu,
    diagnostico: fluxos::DiagnosticoUi,
    controle: Option<crate::controle::Controle>,
    controle_editar: bool,
    teclado: fluxos::Teclado,
    eventos_controle: Vec<crate::controle::Acao>,
    aba_anterior: Aba,
    transicao: Instant,
    confirmar_avisos: bool,
    /// configuracao deste PC (painel da tela inicial) e a imagem de fundo escolhida
    pc: crate::sistema::InfoPc,
    fundo: Option<egui::TextureHandle>,
    fundo_lido: bool,
    /// icone de personalizar\icone (marca da tela); assinaturas para recarregar ao trocar arquivo
    marca_tex: Option<egui::TextureHandle>,
    sig_icone: Option<Option<(std::path::PathBuf, std::time::SystemTime)>>,
    sig_fundo: Option<Option<(std::path::PathBuf, std::time::SystemTime)>>,
    checado_pers: Instant,
    /// Jogar clicado: aguardando a escolha entre continuar e o save avancado
    pedir_save: Option<Port>,
    /// ultima aba aberta na gaveta de configuracoes
    aba_gaveta: Aba,
}

fn construir_app(cfg: Config, raiz: Raiz, p: Compartilhado) -> App {
    crate::personalizar::preparar(&raiz);
    let coop_prefs = crate::coop::ler_prefs(&raiz);
    let sel = if cfg.port(&cfg.port_padrao).is_some_and(|p| p.ativo) { cfg.port_padrao.clone() } else { cfg.ativos().next().map(|x| x.id.clone()).unwrap_or_default() };
    for port in cfg.ativos() {
        p.lock().unwrap().status.insert(port.id.clone(), ports::descricao_instalada(&raiz, port));
    }
    let escolha_jogo: Arc<Mutex<Option<String>>> = Arc::default();
    // Consultas automáticas só começam depois da tela de primeiro uso.
    let jogo_aberto: Arc<std::sync::atomic::AtomicBool> = Arc::default();
    let privacidade = if std::env::var("RXL_DEMO").as_deref() == Ok("primeiro-uso") { Default::default() } else { crate::privacidade::Preferencias::carregar(&raiz) };
    let gpu = crate::config::gpu_detectada();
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
            item("larp", "LarpCity", "4cca837a1", "7d21e90b4", Some(12), &["fix: crash ao trocar de missao", "perf: menos engasgos no centro", "ui: overlay compacto"]),
            item("larp-amd", "larp-amd", "6b5c936f0", "91aa03c7e", Some(3), &["amd: shader cache novo"]),
            item("minixs", "MiniXS", "92e2f33d1", "92e2f33d1", None, &[]),
        ];
        g.janela = true;
    }
    let historico = fps::historico(&raiz);
    let remoto_host = cfg.remoto_host.clone();
    let mut app = App {
        ctx: egui::Context::default(),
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
            Ok("mods") => Aba::Mods,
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
        tem_token: !cfg!(test) && std::env::var_os("RXL_DEMO").is_none() && cofre::ler().is_some(),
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
        cat_gpu: crate::config::fabricante_gpu().unwrap_or_default().to_string(),
        cat_rt: 0,
        cat_aposentados: false,
        cat_busca: String::new(),
        cat_url: String::new(),
        cat_msg: (String::new(), false),
        cat_ranking: true,
        mods: Arc::default(),
        mods_pedido: false,
        mods_cat: String::new(),
        mods_busca: String::new(),
        mods_do_principal: true,
        ultimo_save: None,
        privacidade_aberta: !privacidade.aceita(),
        privacidade,
        gpu,
        servicos_iniciados: false,
        diagnostico: Default::default(),
        controle: None,
        controle_editar: false,
        teclado: Default::default(),
        eventos_controle: Vec::new(),
        aba_anterior: Aba::Jogar,
        transicao: Instant::now(),
        confirmar_avisos: false,
        pc: crate::sistema::ler(),
        fundo: None,
        fundo_lido: false,
        marca_tex: None,
        sig_icone: None,
        sig_fundo: None,
        checado_pers: Instant::now() - Duration::from_secs(60),
        pedir_save: None,
        aba_gaveta: Aba::Ajustes,
    };
    match std::env::var("RXL_DEMO").as_deref() {
        Ok("diagnostico") => app.abrir_diagnostico(),
        Ok("compilando") => app.p.lock().unwrap().ocupado = Some("Compilando LarpCity a partir do código-fonte…".into()),
        _ => {}
    }
    app
}

pub fn abrir(cfg: Config, raiz: Raiz, p: Compartilhado) {
    let app = construir_app(cfg, raiz, p);
    let tamanho = std::env::var("RXL_TAMANHO")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some([w.parse::<f32>().ok()?.clamp(640.0, 2560.0), h.parse::<f32>().ok()?.clamp(480.0, 1440.0)])
        })
        .unwrap_or([1280.0, 880.0]);
    let opcoes = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Runtime Xbox").with_inner_size(tamanho).with_min_inner_size([640.0, 480.0]),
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
    v.window_fill = SUPERFICIE;
    v.window_stroke = Stroke::new(1.0, LINHA);
    v.extreme_bg_color = branco(0x14);
    v.faint_bg_color = branco(0x0D);
    v.selection.bg_fill = ACENTO_FUNDO;
    v.selection.stroke = Stroke::new(1.0, DESTAQUE);
    v.hyperlink_color = DESTAQUE;
    for (w, a) in [(&mut v.widgets.inactive, 0x22u8), (&mut v.widgets.hovered, 0x30), (&mut v.widgets.active, 0x3A), (&mut v.widgets.open, 0x30)] {
        w.weak_bg_fill = branco(a);
        w.bg_fill = branco(a);
        w.bg_stroke = Stroke::new(1.0, LINHA);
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
        s.spacing.interact_size.y = 40.0;
        s.animation_time = 0.16;
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(16.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(16.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(13.0));
    });
}

pub fn erro_fatal(msg: &str) {
    let m: Vec<u16> = format!("Runtime Xbox: {msg}").encode_utf16().chain([0]).collect();
    let t: Vec<u16> = "Runtime Xbox".encode_utf16().chain([0]).collect();
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), 0x10);
    }
}

/// Poe o icone na janela (barra de tarefas e Alt+Tab): o de personalizar\icone, ou o embutido no exe.
fn aplicar_icone(raiz: &Raiz) -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_LOADFROMFILE, LoadImageW, SendMessageW, WM_SETICON};
    let titulo: Vec<u16> = "Runtime Xbox".encode_utf16().chain([0]).collect();
    let arq = crate::personalizar::ico_gerado(raiz);
    unsafe {
        let h = FindWindowW(std::ptr::null(), titulo.as_ptr());
        if h.is_null() {
            return false;
        }
        let (mut grande, mut pequeno) = (std::ptr::null_mut(), std::ptr::null_mut());
        if arq.is_file() {
            let w: Vec<u16> = arq.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
            grande = LoadImageW(std::ptr::null_mut(), w.as_ptr(), IMAGE_ICON, 256, 256, LR_LOADFROMFILE);
            pequeno = LoadImageW(std::ptr::null_mut(), w.as_ptr(), IMAGE_ICON, 32, 32, LR_LOADFROMFILE);
        }
        let m = GetModuleHandleW(std::ptr::null());
        if grande.is_null() {
            grande = LoadImageW(m, 1 as _, IMAGE_ICON, 256, 256, LR_DEFAULTSIZE);
        }
        if pequeno.is_null() {
            pequeno = LoadImageW(m, 1 as _, IMAGE_ICON, 32, 32, 0);
        }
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
    ui.label(RichText::new(t).size(13.0).color(SUAVE));
}

fn linha_status(ui: &mut egui::Ui, texto: &str, cor: Color32) {
    ui.add(egui::Label::new(RichText::new(texto).size(13.0).color(cor)).truncate()).on_hover_text(texto);
}

/// Acao primaria: contraste alto e foco/teclado fornecidos pelo egui.
fn botao_principal(ui: &mut egui::Ui, texto: &str, ativo: bool) -> egui::Response {
    let r = ui.add_enabled(ativo, egui::Button::new(semi(texto, 16.0).color(FUNDO)).fill(DESTAQUE).corner_radius(8).min_size(tam_botao(ui)));
    realce(ui, &r, false);
    r
}

const TAM_BOTAO: [f32; 2] = [230.0, 44.0];

/// Todos os botoes do mesmo tamanho; em tela estreita ocupam a largura disponivel.
fn tam_botao(ui: &egui::Ui) -> egui::Vec2 {
    vec2(TAM_BOTAO[0].min(ui.available_width().max(1.0)), TAM_BOTAO[1])
}

fn botao(ui: &mut egui::Ui, texto: &str, ativo: bool) -> bool {
    // todos do mesmo tamanho: tela limpa e alinhada
    let b = egui::Button::new(RichText::new(texto).size(15.0)).corner_radius(10).truncate().min_size(tam_botao(ui));
    let r = ui.add_enabled(ativo, b).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(texto);
    realce(ui, &r, false);
    r.clicked()
}

/// Brilho lento e foco independente de cor; o alvo de clique não se move.
fn realce(ui: &egui::Ui, r: &egui::Response, elevado: bool) {
    let reduzir = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::unique("reduzir-movimento"))).unwrap_or(false);
    let ativo = r.enabled() && (r.hovered() || r.has_focus());
    let k = if reduzir { f32::from(ativo) } else { ui.ctx().animate_bool_with_time(r.id.with("brilho"), ativo, 0.16) };
    if k > 0.0 && ui.is_rect_visible(r.rect) {
        let pulso = if reduzir { 1.0 } else { 0.85 + 0.15 * (ui.input(|i| i.time) as f32 * std::f32::consts::TAU).sin() };
        let cor = if r.has_focus() { OURO } else { DESTAQUE };
        if elevado {
            ui.painter().rect_stroke(r.rect.expand(2.0 * k), 16, Stroke::new(4.0 * k, cor.gamma_multiply(0.15)), egui::StrokeKind::Outside);
        }
        ui.painter().rect_stroke(r.rect, 8, Stroke::new(2.0, cor.gamma_multiply(k * pulso)), egui::StrokeKind::Inside);
        if ativo && !reduzir {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
    if r.gained_focus() {
        r.scroll_to_me(Some(egui::Align::Center));
    }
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
    fn tarefa(&self, f: impl FnOnce() + Send + 'static) {
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            ctx.request_repaint();
            f();
            ctx.request_repaint();
        });
    }

    fn partidas_do(&self, port: &Port) -> Vec<&fps::Partida> {
        self.historico.iter().filter(|h| h.fork.eq_ignore_ascii_case(&port.id) || h.fork.eq_ignore_ascii_case(&port.nome)).collect()
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, entrada: &mut egui::RawInput) {
        self.entrada_controle(ctx, entrada);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ctx = ctx.clone();
        if self.inicio.elapsed() < Duration::from_secs(1) && std::env::var_os("RXL_CAPTURA").is_some() && std::env::var_os("RXL_DEMO").is_some() {
            if let Some((w, h)) =
                std::env::var("RXL_TAMANHO").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))))
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(w, h) / ctx.pixels_per_point()));
            }
        }
        self.iniciar_servicos(&ctx);
        self.acoes_controle(&ctx);
        let reduzir = self.privacidade.reduzir_movimento;
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("reduzir-movimento"), reduzir));
        let bloqueado = self.privacidade_aberta || self.diagnostico.aberto;
        if bloqueado {
            ui.disable();
        }
        self.vigiar_personalizacao(&ctx);
        self.janela_save(&ctx);
        if !self.icone_ok {
            self.icone_ok = aplicar_icone(&self.raiz);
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
            self.fundo_lido = false;
        }
        let (ocupado, jogando, novo, erro, status, checagem, agendado, abrir_janela) = {
            let mut g = self.p.lock().unwrap();
            let abrir = std::mem::take(&mut g.janela);
            (g.ocupado.clone(), g.jogando.clone(), g.launcher_novo.clone(), g.erro.clone(), g.status.clone(), g.checagem.clone(), g.agendado.clone(), abrir)
        };
        if abrir_janela {
            let principal = self.cfg.principal().map(|x| x.id.clone()).unwrap_or_default();
            self.marcados = checagem.iter().filter(|c| c.novidade && c.erro.is_none()).map(|c| (c.id.clone(), c.id == "launcher" || c.id == principal)).collect();
            self.jogo_aberto_na_janela = jogando.is_some() || self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed);
            self.janela_aberta = true;
        }
        // Cena e progresso só animam com a janela visível; modo reduzido fica estático.
        let visivel = ctx.input(|i| i.viewport().minimized != Some(true) && i.focused);
        if visivel && !reduzir && jogando.is_none() {
            ctx.request_repaint_after(Duration::from_millis(50));
        } else if ocupado.is_some() || self.ldr_rodando.load(std::sync::atomic::Ordering::Relaxed) {
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        let tela = ui.max_rect();
        let t = if reduzir { 0.0 } else { self.inicio.elapsed().as_secs_f32() };
        self.desenhar_fundo(ui, &ctx, tela, t);

        if self.aba != self.aba_anterior {
            if self.aba != Aba::Jogar {
                self.aba_gaveta = self.aba;
            }
            self.aba_anterior = self.aba;
            self.transicao = Instant::now();
            self.controle_editar = false;
        }
        // Gaveta: entra pela direita em 180 ms; a tela inicial continua visivel a esquerda.
        let aberta = self.aba != Aba::Jogar;
        let k_gaveta = if reduzir { f32::from(aberta) } else { ctx.animate_bool_with_time(egui::Id::unique("gaveta"), aberta, 0.18) };
        let larg_gaveta = if tela.width() < 1100.0 { tela.width() } else { (tela.width() * 0.62).clamp(760.0, 1240.0) };
        let gaveta = Rect::from_min_size(pos2(tela.max.x - larg_gaveta * k_gaveta, tela.min.y), vec2(larg_gaveta, tela.height()));

        let pendentes = checagem.iter().filter(|c| c.novidade).count();
        if larg_gaveta * k_gaveta < tela.width() - 1.0 {
            self.tela_inicial(ui, &ctx, tela, &status, novo.as_deref(), ocupado.as_deref(), jogando.as_deref(), pendentes, aberta);
        }
        if k_gaveta > 0.0 {
            ui.painter().rect_filled(Rect::from_min_max(tela.min, pos2(gaveta.min.x, tela.max.y)), 0.0, Color32::from_black_alpha((90.0 * k_gaveta) as u8));
            ui.painter().rect_filled(gaveta, 0.0, GAVETA);
            ui.painter().vline(gaveta.min.x, tela.y_range(), Stroke::new(1.0, branco(0x1E)));
            let dentro = gaveta.shrink2(vec2(40.0, 32.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(dentro), |ui| {
                if !aberta {
                    ui.disable();
                }
                self.gaveta(ui, &ctx, ocupado.as_deref(), jogando.as_deref());
            });
        }
        let rod = if aberta {
            Rect::from_min_max(pos2(gaveta.min.x + 40.0, tela.max.y - 28.0), pos2(tela.max.x - 40.0, tela.max.y - 6.0))
        } else {
            Rect::from_min_max(pos2(tela.min.x + if tela.width() < 1100.0 { 32.0 } else { 56.0 }, tela.max.y - 28.0), pos2(tela.max.x - 56.0, tela.max.y - 6.0))
        };
        let inner = rod;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rod), |ui| {
            ui.horizontal(|ui| {
                if !agendado.is_empty() {
                    ui.label(RichText::new(format!("Jogo aberto: {} atualiza(m) quando ele fechar.", agendado.join(", "))).size(13.0).color(OURO));
                    if ui.small_button("Cancelar").clicked() {
                        self.p.lock().unwrap().agendado.clear();
                        self.aviso = "Atualizações agendadas canceladas.".into();
                    }
                    ui.add_space(16.0);
                }
                if let Some(o) = &ocupado {
                    ui.spinner();
                    linha_status(ui, o, DESTAQUE);
                } else if let Some(e) = &erro {
                    linha_status(ui, e, ERRO);
                } else if !self.aviso.is_empty() {
                    linha_status(ui, &self.aviso, DESTAQUE);
                } else {
                    linha_status(ui, "Pronto · Seus logs ficam neste PC. Diagnóstico só com sua revisão.", SUAVE);
                }
            });
        });
        if ocupado.is_some() {
            let trilho = Rect::from_min_size(pos2(inner.min.x, rod.min.y - 8.0), vec2(inner.width(), 4.0));
            ui.painter().rect_filled(trilho, 2, ELEVADO);
            let k = if reduzir { 0.0 } else { (t * 0.4).fract() };
            let x = trilho.left() + k * trilho.width() * 0.75;
            ui.painter().rect_filled(Rect::from_min_size(pos2(x, trilho.top()), vec2(trilho.width() * 0.25, 4.0)), 2, DESTAQUE);
        }
        if self.janela_aberta {
            self.janela_atualizacoes(&ctx, &checagem, ocupado.is_none());
        }
        self.janelas_privacidade_diagnostico(&ctx);
        self.teclado.mostrar(&ctx);
        self.teclado.campo_texto = ctx.output(|o| o.ime.is_some());
        if let Some(r) = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id)) {
            ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("foco-controle"))).rect_stroke(
                r.rect,
                8,
                Stroke::new(2.0, OURO),
                egui::StrokeKind::Inside,
            );
        }
        if std::env::var_os("RXL_DEMO").is_some() {
            capturar_debug(&ctx, self.inicio);
        }
    }
}

/// Captura real do framebuffer, util quando CopyFromScreen nao acessa o desktop isolado.
/// Apenas debug, opt-in via RXL_CAPTURA=<arquivo.bmp>; encerra a janela apos capturar.
fn capturar_debug(ctx: &egui::Context, inicio: Instant) {
    static PEDIDA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if inicio.elapsed() < Duration::from_secs(3) {
        ctx.request_repaint_after(Duration::from_millis(100));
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
    /// Fundo em tela cheia: a imagem escolhida (dados\fundo.jpg|png) ou a cena animada.
    fn desenhar_fundo(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, tela: Rect, t: f32) {
        if !self.fundo_lido {
            self.fundo_lido = true;
            self.fundo = carregar_fundo(ctx, &self.raiz);
        }
        let p = ui.painter();
        if let Some(tex) = &self.fundo {
            // "cover": preenche a janela sem distorcer, cortando as sobras
            let [w, h] = tex.resolution().map(|v| v as f32);
            let esc = (tela.width() / w).max(tela.height() / h);
            let tam = vec2(w * esc, h * esc);
            let r = Rect::from_center_size(tela.center(), tam);
            let uv = Rect::from_min_max(
                pos2((tela.min.x - r.min.x) / tam.x, (tela.min.y - r.min.y) / tam.y),
                pos2((tela.max.x - r.min.x) / tam.x, (tela.max.y - r.min.y) / tam.y),
            );
            p.image(tex.id(), tela, uv, Color32::WHITE);
        } else if let Some(c) = &self.cena {
            c.desenhar(p, tela, t);
        }
        // Escurece so onde ha texto: topo (marca), base (Jogar e dados do PC) e a lateral esquerda.
        degrade(p, Rect::from_min_max(tela.min, pos2(tela.max.x, tela.min.y + 220.0)), 0xA0, 0x00, true);
        degrade(p, Rect::from_min_max(pos2(tela.min.x, tela.max.y - 420.0), tela.max), 0x00, 0xE0, true);
        degrade(p, Rect::from_min_max(tela.min, pos2(tela.min.x + tela.width() * 0.5, tela.max.y)), 0x60, 0x00, false);
    }

    /// Tela inicial no estilo de launcher de loja: marca no topo, Jogar grande embaixo a esquerda
    /// e a configuracao do PC embaixo a direita. Todo o resto fica na gaveta de configuracoes.
    #[allow(clippy::too_many_arguments)]
    fn tela_inicial(
        &mut self,
        ui: &mut egui::Ui,
        _ctx: &egui::Context,
        tela: Rect,
        status: &std::collections::BTreeMap<String, String>,
        novo: Option<&str>,
        ocupado: Option<&str>,
        jogando: Option<&str>,
        pendentes: usize,
        gaveta: bool,
    ) {
        let estreita = tela.width() < 1100.0;
        let m = if estreita { 32.0 } else { 56.0 };
        let topo = Rect::from_min_max(tela.min + vec2(m, 32.0), pos2(tela.max.x - m, tela.min.y + 128.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(topo), |ui| {
            ui.horizontal(|ui| {
                marca(ui, if estreita { 40.0 } else { 56.0 }, self.marca_tex.as_ref());
                ui.add_space(16.0);
                if !estreita && !gaveta {
                    self.estrelas(ui, status);
                }
                if !gaveta {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if botao_fantasma(ui, "Configurações", true).on_hover_text("Ports, ajustes do jogo, co-op, manutenção e ajuda").clicked() {
                            self.aba = self.aba_gaveta;
                        }
                        let txt = if pendentes > 0 { format!("⟳  {pendentes} atualizações") } else { "⟳  Atualizações".into() };
                        let r = botao_fantasma(ui, &txt, ocupado.is_none()).on_hover_text("Confere o launcher e todos os ports e mostra o que mudou");
                        if pendentes > 0 {
                            ui.painter().circle_filled(r.rect.right_top() + vec2(-6.0, 6.0), 4.0, OURO);
                        }
                        if r.clicked() {
                            if pendentes > 0 {
                                self.p.lock().unwrap().janela = true;
                            } else {
                                self.verificar_atualizacoes();
                            }
                        }
                    });
                }
            });
        });

        // Rodape de estado ocupa os ultimos 28 pontos; o bloco do Jogar fica acima, com folga
        // para nao encostar na borda da janela nem na barra de tarefas.
        let base = tela.max.y - 80.0;
        let larg_jogar = 420.0_f32.min(tela.width() - 2.0 * m - 120.0).max(220.0);
        let bloco = Rect::from_min_max(pos2(tela.min.x + m, base - 300.0), pos2(tela.min.x + m + larg_jogar + 140.0, base));
        let port = self.cfg.port(&self.sel).cloned();
        ui.scope_builder(egui::UiBuilder::new().max_rect(bloco).layout(egui::Layout::bottom_up(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 10.0);
            let Some(port) = port else {
                ui.label(RichText::new("Nenhum port ativo. Inclua um em Configurações › Ports.").size(16.0).color(TEXTO));
                return;
            };
            let instalado = port.exe_instalado(&self.raiz).is_file();
            let pode = jogando.is_none() && ocupado.is_none() && !self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed) && instalado;
            // Em layout de baixo para cima, a linha precisa nascer com a altura final (76).
            ui.allocate_ui_with_layout(vec2(ui.available_width(), 76.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let texto = if jogando.is_some() { "Jogando…" } else { "Jogar" };
                if botao_jogar(ui, texto, pode, vec2(larg_jogar, 76.0)).clicked() {
                    self.pedir_save = Some(port.clone());
                }
                if botao_icone(ui, "⚙", true).on_hover_text("Configurar o jogo deste port").clicked() {
                    self.aba = Aba::Ajustes;
                }
                if botao_icone(ui, "⟳", ocupado.is_none() && jogando.is_none()).on_hover_text("Recompilar este port do código-fonte").clicked() {
                    self.rodar(Some(port.id.clone()), true);
                }
            });
            // Linha de estado logo acima do Jogar, como a versao local nos launchers de loja.
            let estado = if !instalado { "não instalado · compile em Atualizações".to_string() } else { status.get(&port.id).cloned().unwrap_or_else(|| "pronto".into()) };
            ui.add(egui::Label::new(RichText::new(format!("{} · {estado}", port.nome)).size(15.0).color(TEXTO)).truncate());
            let partidas = self.partidas_do(&port);
            if let Some(u) = partidas.last() {
                ui.label(RichText::new(format!("Última partida: {} FPS · 1% low {} · {} partidas", u.media, u.low, partidas.len())).size(14.0).color(SUAVE));
            }
            let velho = self.ultimo_save.as_ref().is_none_or(|(t, id, _)| *id != port.id || t.elapsed() > Duration::from_secs(30));
            if velho {
                let quando = port.saves.as_ref().and_then(|s| {
                    let dir = std::path::PathBuf::from(port.expandir(&s.pasta, &self.raiz, None)).join(&s.sub);
                    save_mais_recente(&dir)
                });
                self.ultimo_save = Some((Instant::now(), port.id.clone(), quando));
            }
            if let Some((_, _, Some(q))) = &self.ultimo_save {
                ui.label(RichText::new(format!("Último save: {q}")).size(14.0).color(SUAVE));
            }
            let ativos: Vec<_> = self.cfg.ativos().map(|p| (p.id.clone(), p.nome.clone())).collect();
            if ativos.len() > 1 {
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 34.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    for (id, nome) in ativos {
                        let sel = self.sel == id;
                        let b = egui::Button::new(RichText::new(&nome).size(14.0).color(if sel { Color32::WHITE } else { SUAVE }))
                            .fill(if sel { ACENTO_FUNDO } else { branco(0x10) })
                            .stroke(Stroke::new(1.0, if sel { DESTAQUE } else { branco(0x30) }))
                            .corner_radius(16)
                            .min_size(vec2(0.0, 32.0));
                        let r = ui.add(b);
                        realce(ui, &r, false);
                        if r.clicked() {
                            self.sel = id;
                        }
                    }
                });
            }
            let jogo_ok = self.cfg.jogo(&self.raiz).is_some_and(|j| j.is_file());
            if !jogo_ok {
                ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if botao_fantasma(ui, "Escolher jogo…", true).clicked() {
                        self.escolher_jogo();
                    }
                    ui.label(RichText::new("Escolha o game_scarlett_master.exe para começar.").size(14.0).color(OURO));
                });
            }
            if let Some(c) = novo {
                let b = egui::Button::new(RichText::new(format!("Launcher atualizado ({c}) · Reiniciar agora")).size(14.0).color(FUNDO)).fill(OURO).corner_radius(16);
                if ui.add_enabled(jogando.is_none(), b).clicked() {
                    reiniciar();
                }
            }
        });

        // Top 1 da GPU deste PC no PortWatch (mesma regra do principal automatico).
        if !self.cat_pedido && self.privacidade.aceita() {
            self.carregar_catalogo();
        }
        let top: Option<(String, String, Color32)> = crate::config::fabricante_gpu().and_then(|g| {
            let c = self.cat.lock().unwrap();
            let c = c.as_ref()?.as_ref().ok()?;
            let t = crate::catalogo::top1(c, g)?;
            let (onde, cor) = match crate::catalogo::no_launcher(&self.cfg, &t.repo) {
                Some(p) if self.cfg.principal().is_some_and(|x| x.id == p.id) => ("é o seu principal".to_string(), SUCESSO),
                Some(p) if p.ativo => (format!("no launcher ({})", p.id), SUAVE),
                Some(_) => ("no launcher, desativado".into(), OURO),
                None => ("fora do launcher · Configurações › Ports".into(), OURO),
            };
            let n = t.por_gpu.iter().find(|x| x.0.eq_ignore_ascii_case(g)).map(|x| x.1).unwrap_or(0);
            Some((format!("TOP 1 {} HOJE", g.to_uppercase()), format!("{} · {:.1} fps · {n} relatos · {onde}", t.nome, t.fps_gpu(g).unwrap_or(0.0)), cor))
        });
        if !estreita && !gaveta {
            let larg = 500.0;
            let caixa = Rect::from_min_max(pos2(tela.max.x - m - larg, base - 300.0), pos2(tela.max.x - m, base));
            ui.scope_builder(egui::UiBuilder::new().max_rect(caixa).layout(egui::Layout::bottom_up(egui::Align::Min)), |ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
                let gb = |v: Option<u64>| v.map(|g| format!("{g} GB")).unwrap_or_else(|| "—".into());
                let pc = self.pc.clone();
                for (rot, val) in [("Sistema", pc.sistema), ("Memória de vídeo", gb(pc.vram_gb)), ("Memória", gb(pc.ram_gb)), ("Processador", pc.cpu), ("Placa de vídeo", pc.gpu)].into_iter().rev() {
                    // Linha de altura fixa: rotulo rosa a esquerda, valor alinhado a direita.
                    ui.allocate_ui_with_layout(vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(RichText::new(rot).size(15.0).color(DESTAQUE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let v = if val.is_empty() { "—".to_string() } else { val };
                            ui.add(egui::Label::new(semi(&v, 15.0).color(TEXTO)).truncate()).on_hover_text(v);
                        });
                    });
                }
                ui.label(semi("ESTE PC", 14.0).color(DESTAQUE));
                if let Some((titulo, linha, cor)) = &top {
                    ui.add_space(14.0);
                    ui.add(egui::Label::new(semi(linha, 15.0).color(cor.to_owned())).truncate())
                        .on_hover_text("Maior fps médio nesta GPU no PortWatch, com 10 relatos ou mais e sem relatos suspeitos");
                    ui.label(semi(titulo, 14.0).color(DESTAQUE));
                }
            });
        }
    }

    /// Gaveta de configuracoes: titulo, abas em linha e o conteudo da aba.
    fn gaveta(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, ocupado: Option<&str>, jogando: Option<&str>) {
        let vis = if self.aba == Aba::Jogar { self.aba_gaveta } else { self.aba };
        let nome = Self::abas().iter().find(|(a, _)| *a == vis).map(|x| x.1).unwrap_or("Configurações");
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(semi(nome, 34.0).color(TEXTO));
                let jogo = self.cfg.jogo(&self.raiz).filter(|j| j.is_file()).map(|j| j.display().to_string()).unwrap_or_else(|| "jogo não escolhido".into());
                ui.add(egui::Label::new(RichText::new(format!("Runtime Xbox v{} · {jogo}", env!("CARGO_PKG_VERSION"))).size(14.0).color(SUAVE)).truncate())
                    .on_hover_text(autoatualiza::COMMIT);
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if botao_fantasma(ui, "Fechar", true).on_hover_text("Volta para a tela inicial (B no controle, Esc no teclado)").clicked() {
                    self.aba = Aba::Jogar;
                }
                if botao_fantasma(ui, "Escolher jogo…", true).clicked() {
                    self.escolher_jogo();
                }
                if botao_fantasma(ui, "Pasta do ícone", true)
                    .on_hover_text("Abre personalizar\\icone: um .png ou .ico ali vira o ícone da marca, da janela e dos atalhos")
                    .clicked()
                {
                    abrir_pasta(&crate::personalizar::pasta_icone(&self.raiz));
                }
                if botao_fantasma(ui, "Pasta do fundo", true)
                    .on_hover_text("Abre personalizar\\fundo: um .png, .jpg ou .ico ali vira o fundo padrão; pasta vazia volta à cena")
                    .clicked()
                {
                    abrir_pasta(&crate::personalizar::pasta_fundo(&self.raiz));
                }
                let gerenciado = crate::personalizar::fundo(&self.raiz)
                    .is_some_and(|p| p.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("fundo")));
                if self.fundo.is_some() && gerenciado {
                    if botao_fantasma(ui, "Usar a cena", true).on_hover_text("Remove a imagem escolhida pelo launcher e volta ao cenário animado").clicked() {
                        for n in ["fundo.jpg", "fundo.png", "fundo.ico"] {
                            let _ = std::fs::remove_file(crate::personalizar::pasta_fundo(&self.raiz).join(n));
                        }
                        self.sig_fundo = None;
                    }
                }
                if botao_fantasma(ui, "Imagem de fundo…", true).on_hover_text("Copia uma imagem sua (PNG, JPG ou ICO) para a pasta do fundo").clicked() {
                    self.escolher_fundo();
                }
            });
        });
        ui.add_space(20.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (a, nome) in Self::abas().into_iter().filter(|(a, _)| *a != Aba::Jogar) {
                if aba_link(ui, nome, a == vis).clicked() {
                    self.aba = a;
                }
            }
        });
        ui.painter().hline(ui.max_rect().x_range(), ui.min_rect().max.y + 1.0, Stroke::new(1.0, branco(0x1E)));
        ui.add_space(20.0);
        let k = (self.transicao.elapsed().as_secs_f32() / 0.18).min(1.0);
        if !self.privacidade.reduzir_movimento && k < 1.0 {
            ui.set_opacity(0.85 + 0.15 * k);
            ctx.request_repaint();
        }
        let mut resto = ui.available_rect_before_wrap();
        resto.max.y -= 24.0;
        ui.scope_builder(egui::UiBuilder::new().max_rect(resto), |ui| match vis {
            Aba::Jogar | Aba::Ajustes => self.aba_ajustes(ui, jogando),
            Aba::Ports => self.aba_ports(ui),
            Aba::Mods => self.aba_mods(ui),
            Aba::Desempenho => self.aba_desempenho(ui),
            Aba::Manutencao => {
                self.secao_precarga(ui);
                self.aba_manutencao(ui, ocupado, jogando)
            }
            Aba::Coop => self.aba_coop(ui, jogando),
            Aba::Ajuda => self.aba_ajuda(ui),
        });
    }

    fn secao_precarga(&mut self, ui: &mut egui::Ui) {
        let Some(port) = self.cfg.port(&self.sel).cloned() else { return };
        egui::CollapsingHeader::new(format!("Instalação e pré-carga · {}", port.nome)).show(ui, |ui| {
            ui.label(&port.repo);
            ui.label(lancador(&port));
            let mut a = port.ajustes_efetivos();
            let antes = a.clone();
            if controle_precarga(ui, &mut a, port.usa_larp()) {
                a.marcar_personalizado_se_mudou(&antes);
                match crate::config::gravar_ajustes(&self.raiz, &port.id, &a) {
                    Ok(()) => {
                        if let Some(p) = self.cfg.ports.iter_mut().find(|p| p.id == port.id) {
                            p.ajustes = Some(a.clone());
                        }
                        if let Some((id, edicao)) = &mut self.ajuste {
                            if *id == port.id {
                                edicao.precarregar = a.precarregar;
                                edicao.perfil_pc = crate::config::PerfilPc::Personalizado;
                            }
                        }
                        self.aviso = "Pré-carga salva para a próxima partida.".into();
                    }
                    Err(e) => self.aviso = format!("Não salvei: {e}"),
                }
            }
        });
        ui.add_space(12.0);
    }

    /// A cada 2 s confere personalizar\icone e personalizar\fundo; se o arquivo mudou, recarrega
    /// (icone: gera o .ico, troca a marca, a janela e o icone dos atalhos existentes).
    fn vigiar_personalizacao(&mut self, ctx: &egui::Context) {
        if self.checado_pers.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.checado_pers = Instant::now();
        let sf = crate::personalizar::assinatura(&crate::personalizar::fundo(&self.raiz));
        if self.sig_fundo.as_ref() != Some(&sf) {
            self.sig_fundo = Some(sf);
            self.fundo_lido = false;
        }
        let si = crate::personalizar::assinatura(&crate::personalizar::icone(&self.raiz));
        if self.sig_icone.as_ref() == Some(&si) {
            return;
        }
        let primeira = self.sig_icone.is_none();
        self.sig_icone = Some(si);
        let ico = crate::personalizar::gerar_ico(&self.raiz);
        self.marca_tex = crate::personalizar::icone(&self.raiz)
            .and_then(|p| crate::personalizar::abrir(&p).ok())
            .or_else(|| crate::personalizar::padrao(crate::personalizar::PADRAO_ICONE))
            .map(|img| {
                let q = crate::personalizar::quadrado(&img, 128);
                let c = egui::ColorImage::from_rgba_unmultiplied([128, 128], q.as_raw());
                ctx.load_texture("marca", c, egui::TextureOptions::LINEAR)
            });
        self.icone_ok = false;
        // Na abertura so mexe nos atalhos se o icone deles estiver diferente; depois, a cada troca.
        if std::env::var_os("RXL_DEMO").is_none() {
            std::thread::spawn(move || atualizar_icone_atalhos(ico.as_deref(), primeira));
        }
    }

    fn escolher_fundo(&mut self) {
        let (saida, raiz) = (self.escolha_jogo.clone(), self.raiz.clone());
        self.tarefa(move || {
            let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; \
                $d.Title = 'Imagem de fundo do launcher'; $d.Filter = 'Imagens (*.png;*.jpg;*.jpeg;*.ico)|*.png;*.jpg;*.jpeg;*.ico'; \
                if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
            let s = util::rodar(util::cmd("powershell.exe").args(["-NoProfile", "-STA", "-Command", script]));
            let nome = s.texto.trim();
            if nome.is_empty() {
                return;
            }
            let arq = std::path::Path::new(nome);
            let ext = match arq.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
                Some("png") => "png",
                Some("ico") => "ico",
                _ => "jpg",
            };
            let pasta = crate::personalizar::pasta_fundo(&raiz);
            let _ = std::fs::create_dir_all(&pasta);
            for n in ["fundo.jpg", "fundo.png", "fundo.ico"] {
                let _ = std::fs::remove_file(pasta.join(n));
            }
            let msg = match std::fs::copy(arq, pasta.join(format!("fundo.{ext}"))) {
                Ok(_) => "Imagem de fundo trocada.".to_string(),
                Err(e) => format!("Não consegui copiar a imagem: {e}"),
            };
            *saida.lock().unwrap() = Some(msg);
        });
    }

    /// Seis estrelas de "procurado": acesas = ports atualizados nesta abertura. Mouse em cima acende em sequencia.
    fn estrelas(&mut self, ui: &mut egui::Ui, status: &std::collections::BTreeMap<String, String>) {
        let nivel = status.values().filter(|s| s.starts_with("ATUALIZADO")).count().min(6);
        let tam = vec2(6.0 * 22.0 + 18.0, 34.0);
        let (r, resp) = ui.allocate_exact_size(tam, Sense::hover());
        let p = ui.painter();
        p.rect(r, 8.0, branco(0x14), Stroke::new(1.0, branco(0x33)), egui::StrokeKind::Inside);
        let agora = Instant::now();
        if resp.hovered() && !self.privacidade.reduzir_movimento {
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

    fn abas() -> [(Aba, &'static str); 8] {
        [
            (Aba::Jogar, "Jogar"),
            (Aba::Ports, "Ports"),
            (Aba::Mods, "Mods"),
            (Aba::Desempenho, "Desempenho"),
            (Aba::Manutencao, "Manutenção"),
            (Aba::Ajustes, "Ajustes"),
            (Aba::Coop, "Co-op"),
            (Aba::Ajuda, "Ajuda"),
        ]
    }

    fn carregar_catalogo(&mut self) {
        *self.cat.lock().unwrap() = None;
        self.cat_pedido = true;
        let (c, r) = (self.cat.clone(), self.raiz.clone());
        self.tarefa(move || {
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
        if !self.privacidade.aceita() {
            return;
        }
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
                            RichText::new(format!("{} ports · dados de {quando} UTC{}", c.itens.len(), if c.do_cache { " (cópia local, sem rede)" } else { "" }))
                                .size(13.0)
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
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("GPU").size(13.0).color(SUAVE));
                    chip(ui, &mut self.cat_gpu, String::new(), "Todas");
                    chip(ui, &mut self.cat_gpu, "NVIDIA".into(), "NVIDIA");
                    chip(ui, &mut self.cat_gpu, "AMD".into(), "AMD");
                    chip(ui, &mut self.cat_gpu, "Intel".into(), "Intel");
                    ui.add_space(14.0);
                    ui.label(RichText::new("RT").size(13.0).color(SUAVE));
                    chip(ui, &mut self.cat_rt, 0, "Todos");
                    chip(ui, &mut self.cat_rt, 1, "Com RT");
                    chip(ui, &mut self.cat_rt, 2, "Sem RT");
                    ui.add_space(14.0);
                    ui.label(RichText::new("Ordem").size(13.0).color(SUAVE));
                    chip(ui, &mut self.cat_ranking, true, "Ranking de fps");
                    chip(ui, &mut self.cat_ranking, false, "Nota do site");
                    ui.add_space(14.0);
                    ui.checkbox(&mut self.cat_aposentados, "Mostrar aposentados");
                    ui.add(egui::TextEdit::singleline(&mut self.cat_busca).hint_text("Buscar nome ou repositório").desired_width(200.0));
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Incluir port pelo git").size(13.0).color(SUAVE));
                    ui.add(egui::TextEdit::singleline(&mut self.cat_url).hint_text("https://github.com/dono/projeto").desired_width(360.0));
                    if botao(ui, "Incluir", !self.cat_url.trim().is_empty()) {
                        acao = Some((1, self.cat_url.trim().to_string(), String::new()));
                    }
                    if !self.cat_msg.0.is_empty() {
                        ui.label(RichText::new(&self.cat_msg.0).size(13.0).color(if self.cat_msg.1 { ERRO } else { SUCESSO }));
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
                let mut filtrados: Vec<&Item> = itens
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
                if self.cat_ranking {
                    // Ranking como no site: 10 relatos ou mais na GPU, maior fps primeiro; o resto mantem a ordem da nota.
                    let g = if gpu.is_empty() { None } else { Some(gpu.as_str()) };
                    let fps_de = |i: &Item| match g {
                        Some(g) if i.por_gpu.iter().any(|(x, n, _)| x.eq_ignore_ascii_case(g) && *n >= 10) => i.fps_gpu(g),
                        None if i.relatos >= 10 => i.fps,
                        _ => None,
                    };
                    filtrados.sort_by(|a, b| fps_de(b).unwrap_or(-1.0).partial_cmp(&fps_de(a).unwrap_or(-1.0)).unwrap_or(std::cmp::Ordering::Equal));
                }
                if filtrados.is_empty() {
                    ui.label(RichText::new("Nenhum port com esses filtros.").color(SUAVE));
                    return;
                }
                ui.vertical(|ui| {
                    for (n, it) in filtrados.iter().enumerate() {
                        let no = crate::catalogo::no_launcher(&self.cfg, &it.repo);
                        egui::Frame::new().fill(cartao_fill()).stroke(Stroke::new(1.0, borda())).corner_radius(12).inner_margin(egui::Margin::symmetric(16, 10)).show(
                            ui,
                            |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(semi(format!("{}", n + 1), 18.0).color(CINZA));
                                    ui.label(semi(&it.nome, 18.0).color(TEXTO));
                                    ui.label(RichText::new(&it.repo).size(13.0).color(CINZA));
                                    if let Some(s) = it.nota {
                                        ui.label(semi(format!("{s:.0}%"), 16.0).color(OURO));
                                    }
                                    ui.label(RichText::new(it.etapa_txt()).size(13.0).color(SUCESSO));
                                    ui.label(RichText::new(if it.rt { "RT ligado" } else { "RT desligado" }).size(13.0).color(if it.rt { DESTAQUE } else { SUAVE }));
                                    if let Some(so) = it.por_so.first().filter(|x| x.1 > 0) {
                                        ui.label(RichText::new(&so.0).size(13.0).color(SUAVE));
                                    }
                                    if let Some(g) = it.gpu_principal() {
                                        ui.label(RichText::new(g).size(13.0).color(SUAVE));
                                    }
                                    if !it.status_txt().is_empty() {
                                        ui.label(RichText::new(it.status_txt()).size(13.0).color(CINZA));
                                    }
                                    if it.suspeito {
                                        ui.label(RichText::new("Relatos suspeitos").size(13.0).color(OURO)).on_hover_text(
                                            "O PortWatch marcou uma rajada de relatos em pouco tempo e de poucos testadores. O fps pode estar inflado; o launcher não o usa como top 1.",
                                        );
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    match no {
                                        Some(p) if p.ativo => {
                                            if ui.small_button("Desativar").clicked() {
                                                acao = Some((3, p.id.clone(), String::new()));
                                            }
                                            ui.label(RichText::new(format!("No launcher ({}), ativo", p.id)).size(13.0).color(SUCESSO));
                                        }
                                        Some(p) => {
                                            if ui.small_button("Ativar").on_hover_text("Confira build e exe em config\\launcher.toml antes de compilar").clicked() {
                                                acao = Some((2, p.id.clone(), String::new()));
                                            }
                                            ui.label(RichText::new(format!("No launcher ({}), desativado", p.id)).size(13.0).color(SUAVE));
                                        }
                                        None => {
                                            if ui.small_button("Incluir").on_hover_text("Só acrescenta ao launcher.toml, desativado; não baixa nem compila").clicked() {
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
                                        ui.label(RichText::new(*nome).size(13.0).color(if feita { TEXTO } else { CINZA }));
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
                                    ("Fidelidade gráfica", it.fidelidade.map(|f| format!("{:.0}%", f * 100.0)).unwrap_or("–".into()), it.barra_fid, String::new()),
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
                                                ui.label(RichText::new(*nome).size(13.0).color(TEXTO2));
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(RichText::new(valor).size(13.0).color(SUAVE));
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
                                    ui.label(RichText::new(format!("{} testadores · {} relatos · {quedas}", it.testadores, it.relatos)).size(13.0).color(CINZA));
                                    let por: Vec<String> = it.por_gpu.iter().filter(|x| x.1 > 0).filter_map(|(g, _, f)| f.map(|f| format!("{g} {f:.1} fps"))).collect();
                                    if !por.is_empty() {
                                        ui.label(RichText::new(format!("· {}", por.join(" · "))).size(13.0).color(CINZA));
                                    }
                                });
                            },
                        );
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

    fn carregar_mods(&mut self) {
        *self.mods.lock().unwrap() = None;
        self.mods_pedido = true;
        let (c, r) = (self.mods.clone(), self.raiz.clone());
        self.tarefa(move || {
            *c.lock().unwrap() = Some(crate::mods::carregar(&r));
        });
    }

    /// Aba Mods: o catalogo de mods do PortWatch, filtrado pelo port principal. So abre o link
    /// do projeto; o launcher nao baixa nem instala mod nenhum.
    fn aba_mods(&mut self, ui: &mut egui::Ui) {
        use crate::mods::{CATEGORIAS, URL_SITE};
        if !self.privacidade.aceita() {
            return;
        }
        if !self.mods_pedido {
            self.carregar_mods();
        }
        let estado = self.mods.lock().unwrap().clone();
        let principal = self.cfg.principal().cloned();
        // o site identifica o port pelo id ou pelo nome (vodka-continued, Darner...)
        let ids: Vec<String> = principal.iter().flat_map(|p| [p.id.clone(), p.nome.clone()]).collect();

        rolagem("mods-pagina").show(ui, |ui| {
            quadro(16.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    rotulo(ui, "MODS DO PORTWATCH");
                    if let Some(Ok(c)) = &estado {
                        let quando = c.atualizado.get(..16).unwrap_or(&c.atualizado).replace('T', " ");
                        ui.label(
                            RichText::new(format!("{} mods · dados de {quando} UTC{}", c.mods.len(), if c.do_cache { " (cópia local, sem rede)" } else { "" }))
                                .size(13.0)
                                .color(CINZA),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Abrir o site").clicked() {
                            abrir_url(URL_SITE);
                        }
                        if ui.add_enabled(estado.is_some(), egui::Button::new("Atualizar lista").small()).clicked() {
                            self.carregar_mods();
                        }
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Categoria").size(13.0).color(SUAVE));
                    chip(ui, &mut self.mods_cat, String::new(), "Todas");
                    for (k, nome) in CATEGORIAS {
                        chip(ui, &mut self.mods_cat, k.to_string(), nome);
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let nome = principal.as_ref().map(|p| p.nome.as_str()).unwrap_or("o principal");
                    ui.checkbox(&mut self.mods_do_principal, format!("Só os confirmados em {nome}"));
                    ui.add(egui::TextEdit::singleline(&mut self.mods_busca).hint_text("Buscar mod").desired_width(220.0));
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("O launcher só mostra a lista e abre a página do projeto. Revise o código antes de instalar qualquer mod e não instale com o jogo aberto.")
                        .size(13.0)
                        .color(CINZA),
                );
            });
            ui.add_space(16.0);
            let mods = match &estado {
                None => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Buscando os mods no PortWatch...").color(SUAVE));
                    });
                    return;
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(ERRO));
                    return;
                }
                Some(Ok(c)) => &c.mods,
            };
            let busca = self.mods_busca.trim().to_lowercase();
            let lista: Vec<_> = mods
                .iter()
                .filter(|m| self.mods_cat.is_empty() || m.categoria == self.mods_cat)
                .filter(|m| !self.mods_do_principal || m.funciona_em(&ids))
                .filter(|m| busca.is_empty() || m.nome.to_lowercase().contains(&busca) || m.repo.to_lowercase().contains(&busca) || m.descricao.to_lowercase().contains(&busca))
                .take(200)
                .collect();
            if lista.is_empty() {
                ui.label(RichText::new("Nenhum mod com esses filtros.").color(SUAVE));
                return;
            }
            for m in lista {
                egui::Frame::new().fill(cartao_fill()).stroke(Stroke::new(1.0, borda())).corner_radius(12).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.label(semi(&m.nome, 17.0).color(TEXTO));
                        ui.label(RichText::new(m.categoria_txt()).size(13.0).color(DESTAQUE));
                        if !m.versao.is_empty() {
                            ui.label(RichText::new(&m.versao).size(13.0).color(SUAVE));
                        }
                        if m.arquivado {
                            ui.label(RichText::new("parado").size(13.0).color(OURO));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Abrir projeto").on_hover_text(&m.url).clicked() {
                                abrir_url(&m.url);
                            }
                        });
                    });
                    if !m.descricao.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&m.descricao).size(14.0).color(TEXTO2)).wrap());
                    }
                    let ports: Vec<String> = m.funciona.iter().filter(|f| f.sim > 0).map(|f| format!("{} {}/{}", f.nome, f.sim, f.total)).collect();
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{} curtidas · {} estrelas{}", m.curtidas, m.estrelas, if m.atualizado.is_empty() { String::new() } else { format!(" · atualizado {}", m.atualizado) }))
                                .size(13.0)
                                .color(CINZA),
                        );
                        if !ports.is_empty() {
                            ui.label(RichText::new(format!("· funciona em: {}", ports.join(", "))).size(13.0).color(CINZA));
                        }
                    });
                });
                ui.add_space(8.0);
            }
        });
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
                            .map(|x| vec![x.port.clone(), x.partidas.to_string(), fmt1(x.fps), fmt1(x.low), fmt1(x.tela), format!("{:.0}", x.minutos), x.ultima.clone()])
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
                ui.horizontal_wrapped(|ui| {
                    if botao(ui, "Privacidade e acessibilidade", true) {
                        self.privacidade_aberta = true;
                    }
                    if botao(ui, "Enviar diagnóstico", true) {
                        self.abrir_diagnostico();
                    }
                });
                ui.add_space(16.0);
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
                ui.label(RichText::new("O principal é o que atualiza sozinho ao abrir e serve de modelo para os ports incluídos.").size(13.0).color(SUAVE));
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
                    if botao(ui, "Criar atalhos", std::env::var_os("RXL_DEMO").is_none()) {
                        self.aviso = criar_atalhos().unwrap_or_else(|e| format!("atalhos: {e}"));
                    }
                    if botao(ui, "Desinstalar Syncthing", livre && !self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed) && std::env::var_os("RXL_DEMO").is_none())
                    {
                        let arq = self.raiz.0.join(r"arquivo\syncthing");
                        let jogo = self.cfg.jogo(&self.raiz).and_then(|j| j.parent().map(|p| p.to_path_buf()));
                        self.aviso = "Desinstalando o Syncthing; o resultado aparece no registro abaixo.".into();
                        self.tarefa(move || desinstalar_syncthing(&arq, jogo.as_deref()));
                    }
                });
                ui.add_space(4.0);
                egui::Frame::new().fill(branco(0x0D)).stroke(Stroke::new(1.0, borda())).corner_radius(12).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    rotulo(ui, "TOKEN DO GITHUB (OPCIONAL, SÓ LEITURA)");
                    ui.label(
                        RichText::new(if self.tem_token {
                            "Guardado no Gerenciador de Credenciais do Windows."
                        } else {
                            "Nenhum, e não precisa: o launcher se atualiza sozinho pelo repositório público. O token só aumenta o limite de consultas ao GitHub."
                        })
                        .color(SUAVE),
                    );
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
                            self.tarefa(move || {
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
                    ui.label(RichText::new("Como criar o token: aba Como usar > Token do GitHub.").size(13.0).color(SUAVE));
                });
                ui.add_space(8.0);
                egui::Frame::new().fill(ELEVADO).corner_radius(10).inner_margin(16).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical().id_salt("log").max_height(240.0).stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                        for l in util::linhas_log() {
                            ui.label(RichText::new(l).monospace().size(13.0).color(SUAVE));
                        }
                    });
                });
            });
        });
    }

    fn aba_ajuda(&mut self, ui: &mut egui::Ui) {
        cartao(ui, 24.0, |ui| {
            rolagem("ajuda").show(ui, |ui| {
                ui.label(semi("Controle no launcher", 20.0).color(DESTAQUE));
                ui.label("D-pad/analógico: campo anterior (cima/esquerda) ou próximo (baixo/direita). A confirma, B volta, LB/RB trocam de aba, Start joga. LT/RT rolam a página.");
                ui.label("X alterna edição: use as setas para mudar valores numéricos ou selecionar opções de uma lista. Y abre o teclado no campo de texto; nele A digita, X apaga, Y alterna maiúsculas e B conclui. Suporte a controles XInput.");
                ui.horizontal_wrapped(|ui| {
                    if botao(ui, "Privacidade e acessibilidade", true) { self.privacidade_aberta = true; }
                    if botao(ui, "Enviar diagnóstico", true) { self.abrir_diagnostico(); }
                });
                ui.add_space(16.0);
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
                    ui.add_space(8.0);
                }
            });
        });
    }

    /// Grade uniforme, edição local e validação antes de qualquer gravação.
    fn aba_ajustes(&mut self, ui: &mut egui::Ui, jogando: Option<&str>) {
        use crate::config::PerfilPc;
        let Some(port) = self.cfg.port(&self.sel).cloned().or_else(|| self.cfg.ativos().next().cloned()) else {
            cartao(ui, 24.0, |ui| ui.label("Nenhum port ativo. Inclua um na aba Ports."));
            return;
        };
        if self.ajuste.as_ref().is_none_or(|(id, _)| *id != port.id) {
            self.ajuste = Some((port.id.clone(), port.ajustes_efetivos()));
            self.ajuste_msg = (String::new(), false);
            self.confirmar_avisos = false;
        }
        let salvo = port.ajustes_efetivos();
        let larp = port.usa_larp();
        let aberto = jogando.is_some() || self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed);
        cartao(ui, 24.0, |ui| {
            ui.label(semi("Configurações do jogo", 28.0));
            ui.label(RichText::new("Ajuste, confira os avisos e salve. As mudanças valem na próxima partida.").color(SUAVE));
            let altura = (ui.available_height() - 72.0).max(100.0);
            rolagem("ajustes-pagina").max_height(altura).show(ui, |ui| {
                largura_chips(ui);
                ui.horizontal_wrapped(|ui| {
                    for p in self.cfg.ativos() {
                        if chip_sel(ui, p.id == port.id, &p.nome) {
                            self.sel = p.id.clone();
                        }
                    }
                });
                let a = &mut self.ajuste.as_mut().unwrap().1;
                let antes = a.clone();
                egui::CollapsingHeader::new(format!("Perfil de hardware · {}", a.perfil_pc.nome())).show(ui, |ui| {
                    ui.add_enabled_ui(larp, |ui| {
                        largura_chips(ui);
                        ui.horizontal_wrapped(|ui| {
                            for (perfil, nome) in
                                [(PerfilPc::Rian, "PC Rian · 16 GB"), (PerfilPc::Henrik, "PC Henrik · 8 GB"), (PerfilPc::Personalizado, "Personalizado")]
                            {
                                if chip_sel(ui, a.perfil_pc == perfil, nome) {
                                    a.aplicar_perfil(perfil);
                                }
                            }
                        });
                        ui.label(RichText::new("Rian: RTX 5060 Ti · Henrik: RTX 3050. O preset substitui os valores da tela; Salvar confirma.").size(13.0).color(SUAVE));
                    });
                });
                ui.label(
                    RichText::new(format!(
                        "GPU: {} · VRAM: {} (estimativa do adaptador registrado).",
                        if self.gpu.nome.is_empty() { "não identificada" } else { &self.gpu.nome },
                        self.gpu.vram_mb.map(|m| format!("{} GB", m / 1024)).unwrap_or_else(|| "não identificada".into())
                    ))
                    .size(13.0)
                    .color(SUAVE),
                );
                ui.add_space(8.0);
                let apos_perfil = a.clone();
                let n = colunas(ui.available_width(), 3);
                ui.spacing_mut().item_spacing.x = 16.0;
                let largura = ((ui.available_width() - 16.0 * (n - 1) as f32) / n as f32).floor();
                let titulos = ["Console e resolução", "DLSS e geração de quadros", "Desempenho", "Controle e janela", "Pré-carga", "Durante a partida"];
                for linha in 0..titulos.len().div_ceil(n) {
                    ui.columns(n, |colunas| {
                        for (coluna, ui) in colunas.iter_mut().enumerate() {
                            let i = linha * n + coluna;
                            let Some(nome) = titulos.get(i) else {
                                continue;
                            };
                            let cartao = quadro(16.0).fill(ELEVADO).show(ui, |ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(largura - 34.0);
                                    ui.set_min_height(384.0);
                                    ui.label(semi(*nome, 20.0));
                                    ui.add_space(8.0);
                                    ui.data_mut(|d| d.insert_temp(id_chip(), (largura - 34.0).max(1.0)));
                                    ui.add_enabled_ui(larp || i == 5, |ui| match i {
                                        0 => {
                                            for (v, t) in [("series-x", "Series X"), ("series-s", "Series S · mais leve")] {
                                                chip(ui, &mut a.console, v.to_string(), t);
                                            }
                                            rotulo(ui, "RESOLUÇÃO DE SAÍDA");
                                            for (v, t) in [("1080p", "1080p"), ("1440p", "1440p"), ("4k", "4K")] {
                                                chip(ui, &mut a.resolucao, v.to_string(), t);
                                            }
                                            ui.label(RichText::new("Series S usa saída 1080p.").color(SUAVE));
                                        }
                                        1 => {
                                            ui.checkbox(&mut a.dlss, "Usar DLSS");
                                            egui::ComboBox::from_id_salt("escala-dlss")
                                                .width(largura - 50.0)
                                                .selected_text(match a.escala.as_str() {
                                                    "quality" => "Qualidade",
                                                    "balanced" => "Equilibrado",
                                                    _ => "Desempenho",
                                                })
                                                .show_ui(ui, |ui| {
                                                    for (v, t) in [("quality", "Qualidade"), ("balanced", "Equilibrado"), ("performance", "Desempenho")] {
                                                        ui.selectable_value(&mut a.escala, v.into(), t);
                                                    }
                                                });
                                            rotulo(ui, "GERAÇÃO DE QUADROS");
                                            for (v, t) in [("off", "Desligada"), ("2x", "2x"), ("3x", "3x"), ("4x", "4x")] {
                                                chip(ui, &mut a.frame_gen, v.to_string(), t);
                                            }
                                        }
                                        2 => {
                                            rotulo(ui, "LIMITE DE FPS");
                                            for valor in [60, 100, 144] {
                                                if chip_sel(ui, a.fps == valor, &format!("{valor} fps")) {
                                                    a.fps = valor;
                                                }
                                            }
                                            ui.add_sized(
                                                [largura - 34.0, 40.0],
                                                egui::DragValue::new(&mut a.fps).range(1..=1000).prefix("Personalizado: ").suffix(" fps"),
                                            );
                                            ui.add_space(8.0);
                                            ui.checkbox(&mut a.rt, "Ray tracing por hardware");
                                            ui.label(RichText::new("Desligar RT reduz o custo na GPU.").color(SUAVE));
                                        }
                                        3 => {
                                            rotulo(ui, "BOTÕES NA TELA DO JOGO");
                                            for (v, t) in [("playstation", "PlayStation"), ("xbox", "Xbox"), ("keys", "Teclado e mouse")] {
                                                chip(ui, &mut a.controle, v.to_string(), t);
                                            }
                                            rotulo(ui, "MODO DE TELA");
                                            for (v, t) in [("borderless", "Tela cheia sem borda"), ("windowed", "Janela")] {
                                                chip(ui, &mut a.tela, v.to_string(), t);
                                            }
                                        }
                                        4 => {
                                            ui.checkbox(&mut a.precarregar, "Preparar variantes extras de shaders");
                                            ui.label(RichText::new("Primeira abertura mais demorada; pode reduzir engasgos depois.").color(SUAVE));
                                            rotulo(ui, "THREADS (0 = AUTOMÁTICO)");
                                            ui.add_sized([largura - 34.0, 40.0], egui::DragValue::new(&mut a.threads_precarga).range(0..=32));
                                            rotulo(ui, "CACHE NA RAM (NÃO É VRAM)");
                                            ui.add_sized([largura - 34.0, 40.0], egui::DragValue::new(&mut a.blobs_memoria_mb).range(0..=4096).speed(64.0).suffix(" MB"));
                                        }
                                        _ => {
                                            ui.checkbox(&mut a.esconder_mouse, "Esconder mouse ao usar controle");
                                            ui.checkbox(&mut a.tela_acordada, "Manter a tela acordada");
                                            ui.add_enabled(larp, egui::Checkbox::new(&mut a.painel, "Painel compacto de FPS"));
                                            ui.add_enabled(larp, egui::Checkbox::new(&mut a.ldr_menu, "Usar LDR Menu (F4)"));
                                            ui.label(RichText::new("O co-op tem consentimento separado em Privacidade.").color(SUAVE));
                                            if !larp {
                                                ui.label("Este port usa ajustes gráficos próprios. Aqui valem mouse e tela acordada.");
                                            }
                                        }
                                    });
                                });
                            });
                            realce(ui, &cartao.response, true);
                        }
                    });
                    ui.add_space(16.0);
                }
                a.marcar_personalizado_se_mudou(&apos_perfil);
                if *a != antes {
                    self.confirmar_avisos = false;
                    self.ajuste_msg = (String::new(), false);
                }
                let achados = crate::validacao::do_port(a, &port, &self.raiz, &self.gpu);
                if !achados.is_empty() {
                    ui.add_space(16.0);
                    ui.label(semi("Confira antes de salvar", 20.0));
                    for achado in &achados {
                        ui.label(RichText::new(format!("{} {}", if achado.impede { "Corrigir:" } else { "Atenção:" }, achado.mensagem)).color(if achado.impede {
                            ERRO
                        } else {
                            OURO
                        }));
                    }
                    if achados.iter().any(|x| x.impede) && botao(ui, "Corrigir dependências", true) {
                        if a.console == "series-s" {
                            a.resolucao = "1080p".into();
                        }
                        if !a.dlss {
                            a.frame_gen = "off".into();
                        }
                        a.perfil_pc = PerfilPc::Personalizado;
                        self.confirmar_avisos = false;
                    }
                    if achados.iter().any(|x| !x.impede) {
                        ui.checkbox(&mut self.confirmar_avisos, "Li os avisos de compatibilidade e quero manter estes ajustes.");
                    }
                }
            });
            ui.separator();
            let a = self.ajuste.as_ref().unwrap().1.clone();
            let achados = crate::validacao::do_port(&a, &port, &self.raiz, &self.gpu);
            let pode = !achados.iter().any(|x| x.impede) && (self.confirmar_avisos || !achados.iter().any(|x| !x.impede));
            ui.horizontal_wrapped(|ui| {
                if botao_principal(ui, "Salvar ajustes", a != salvo && pode).clicked() {
                    self.ajuste_msg = match crate::config::gravar_ajustes(&self.raiz, &port.id, &a) {
                        Ok(()) => {
                            if let Some(p) = self.cfg.ports.iter_mut().find(|p| p.id == port.id) {
                                p.ajustes = Some(a.clone());
                            }
                            ("Ajustes salvos. Valem na próxima partida.".into(), false)
                        }
                        Err(e) => (format!("Não foi possível salvar: {e}"), true),
                    };
                }
                if botao(ui, "Desfazer alterações", a != salvo) {
                    self.ajuste.as_mut().unwrap().1 = salvo;
                    self.confirmar_avisos = false;
                }
                if !pode {
                    ui.label(RichText::new("Confira os avisos ao fim da lista.").color(OURO));
                } else if aberto {
                    ui.label(RichText::new("Jogo aberto: mudanças na próxima partida.").color(OURO));
                }
            });
            if !self.ajuste_msg.0.is_empty() {
                ui.label(RichText::new(&self.ajuste_msg.0).color(if self.ajuste_msg.1 { ERRO } else { SUCESSO }));
            }
        });
    }

    fn aba_coop(&mut self, ui: &mut egui::Ui, jogando: Option<&str>) {
        use crate::coop::{Convite, Fase, Papel, Sala};
        use std::sync::atomic::Ordering;
        if let Some(m) = self.ldr_msg.lock().unwrap().take() {
            self.coop_msg = m;
        }
        if !self.privacidade.permitir_coop || !self.privacidade.permitir_remoto {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Recursos de rede precisam do seu consentimento separado.").color(OURO));
                if botao(ui, "Revisar privacidade", true) {
                    self.privacidade_aberta = true;
                }
            });
        }
        let status = self.sala.as_ref().map(|s| s.ver());
        if self.sala.is_some() || self.ldr_rodando.load(Ordering::SeqCst) || self.remoto_rodando.load(Ordering::SeqCst) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        let aberto = jogando.is_some() || self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed);
        let pronto = crate::ldr::pronto(&self.raiz);
        let compilando = self.ldr_rodando.load(Ordering::SeqCst);
        cartao(ui, 24.0, |ui| {
            ui.label(semi("Co-op", 26.0).color(TEXTO));
            ui.label(
                RichText::new("Opcional. Até 4 amigos no mesmo mapa, cada um no seu modo história, com o LDR Menu no jogo. Ligação direta entre os PCs, sem servidor.")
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
                            ui.add_space(8.0);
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
                                    ui.add_space(8.0);
                                    ui.label(RichText::new("Criar (você é o anfitrião)").strong());
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Porta UDP:");
                                        ui.add(egui::DragValue::new(&mut self.coop_prefs.porta).range(1024..=65535));
                                        ui.label("IP público (opcional):");
                                        ui.add(egui::TextEdit::singleline(&mut self.coop_prefs.ip_publico).desired_width(130.0).hint_text("só com a porta liberada"));
                                    });
                                    if botao_principal(ui, "Criar sala", self.privacidade.permitir_coop && std::env::var_os("RXL_DEMO").is_none()).clicked() {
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
                                    if botao_principal(ui, "Entrar", self.privacidade.permitir_coop && !self.coop_convite.trim().is_empty() && std::env::var_os("RXL_DEMO").is_none()).clicked() {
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
                            let ocupado = self.remoto_rodando.load(Ordering::SeqCst) || !self.privacidade.permitir_remoto;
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
                            ui.add_space(8.0);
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
                                if botao(ui, "Parear", self.privacidade.permitir_remoto && tem_ml && !host.is_empty() && std::env::var_os("RXL_DEMO").is_none()) {
                                    let pin = crate::remoto::novo_pin();
                                    *self.remoto_msg.lock().unwrap() = match crate::remoto::parear(&host, &pin) {
                                        Ok(()) => (format!("PIN {pin}: no PC anfitrião, abra o painel do Sunshine > PIN e digite {pin}. Só uma vez por PC."), false),
                                        Err(e) => (e, true),
                                    };
                                    self.remoto_pin = pin;
                                }
                            });
                            if botao_principal(ui, "Jogar no PC do anfitrião", self.privacidade.permitir_remoto && tem_ml && !host.is_empty() && std::env::var_os("RXL_DEMO").is_none()).clicked() {
                                *self.remoto_msg.lock().unwrap() = match crate::remoto::jogar(&host) {
                                    Ok(()) => ("Abrindo a transmissão. O jogo abre sozinho no PC anfitrião (port principal).".into(), false),
                                    Err(e) => (e, true),
                                };
                            }
                            ui.label(RichText::new("Fora de casa: os dois PCs no Tailscale e o endereço 100.x do anfitrião. Precisa de uns 20 Mbps de upload no anfitrião.").size(13.0).color(SUAVE));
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
        if std::env::var_os("RXL_DEMO").is_some() || !self.privacidade.permitir_remoto || self.remoto_rodando.swap(true, Ordering::SeqCst) {
            return;
        }
        *self.remoto_msg.lock().unwrap() = (aviso.into(), false);
        let (rodando, msg) = (self.remoto_rodando.clone(), self.remoto_msg.clone());
        self.tarefa(move || {
            let r = f();
            *msg.lock().unwrap() = match r {
                Ok(m) => (m, false),
                Err(e) => (e, true),
            };
            rodando.store(false, Ordering::SeqCst);
        });
    }

    fn preparar_ldr(&mut self) {
        if std::env::var_os("RXL_DEMO").is_some() {
            self.aviso = "Ação indisponível na demonstração offline.".into();
            return;
        }
        use std::sync::atomic::Ordering;
        if self.ldr_rodando.swap(true, Ordering::SeqCst) {
            return;
        }
        let (r, rodando, msg) = (self.raiz.clone(), self.ldr_rodando.clone(), self.ldr_msg.clone());
        let f = self.p.lock().unwrap().ferramentas.clone();
        self.coop_msg = ("Compilando o LDR Menu (acompanhe no log da aba Manutenção)...".into(), false);
        self.tarefa(move || {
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
        if std::env::var_os("RXL_DEMO").is_some() {
            self.aviso = "Ação indisponível na demonstração offline.".into();
            return;
        }
        let (c, r, pp) = (self.cfg.clone(), self.raiz.clone(), self.p.clone());
        pp.lock().unwrap().erro = None;
        pp.lock().unwrap().ocupado = Some("Preparando tarefa…".into());
        self.tarefa(move || {
            if !crate::checar_tudo(&c, &r, &pp).is_empty() {
                pp.lock().unwrap().janela = true;
            }
        });
    }

    /// Janela "Atualizacoes disponiveis": o que mudou em cada item e caixas para escolher.
    fn janela_atualizacoes(&mut self, ctx: &egui::Context, checagem: &[crate::ports::Checagem], livre: bool) {
        let quadro = egui::Frame::new().fill(SUPERFICIE).stroke(Stroke::new(1.0, LINHA)).corner_radius(16).inner_margin(24);
        let mut fechar = false;
        let mut atualizar = false;
        let r = egui::Modal::new(egui::Id::unique("janela-atualizacoes")).frame(quadro).show(ctx, |ui| {
            ui.set_width(660.0_f32.min(ctx.content_rect().width() - 64.0));
            ui.label(semi("Atualizações", 24.0).color(TEXTO));
            let novas = checagem.iter().filter(|c| c.novidade).count();
            ui.label(
                RichText::new(if novas == 0 { "Tudo em dia.".to_string() } else { format!("{novas} item(ns) com versão nova. Marque o que atualizar.") }).color(SUAVE),
            );
            ui.add_space(8.0);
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
                            ui.label(RichText::new(e).size(13.0).color(ERRO));
                        } else if c.novidade {
                            ui.label(RichText::new(format!("instalado: {}   →   novo: {}", c.instalado, c.novo)).size(12.5).color(TEXTO2));
                            for l in &c.resumo {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("•").size(13.0).color(DESTAQUE));
                                    ui.label(RichText::new(l).size(13.0).color(SUAVE));
                                });
                            }
                        } else {
                            ui.label(RichText::new(format!("versão {}", c.novo)).size(13.0).color(SUAVE));
                        }
                    });
                    ui.add_space(8.0);
                }
            });
            if self.jogo_aberto_na_janela {
                ui.add_space(8.0);
                ui.label(RichText::new("O jogo está aberto: o que você marcar atualiza quando ele fechar. O launcher nunca fecha o jogo.").color(OURO));
            }
            if !livre {
                ui.label(RichText::new("Já tem uma atualização rodando; espere ela terminar.").color(SUAVE));
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                let algum = self.marcados.values().any(|m| *m);
                if botao_principal(ui, "Atualizar selecionados", algum && livre && std::env::var_os("RXL_DEMO").is_none()).clicked() {
                    atualizar = true;
                }
                ui.add_space(8.0);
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
            self.aviso =
                if self.jogo_aberto_na_janela { format!("Agendado para quando o jogo fechar: {}", ids.join(", ")) } else { format!("Atualizando: {}", ids.join(", ")) };
            self.tarefa(move || crate::atualizar_itens(&c, &r, &pp, &ids, false));
            fechar = true;
        }
        if fechar {
            self.janela_aberta = false;
        }
    }

    fn escolher_jogo(&mut self) {
        let (saida, raiz) = (self.escolha_jogo.clone(), self.raiz.clone());
        let usa_toml = !self.cfg.jogo.trim().is_empty();
        self.tarefa(move || {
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
            let gravado =
                std::fs::create_dir_all(&pasta).and_then(|_| std::fs::write(&destino, &arq)).map_err(|e| format!("Não consegui gravar {}: {e}", destino.display()));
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
        if std::env::var_os("RXL_DEMO").is_some() {
            self.aviso = "Ação indisponível na demonstração offline.".into();
            return;
        }
        let (c, r, pp) = (self.cfg.clone(), self.raiz.clone(), self.p.clone());
        pp.lock().unwrap().erro = None;
        pp.lock().unwrap().ocupado = Some("Preparando tarefa…".into());
        self.tarefa(move || crate::verificar_tudo(&c, &r, &pp, so.as_deref(), forcar, false));
    }

    /// Pergunta ao clicar Jogar: continuar o proprio jogo ou comecar do save avancado.
    fn janela_save(&mut self, ctx: &egui::Context) {
        let Some(port) = self.pedir_save.clone() else { return };
        let quadro = egui::Frame::new().fill(SUPERFICIE).stroke(Stroke::new(1.0, LINHA)).corner_radius(16).inner_margin(24);
        let mut escolha: Option<bool> = None;
        let mut fechar = false;
        let r = egui::Modal::new(egui::Id::unique("janela-save")).frame(quadro).show(ctx, |ui| {
            ui.set_width(520.0_f32.min(ctx.content_rect().width() - 64.0));
            ui.label(semi("Como quer começar?", 24.0).color(TEXTO));
            ui.label(RichText::new(format!("{} · escolha o save desta partida.", port.nome)).color(SUAVE));
            ui.add_space(16.0);
            if botao_jogar(ui, "Continuar meu jogo", true, vec2(ui.available_width(), 56.0)).clicked() {
                escolha = Some(false);
            }
            ui.add_space(10.0);
            if botao_fantasma(ui, "Começar do save 53% (teste mais à frente)", true)
                .on_hover_text("Baixa o save de 53% do GitHub, guarda um backup dos seus saves em dados\\backup-saves e coloca o 53% como o mais recente. No jogo, carregue o save mais recente.")
                .clicked()
            {
                escolha = Some(true);
            }
            ui.add_space(10.0);
            if ui.button("Cancelar").clicked() {
                fechar = true;
            }
        });
        if r.should_close() || fechar {
            self.pedir_save = None;
        }
        if let Some(s53) = escolha {
            self.pedir_save = None;
            self.jogar(ctx, port, s53);
        }
    }

    fn jogar(&mut self, ctx: &egui::Context, port: Port, save53: bool) {
        if std::env::var_os("RXL_DEMO").is_some() {
            self.aviso = "Demonstração: execução do jogo desativada.".into();
            return;
        }
        let em_tarefa = {
            let p = self.p.lock().unwrap();
            p.ocupado.is_some() || p.jogando.is_some()
        };
        if em_tarefa || self.jogo_aberto.load(std::sync::atomic::Ordering::Relaxed) || !port.exe_instalado(&self.raiz).is_file() {
            self.aviso = "Jogar indisponível: confira a instalação e aguarde a tarefa ou partida atual terminar.".into();
            return;
        }
        if crate::validacao::do_port(&port.ajustes_efetivos(), &port, &self.raiz, &self.gpu).iter().any(|x| x.impede) {
            self.aba = Aba::Ajustes;
            self.aviso = "Corrija os ajustes incompatíveis antes de jogar.".into();
            return;
        }
        let (c, r, pp, ctx2) = (self.cfg.clone(), self.raiz.clone(), self.p.clone(), ctx.clone());
        pp.lock().unwrap().jogando = Some(port.id.clone());
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        self.tarefa(move || {
            if save53 {
                if let Err(e) = crate::save_avancado::aplicar(&r) {
                    util::log(format!("jogar: {e}"));
                    let mut g = pp.lock().unwrap();
                    g.erro = Some(e);
                    g.jogando = None;
                    ctx2.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx2.request_repaint();
                    return;
                }
            }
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
/// Faixa translucida da cor de fundo, alfa de `a` para `b` (de cima para baixo ou da esquerda para a direita).
fn degrade(p: &egui::Painter, r: Rect, a: u8, b: u8, vertical: bool) {
    let cor = |x: u8| Color32::from_rgba_unmultiplied(0x0B, 0x05, 0x18, x);
    let (c0, c1, c2, c3) = if vertical { (cor(a), cor(a), cor(b), cor(b)) } else { (cor(a), cor(b), cor(b), cor(a)) };
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.left_top(), c0);
    m.colored_vertex(r.right_top(), c1);
    m.colored_vertex(r.right_bottom(), c2);
    m.colored_vertex(r.left_bottom(), c3);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

fn carregar_fundo(ctx: &egui::Context, raiz: &Raiz) -> Option<egui::TextureHandle> {
    // Ordem: raiz\personalizar\fundo, depois o fundo padrao embutido do repositorio, depois a cena.
    let img = match crate::personalizar::fundo(raiz) {
        Some(arq) => match crate::personalizar::abrir(&arq) {
            Ok(i) => i,
            Err(e) => {
                util::log(format!("Imagem de fundo {}: {e}", arq.display()));
                return None;
            }
        },
        None => crate::personalizar::padrao(crate::personalizar::PADRAO_FUNDO)?,
    };
    // Ate 2560 de largura: nitida em 1440p sem pesar na memoria de video.
    let img = if img.width() > 2560 { img.resize(2560, u32::MAX, image::imageops::FilterType::Triangle) } else { img };
    let rgba = img.to_rgba8();
    let c = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
    Some(ctx.load_texture("fundo", c, egui::TextureOptions::LINEAR))
}

/// Marca: o icone de personalizar\icone (ou o selo "RX") e o nome, no tamanho pedido.
fn marca(ui: &mut egui::Ui, tam: f32, icone: Option<&egui::TextureHandle>) {
    let (r, _) = ui.allocate_exact_size(vec2(tam, tam), Sense::hover());
    let p = ui.painter();
    if let Some(tex) = icone {
        p.image(tex.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        ui.add_space(8.0);
        ui.label(semi("Runtime", tam * 0.7).color(TEXTO));
        ui.label(semi("Xbox", tam * 0.7).color(DESTAQUE));
        return;
    }
    p.rect_filled(r, tam * 0.22, DESTAQUE);
    p.rect_filled(Rect::from_min_max(pos2(r.min.x, r.center().y), r.max), tam * 0.22, Color32::from_rgba_unmultiplied(0x6A, 0x2C, 0xC8, 0x70));
    p.text(r.center(), egui::Align2::CENTER_CENTER, "RX", egui::FontId::new(tam * 0.42, egui::FontFamily::Name("semi".into())), Color32::WHITE);
    ui.add_space(8.0);
    ui.label(semi("Runtime", tam * 0.7).color(TEXTO));
    ui.label(semi("Xbox", tam * 0.7).color(DESTAQUE));
}

/// Botao discreto sobre a imagem: so texto, ganha fundo e brilho ao passar o mouse ou com foco.
fn botao_fantasma(ui: &mut egui::Ui, texto: &str, ativo: bool) -> egui::Response {
    let b = egui::Button::new(RichText::new(texto).size(15.0).color(TEXTO)).fill(branco(0x12)).stroke(Stroke::new(1.0, branco(0x2A))).corner_radius(10).min_size(vec2(0.0, 40.0));
    let r = ui.add_enabled(ativo, b).on_hover_cursor(egui::CursorIcon::PointingHand);
    realce(ui, &r, false);
    r
}

fn botao_icone(ui: &mut egui::Ui, icone: &str, ativo: bool) -> egui::Response {
    let b = egui::Button::new(RichText::new(icone).size(24.0).color(TEXTO)).fill(branco(0x14)).stroke(Stroke::new(1.0, branco(0x2A))).corner_radius(18);
    let r = ui.add_enabled(ativo, b.min_size(vec2(64.0, 76.0))).on_hover_cursor(egui::CursorIcon::PointingHand);
    realce(ui, &r, false);
    r
}

/// O botao Jogar: rosa cheio, texto grande e halo pulsando devagar (1 Hz) com mouse ou foco.
fn botao_jogar(ui: &mut egui::Ui, texto: &str, ativo: bool, tam: egui::Vec2) -> egui::Response {
    let b = egui::Button::new(semi(texto, 30.0).color(Color32::WHITE)).fill(DESTAQUE).corner_radius(18).min_size(tam);
    let r = ui.add_enabled(ativo, b).on_hover_cursor(egui::CursorIcon::PointingHand);
    let reduzir = ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::unique("reduzir-movimento"))).unwrap_or(false);
    let quente = r.enabled() && (r.hovered() || r.has_focus());
    let k = if reduzir { f32::from(quente) } else { ui.ctx().animate_bool_with_time(r.id.with("halo"), quente, 0.2) };
    if k > 0.0 {
        let pulso = if reduzir { 1.0 } else { 0.6 + 0.4 * (0.5 + 0.5 * (ui.input(|i| i.time) as f32 * std::f32::consts::TAU).sin()) };
        let cor = if r.has_focus() { OURO } else { DESTAQUE };
        for i in 1..=5 {
            let a = k * pulso * (0.22 - 0.04 * i as f32);
            ui.painter().rect_stroke(r.rect.expand(i as f32 * 2.0), 18.0 + i as f32 * 2.0, Stroke::new(2.0, cor.gamma_multiply(a)), egui::StrokeKind::Outside);
        }
        if r.has_focus() {
            ui.painter().rect_stroke(r.rect, 18, Stroke::new(2.0, OURO), egui::StrokeKind::Inside);
        }
        if quente && !reduzir {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
    }
    r
}

/// Aba da gaveta: texto, sublinhado rosa na ativa.
fn aba_link(ui: &mut egui::Ui, texto: &str, sel: bool) -> egui::Response {
    let b = egui::Button::new(semi(texto, 16.0).color(if sel { TEXTO } else { SUAVE })).fill(if sel { branco(0x10) } else { Color32::TRANSPARENT }).stroke(Stroke::NONE).corner_radius(8).min_size(vec2(0.0, 40.0));
    let r = ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand);
    let k = ui.ctx().animate_bool_with_time(r.id.with("sub"), sel || r.hovered(), 0.16);
    if k > 0.0 {
        let w = r.rect.width() * k;
        let y = r.rect.max.y + 2.0;
        ui.painter().hline((r.rect.center().x - w / 2.0)..=(r.rect.center().x + w / 2.0), y, Stroke::new(2.0, if sel { DESTAQUE } else { branco(0x60) }));
    }
    realce(ui, &r, false);
    r
}

fn grupo(ui: &mut egui::Ui,titulo: &str, var: &str, f: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(branco(0x0A)).stroke(Stroke::new(1.0, borda())).corner_radius(12).inner_margin(egui::Margin::symmetric(16, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        rotulo(ui, titulo);
        largura_chips(ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(ESPACO_CHIP, ESPACO_CHIP);
            f(ui)
        });
        ui.label(RichText::new("ⓘ Detalhes").size(13.0).color(CINZA)).on_hover_text(var);
    });
    ui.add_space(8.0);
}

fn id_chip() -> egui::Id {
    egui::Id::NULL.with("largura_chip")
}

const ALTURA_CHIP: f32 = 40.0;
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
    let cw = ui.data(|d| d.get_temp::<f32>(id_chip())).unwrap_or(CHIP_MIN).min(ui.available_width().max(1.0));
    let b = egui::Button::new(RichText::new(if sel { format!("✓ {texto}") } else { texto.to_owned() }).size(14.0).color(TEXTO))
        .fill(if sel { ACENTO_FUNDO } else { branco(0x10) })
        .stroke(Stroke::new(1.0, if sel { DESTAQUE } else { borda() }))
        .truncate()
        .corner_radius(10);
    let r = ui.add_sized(vec2(cw, ALTURA_CHIP), b).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(texto);
    realce(ui, &r, false);
    r.clicked()
}

/// Ha quanto tempo foi gravado o arquivo mais recente da pasta de saves (ate 3 niveis abaixo).
fn save_mais_recente(dir: &std::path::Path) -> Option<String> {
    fn mais_novo(d: &std::path::Path, nivel: u8, melhor: &mut Option<std::time::SystemTime>) {
        let Ok(ls) = std::fs::read_dir(d) else { return };
        for e in ls.flatten() {
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                if nivel < 3 {
                    mais_novo(&e.path(), nivel + 1, melhor);
                }
            } else if let Ok(t) = md.modified() {
                if melhor.is_none_or(|m| t > m) {
                    *melhor = Some(t);
                }
            }
        }
    }
    let mut melhor = None;
    mais_novo(dir, 0, &mut melhor);
    let s = std::time::SystemTime::now().duration_since(melhor?).unwrap_or_default().as_secs();
    Some(match s {
        0..120 => "agora há pouco".into(),
        120..7200 => format!("há {} min", s / 60),
        7200..172_800 => format!("há {} h", s / 3600),
        _ => format!("há {} dias", s / 86_400),
    })
}

fn chip<T: PartialEq + Clone>(ui: &mut egui::Ui, atual: &mut T, valor: T, texto: &str) {
    if chip_sel(ui, *atual == valor, texto) {
        *atual = valor;
    }
}

/// Colunas conforme a largura da janela (no maximo `max`).
fn colunas(w: f32, max: usize) -> usize {
    (if w >= 1100.0 {
        3
    } else if w >= 720.0 {
        2
    } else {
        1
    })
    .min(max)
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
            ui.label(RichText::new(*c).size(13.0).color(SUAVE));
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
fn controle_precarga(ui: &mut egui::Ui, a: &mut crate::config::Ajustes, larp: bool) -> bool {
    let mudou = ui.add_enabled(larp, egui::Checkbox::new(&mut a.precarregar, "Pré-carregar shaders e pipelines")).changed();
    ui.label(
        RichText::new(if larp { "Primeira abertura demora mais; menos engasgos depois. O cache aprende conforme você joga." } else { "Não suportado por este port." })
            .size(13.0)
            .color(SUAVE),
    );
    mudou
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

/// Icone para os atalhos: o .ico de personalizar\icone, ou o embutido no exe.
fn local_icone(exe: &std::path::Path) -> String {
    let raiz = Raiz::descobrir();
    let ico = crate::personalizar::ico_gerado(&raiz);
    if crate::personalizar::icone(&raiz).is_some() && ico.is_file() {
        ico.to_string_lossy().replace('\'', "''") + ",0"
    } else {
        exe.to_string_lossy().replace('\'', "''") + ",0"
    }
}

/// Troca o icone dos atalhos "Runtime Xbox" que ja existem (nao cria atalho novo).
/// Na abertura (`so_se_diferente`) so grava quando o icone deles nao for o esperado.
fn atualizar_icone_atalhos(ico: Option<&std::path::Path>, so_se_diferente: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let alvo = match ico {
        Some(i) => i.to_string_lossy().replace('\'', "''") + ",0",
        None => exe.to_string_lossy().replace('\'', "''") + ",0",
    };
    let exe_s = exe.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$sh = New-Object -ComObject WScript.Shell; \
         foreach ($pasta in @([Environment]::GetFolderPath('Desktop'), [Environment]::GetFolderPath('Programs'))) {{ \
           $a = Join-Path $pasta 'Runtime Xbox.lnk'; if (-not (Test-Path $a)) {{ continue }}; \
           $l = $sh.CreateShortcut($a); if ($l.TargetPath -ne '{exe_s}') {{ continue }}; \
           if ({so} -and $l.IconLocation -eq '{alvo}') {{ continue }}; \
           $l.IconLocation = '{alvo}'; $l.Save(); 'icone do atalho: ' + $a }}",
        so = if so_se_diferente { "$true" } else { "$false" }
    );
    let s = util::rodar(util::cmd("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]));
    if !s.texto.trim().is_empty() {
        util::log(s.texto.trim().to_string());
    }
}

/// Atalhos "Runtime Xbox" na area de trabalho e no menu Iniciar, com o icone personalizado ou o do exe.
pub fn criar_atalhos() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_s = exe.to_string_lossy().replace('\'', "''");
    let dir = exe.parent().unwrap().to_string_lossy().replace('\'', "''");
    let icone = local_icone(&exe);
    let script = format!(
        "$sh = New-Object -ComObject WScript.Shell; $feitos = @(); \
         foreach ($pasta in @([Environment]::GetFolderPath('Desktop'), (Join-Path ([Environment]::GetFolderPath('Programs')) ''))) {{ \
           $l = $sh.CreateShortcut((Join-Path $pasta 'Runtime Xbox.lnk')); $l.TargetPath = '{exe_s}'; $l.WorkingDirectory = '{dir}'; \
           $l.IconLocation = '{icone}'; $l.Description = 'Runtime Xbox - ports de GTA VI'; $l.Save(); $feitos += $l.FullName }}; \
         'atalhos: ' + ($feitos -join ' | ')"
    );
    let s = util::rodar(util::cmd("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]));
    if s.ok { Ok(s.texto.trim().to_string()) } else { Err(s.texto.trim().to_string()) }
}

#[cfg(test)]
mod testes_revisao {
    use super::*;
    use crate::controle::Acao;

    fn app() -> App {
        let cfg = toml::from_str(crate::config::MODELO).unwrap();
        let mut app = construir_app(cfg, Raiz(std::env::temp_dir().join("rxl-ui-sem-dados")), Arc::default());
        app.privacidade.consentimento = crate::privacidade::VERSAO_CONSENTIMENTO;
        app.privacidade_aberta = false;
        app
    }

    #[test]
    fn controle_respeita_modais_e_volta_sem_jogar() {
        let mut app = app();
        let ctx = egui::Context::default();
        app.aba = Aba::Ajustes;
        app.privacidade_aberta = true;
        app.eventos_controle = vec![Acao::Jogar, Acao::Proxima, Acao::Anterior];
        app.acoes_controle(&ctx);
        assert!(app.aba == Aba::Ajustes && app.aviso.is_empty());
        assert!(app.p.lock().unwrap().jogando.is_none());
        app.privacidade_aberta = false;
        app.eventos_controle = vec![Acao::Proxima];
        app.acoes_controle(&ctx);
        assert!(app.aba == Aba::Coop);
        app.eventos_controle = vec![Acao::Voltar];
        app.acoes_controle(&ctx);
        assert!(app.aba == Aba::Jogar);
        app.eventos_controle = vec![Acao::Anterior];
        app.acoes_controle(&ctx);
        assert!(app.aba == Aba::Ajuda);
    }

    #[test]
    fn grade_de_ajustes_nao_excede_a_largura() {
        for largura in [640.0, 1024.0, 1536.0] {
            let ctx = egui::Context::default();
            estilo(&ctx);
            fontes(&ctx);
            let mut app = app();
            for _ in 0..3 {
                let entrada = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(largura, 864.0))), ..Default::default() };
                let mut medido = 0.0;
                let mut saida = ctx.run_ui(entrada, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        app.aba_ajustes(ui, None);
                        medido = ui.min_rect().width();
                    });
                });
                saida.textures_delta.clear();
                assert!(medido <= largura + 1.0, "grade excedeu {largura}: {medido}");
            }
        }
    }
}

// Runtime Xbox: launcher pessoal dos ports de GTA VI.
#![windows_subsystem = "windows"]

mod autoatualiza;
mod catalogo;
mod mods;
mod cena;
mod cofre;
mod config;
mod coop;
mod deps;
mod fps;
mod jogar;
mod ldr;
mod ports;
mod privacidade;
mod validacao;
mod diagnostico;
mod controle;
mod personalizar;
mod save_avancado;
mod sistema;
mod remoto;
mod runtime;
mod ui;
mod util;

use config::{Config, Raiz};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use util::log;

/// Estado compartilhado entre a tela e o trabalho em segundo plano.
#[derive(Default)]
pub struct Painel {
    pub status: BTreeMap<String, String>,
    pub ocupado: Option<String>,
    pub ferramentas: Option<deps::Ferramentas>,
    pub launcher_novo: Option<String>,
    pub jogando: Option<String>,
    pub erro: Option<String>,
    /// Ultima conferencia do botao Verificar atualizacoes (launcher + ports).
    pub checagem: Vec<ports::Checagem>,
    /// Abrir a janela de escolha das atualizacoes.
    pub janela: bool,
    /// Itens esperando o jogo fechar para atualizar.
    pub agendado: Vec<String>,
}

pub type Compartilhado = Arc<Mutex<Painel>>;

fn ferramentas(cfg: &Config, raiz: &Raiz, p: &Compartilhado, simular: bool) -> Option<deps::Ferramentas> {
    p.lock().unwrap().ocupado = Some("conferindo dependencias".into());
    match deps::garantir(raiz, cfg.medir_fps, simular) {
        Ok(f) => {
            p.lock().unwrap().ferramentas = Some(f.clone());
            Some(f)
        }
        Err(e) => {
            log(format!("dependencias: {e}"));
            let mut g = p.lock().unwrap();
            g.erro = Some(format!("Dependencias: {e}"));
            g.ocupado = None;
            None
        }
    }
}

/// Algum jogo de algum port aberto?
pub fn jogo_aberto_algum(cfg: &Config) -> bool {
    let processos = util::rodar(util::cmd("tasklist.exe").args(["/fo", "csv", "/nh"]));
    // Falha de consulta bloqueia alteraÃƒÂ§ÃƒÂµes. Inclui ports desativados e os executÃƒÂ¡veis conhecidos.
    if !processos.ok { return true; }
    let texto = processos.texto.to_ascii_lowercase();
    ["vodka.exe", "larp.exe", "game_scarlett_master.exe"].into_iter()
        .chain(cfg.ports.iter().flat_map(|p| p.processos.iter().map(String::as_str)))
        .any(|nome| texto.contains(&format!("\"{}\"", nome.to_ascii_lowercase())))
}

pub fn texto_checagem(c: &ports::Checagem) -> String {
    if let Some(e) = &c.erro {
        format!("nao conferido: {e}")
    } else if c.novidade {
        let n = c.commits.map(|n| format!(", {n} commit(s)")).unwrap_or_default();
        format!("NOVA VERSAO {} (instalado {}{n})", c.novo, c.instalado)
    } else {
        format!("em dia: {}", c.novo)
    }
}

/// Confere o launcher e todos os ports sem compilar nada.
pub fn checar_tudo(cfg: &Config, raiz: &Raiz, p: &Compartilhado) -> Vec<ports::Checagem> {
    let Some(f) = ferramentas(cfg, raiz, p, false) else { return vec![] };
    let marcar = |m: &str| p.lock().unwrap().ocupado = Some(m.to_string());
    marcar("conferindo o launcher");
    let mut v = vec![autoatualiza::checar(cfg, raiz, &f)];
    for port in cfg.ativos() {
        marcar(&format!("conferindo {}", port.nome));
        let c = ports::checar(port, raiz, &f);
        p.lock().unwrap().status.insert(port.id.clone(), texto_checagem(&c));
        v.push(c);
    }
    for c in &v {
        log(format!("{}: {}", c.id, texto_checagem(c)));
    }
    let mut g = p.lock().unwrap();
    g.checagem = v.clone();
    g.ocupado = None;
    v
}

/// Atualiza os itens escolhidos ("launcher" e ids de ports) pelo fluxo normal (fonte, compilacao,
/// backup, volta se falhar). Com o jogo aberto, agenda e espera ele fechar; nunca fecha o jogo.
pub fn atualizar_itens(cfg: &Config, raiz: &Raiz, p: &Compartilhado, ids: &[String], forcar: bool) {
    if ids.is_empty() {
        return;
    }
    if jogo_aberto_algum(cfg) || p.lock().unwrap().jogando.is_some() {
        log(format!("jogo aberto: atualizacao de {} agendada para quando ele fechar", ids.join(", ")));
        p.lock().unwrap().agendado = ids.to_vec();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(20));
            if p.lock().unwrap().agendado.is_empty() {
                return; // cancelado na tela
            }
            if !jogo_aberto_algum(cfg) && p.lock().unwrap().jogando.is_none() {
                break;
            }
        }
        p.lock().unwrap().agendado.clear();
        log("jogo fechou: comecando as atualizacoes agendadas");
    }
    let Some(f) = ferramentas(cfg, raiz, p, false) else { return };
    if ids.iter().any(|i| i == "launcher") {
        p.lock().unwrap().ocupado = Some("atualizando o launcher (compilando)".into());
        match autoatualiza::verificar(cfg, raiz, &f, false) {
            autoatualiza::Auto::Atualizado(c) => p.lock().unwrap().launcher_novo = Some(c),
            autoatualiza::Auto::Falhou(e) => {
                log(format!("launcher: {e}"));
                p.lock().unwrap().erro = Some(format!("Launcher: {e}"));
            }
            _ => {}
        }
    }
    for port in cfg.ativos().filter(|x| ids.iter().any(|i| i.eq_ignore_ascii_case(&x.id))) {
        atualizar_port(cfg, port, raiz, &f, p, forcar, false);
    }
    let mut g = p.lock().unwrap();
    g.ocupado = None;
    g.checagem.retain(|c| !ids.contains(&c.id));
}

fn atualizar_port(cfg: &Config, port: &config::Port, raiz: &Raiz, f: &deps::Ferramentas, p: &Compartilhado, forcar: bool, simular: bool) {
    p.lock().unwrap().ocupado = Some(format!("atualizando {}", port.nome));
    p.lock().unwrap().status.insert(port.id.clone(), "verificando...".into());
    let r = ports::atualizar(cfg, port, raiz, f, forcar, simular);
    let avisos = if matches!(r, ports::Resultado::Falhou(_)) && !port.exe_instalado(raiz).is_file() {
        vec![]
    } else {
        runtime::garantir(cfg, port, raiz, simular)
    };
    let mut txt = match &r {
        ports::Resultado::EmDia(s) => format!("em dia: {s}"),
        ports::Resultado::Atualizado(s) => format!("ATUALIZADO: {s}"),
        ports::Resultado::Falhou(s) => format!("falhou: {s}"),
        ports::Resultado::Adiado(s) => s.clone(),
    };
    if !avisos.is_empty() {
        txt.push_str(&format!(" (runtime: {})", avisos.join("; ")));
    }
    log(format!("{}: {txt}", port.id));
    p.lock().unwrap().status.insert(port.id.clone(), txt);
}

/// Ao abrir a janela: confere tudo e, conforme `ao_abrir`, atualiza sozinho no maximo o launcher
/// e o port principal ("principal") ou so abre a janela de escolha ("avisar").
pub fn ao_abrir(cfg: &Config, raiz: &Raiz, p: &Compartilhado) {
    let v = checar_tudo(cfg, raiz, p);
    if v.is_empty() {
        return;
    }
    if cfg.so_avisar() {
        if v.iter().any(|c| c.novidade) {
            p.lock().unwrap().janela = true;
        }
        return;
    }
    let principal = cfg.principal().map(|x| x.id.clone()).unwrap_or_default();
    let auto: Vec<String> = v.iter().filter(|c| c.novidade && (c.id == "launcher" || c.id == principal)).map(|c| c.id.clone()).collect();
    atualizar_itens(cfg, raiz, p, &auto, false);
}

/// Linha de comando (--verificar, --simular) e Recompilar: dependencias, o proprio launcher e cada port.
/// `so` limita a um port; `forcar` recompila mesmo em dia.
pub fn verificar_tudo(cfg: &Config, raiz: &Raiz, p: &Compartilhado, so: Option<&str>, forcar: bool, simular: bool) {
    let Some(f) = ferramentas(cfg, raiz, p, simular) else { return };
    if so.is_none() {
        p.lock().unwrap().ocupado = Some("verificando o launcher".into());
        match autoatualiza::verificar(cfg, raiz, &f, simular) {
            autoatualiza::Auto::Atualizado(c) => p.lock().unwrap().launcher_novo = Some(c),
            autoatualiza::Auto::Falhou(e) => log(format!("launcher: {e}")),
            _ => {}
        }
    }
    for port in cfg.ativos().filter(|x| so.is_none_or(|s| s == x.id)) {
        atualizar_port(cfg, port, raiz, &f, p, forcar, simular);
    }
    p.lock().unwrap().ocupado = None;
}

fn console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

const AJUDA: &str = "RuntimeXbox.exe                 abre o launcher
RuntimeXbox.exe --checar        so confere o launcher e os ports, sem atualizar nada (sem tela)
RuntimeXbox.exe --verificar     confere dependencias e atualiza launcher e todos os ports (sem tela)
RuntimeXbox.exe --simular       mostra o que faria num Windows novo, sem instalar nem compilar
                                (RXL_FINGIR_AUSENTE=git,rustup,vs,sdk,dxc,presentmon,winget,toolchain finge que falta)
RuntimeXbox.exe --recompilar ID compila e instala o port mesmo em dia
RuntimeXbox.exe --jogar [ID]    abre o jogo direto (sem ID: o port principal)
RuntimeXbox.exe --atalhos       cria os atalhos na area de trabalho e no menu Iniciar
RuntimeXbox.exe --token         le o token do GitHub da entrada padrao e guarda no Cofre do Windows";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let raiz = Raiz::descobrir();
    util::iniciar_log(raiz.dados().join("launcher.log"));
    jogar::cursor::mostrar(); // se uma sessao anterior caiu com o cursor escondido
    let modo = args.first().map(String::as_str).unwrap_or("");
    if !modo.is_empty() {
        console();
    }
    if matches!(modo, "--ajuda" | "-h" | "--help") {
        println!("{AJUDA}");
        return;
    }
    if modo == "--token" {
        let mut t = String::new();
        let _ = std::io::stdin().read_line(&mut t);
        match cofre::gravar(&t) {
            Ok(()) => println!("token guardado no Gerenciador de Credenciais ({})", cofre::ALVO),
            Err(e) => println!("erro: {e}"),
        }
        return;
    }
    log(format!("Runtime Xbox {} ({}) raiz {}", env!("CARGO_PKG_VERSION"), autoatualiza::COMMIT, raiz.0.display()));
    let mut cfg = match config::carregar(&raiz) {
        Ok(c) => c,
        Err(e) => {
            log(format!("config invalida: {e}"));
            if modo.is_empty() {
                ui::erro_fatal(&e);
            }
            std::process::exit(2);
        }
    };
    if modo.is_empty() || modo == "--jogar" {
        if let Err(e) = config::inicializar_perfis(&raiz, &mut cfg) {
            log(format!("Nao consegui salvar o perfil inicial de hardware: {e}"));
        }
    }
    let p: Compartilhado = Arc::default();
    match modo {
        "" => ui::abrir(cfg, raiz, p),
        "--verificar" => verificar_tudo(&cfg, &raiz, &p, None, false, false),
        "--simular" => verificar_tudo(&cfg, &raiz, &p, None, false, true),
        "--recompilar" => {
            let id = args.get(1).cloned().unwrap_or(cfg.port_padrao.clone());
            verificar_tudo(&cfg, &raiz, &p, Some(&id), true, false)
        }
        "--atalhos" => match ui::criar_atalhos() {
            Ok(s) => log(s),
            Err(e) => log(format!("atalhos: {e}")),
        },
        "--jogar" => {
            if !privacidade::Preferencias::carregar(&raiz).aceita() {
                ui::abrir(cfg, raiz, p);
                return;
            }
            // sem ID: o port principal (e o que o Sunshine abre no Jogar remoto)
            let id = args.get(1).cloned().unwrap_or_else(|| cfg.principal().map(|p| p.id.clone()).unwrap_or(cfg.port_padrao.clone()));
            let Some(port) = cfg.port(&id) else {
                log(format!("port {id} nao esta na lista"));
                std::process::exit(2);
            };
            let pm = deps::garantir(&raiz, cfg.medir_fps, true).ok().and_then(|f| f.presentmon);
            if let Err(e) = jogar::jogar(&cfg, port, &raiz, pm.as_deref()) {
                log(format!("jogar: {e}"));
                std::process::exit(1);
            }
        }
        "--checar" => {
            for c in checar_tudo(&cfg, &raiz, &p) {
                for l in &c.resumo {
                    log(format!("{}:   - {l}", c.id));
                }
            }
        }
        outro => {
            println!("opcao desconhecida: {outro}\n{AJUDA}");
            std::process::exit(2);
        }
    }
}

// Runtime Xbox: launcher pessoal dos ports de GTA VI.
#![windows_subsystem = "windows"]

mod autoatualiza;
mod cena;
mod cofre;
mod compartilhar;
mod config;
mod deps;
mod fps;
mod jogar;
mod ports;
mod runtime;
mod syncthing;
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
}

pub type Compartilhado = Arc<Mutex<Painel>>;

/// Rotina de abertura (e do botao Verificar): dependencias, o proprio launcher e cada port.
/// `so` limita a um port; `forcar` recompila mesmo em dia.
pub fn verificar_tudo(cfg: &Config, raiz: &Raiz, p: &Compartilhado, so: Option<&str>, forcar: bool, simular: bool) {
    let marcar = |m: &str| p.lock().unwrap().ocupado = Some(m.to_string());
    marcar("conferindo dependencias");
    let f = match deps::garantir(raiz, cfg.medir_fps, simular) {
        Ok(f) => f,
        Err(e) => {
            log(format!("dependencias: {e}"));
            let mut g = p.lock().unwrap();
            g.erro = Some(format!("Dependencias: {e}"));
            g.ocupado = None;
            return;
        }
    };
    p.lock().unwrap().ferramentas = Some(f.clone());
    if so.is_none() {
        marcar("verificando o launcher");
        match autoatualiza::verificar(cfg, raiz, &f, simular) {
            autoatualiza::Auto::Atualizado(c) => p.lock().unwrap().launcher_novo = Some(c),
            autoatualiza::Auto::Falhou(e) => log(format!("launcher: {e}")),
            _ => {}
        }
    }
    for port in cfg.ativos().filter(|x| so.is_none_or(|s| s == x.id)) {
        marcar(&format!("atualizando {}", port.nome));
        p.lock().unwrap().status.insert(port.id.clone(), "verificando...".into());
        let r = ports::atualizar(cfg, port, raiz, &f, forcar, simular);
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
    p.lock().unwrap().ocupado = None;
}

fn console() {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

const AJUDA: &str = "RuntimeXbox.exe                 abre o launcher
RuntimeXbox.exe --verificar     confere dependencias, launcher e ports (sem tela)
RuntimeXbox.exe --simular       mostra o que faria num Windows novo, sem instalar nem compilar
                                (RXL_FINGIR_AUSENTE=git,rustup,vs,sdk,dxc,presentmon,winget,toolchain finge que falta)
RuntimeXbox.exe --recompilar ID compila e instala o port mesmo em dia
RuntimeXbox.exe --jogar [ID]    abre o jogo direto
RuntimeXbox.exe --atalhos       cria os atalhos na area de trabalho e no menu Iniciar
RuntimeXbox.exe --token         le o token do GitHub da entrada padrao e guarda no Cofre do Windows
RuntimeXbox.exe --syncthing-status  mostra o estado da copia do jogo entre PCs (sem a chave da API)
RuntimeXbox.exe --baixar-syncthing  baixa o Syncthing oficial fixado e confere o sha256";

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
    let cfg = match config::carregar(&raiz) {
        Ok(c) => c,
        Err(e) => {
            log(format!("config invalida: {e}"));
            if modo.is_empty() {
                ui::erro_fatal(&e);
            }
            std::process::exit(2);
        }
    };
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
            let id = args.get(1).cloned().unwrap_or(cfg.port_padrao.clone());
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
        "--syncthing-status" => {
            let i = syncthing::ler(&raiz, &mut None);
            log(format!("syncthing: instalado {:?} rodando {} id {} pasta {} ({}){}", i.instalado, i.rodando, i.meu_id, i.caminho, i.tipo, if i.pausada { " PAUSADA" } else { "" }));
            for p in i.progresso {
                log(format!("syncthing: {} conectado {} {:.1}% {} de {}", p.nome, p.conectado, p.pct, syncthing::gb(p.feito), syncthing::gb(p.total)));
            }
        }
        "--baixar-syncthing" => match syncthing::baixar_oficial(&raiz) {
            Ok((e, m)) => log(format!("{m}: {}", e.display())),
            Err(e) => log(format!("syncthing: {e}")),
        },
        outro => {
            println!("opcao desconhecida: {outro}\n{AJUDA}");
            std::process::exit(2);
        }
    }
}

//! Autoatualizacao do launcher pelo repositorio publico (codigo-fonte, compilado aqui), sem token.
//! Se houver um token opcional no Gerenciador de Credenciais, ele vai ao git por variavel de ambiente
//! (so como cabecalho Authorization para github.com), nunca em arquivo nem em log.
use crate::config::{Config, Raiz};
use crate::deps::{self, Ferramentas};
use crate::util::{self, cmd, log, rodar};
use std::fs;
use std::path::{Path, PathBuf};

pub const COMMIT: &str = env!("RXL_COMMIT");

pub enum Auto {
    EmDia,
    /// novo exe instalado; reiniciar para usar
    Atualizado(String),
    Falhou(String),
}

pub fn fonte(raiz: &Raiz) -> PathBuf {
    raiz.0.join(r"fontes\runtimexbox-launcher")
}

fn git(f: &Ferramentas, token: Option<&str>) -> std::process::Command {
    let mut c = cmd(&f.git);
    // repositorio publico: nunca pedir usuario/senha
    c.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never");
    if let Some(t) = token {
        for (k, v) in crate::cofre::env_git(t) {
            c.env(k, v);
        }
    }
    c
}

/// Ultimo release publico (tag), pela API do GitHub. Token so se houver (mais limite de consultas).
pub fn ultimo_release(cfg: &Config) -> Option<String> {
    let repo = crate::cofre::dono_repo(&cfg.launcher.repo)?;
    let agente = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(15))).build().new_agent();
    let mut r = agente
        .get(&format!("https://api.github.com/repos/{repo}/releases/latest"))
        .header("User-Agent", "RuntimeXbox-Launcher")
        .header("Accept", "application/vnd.github+json");
    if let Some(t) = crate::cofre::ler() {
        r = r.header("Authorization", &format!("Bearer {t}"));
    }
    let txt = r.call().ok()?.body_mut().read_to_string().ok()?;
    let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
    v.get("tag_name")?.as_str().map(str::to_string)
}

/// Clona/busca o codigo do launcher e devolve (pasta, sha alvo, nome do alvo).
/// Alvo: o ultimo release publico; sem release (ou sem rede para a API), a ponta do ramo.
fn preparar(cfg: &Config, raiz: &Raiz, f: &Ferramentas) -> Result<(PathBuf, String, String), String> {
    let token = crate::cofre::ler();
    let token = token.as_deref();
    let dir = fonte(raiz);
    if !dir.join(".git").is_dir() {
        log(format!("launcher: clonando o codigo-fonte do launcher em {}", dir.display()));
        let _ = fs::create_dir_all(dir.parent().unwrap());
        let s = rodar(git(f, token).args(["clone", "--quiet", "--branch", &cfg.launcher.ramo, &cfg.launcher.repo]).arg(&dir));
        if !s.ok {
            return Err(format!("clone falhou: {}", limpar(&s.texto)));
        }
    }
    let s = rodar(git(f, token).arg("-C").arg(&dir).args(["fetch", "--quiet", "--tags", "--force", "origin", &cfg.launcher.ramo]));
    if !s.ok {
        return Err(format!("fetch falhou: {}", limpar(&s.texto)));
    }
    let (rf, nome) = match ultimo_release(cfg) {
        Some(tag) => (format!("refs/tags/{tag}^{{commit}}"), tag),
        None => (format!("origin/{}", cfg.launcher.ramo), cfg.launcher.ramo.clone()),
    };
    let sha = rodar(cmd(&f.git).arg("-C").arg(&dir).args(["rev-parse", &rf])).texto.trim().to_string();
    if sha.len() < 9 {
        return Err(format!("nao achei {nome} no repositorio"));
    }
    Ok((dir, sha, nome))
}

/// O exe atual ja contem o alvo? (o alvo e ancestral do commit em que este exe foi compilado)
fn em_dia(f: &Ferramentas, dir: &Path, alvo: &str) -> bool {
    COMMIT != "local" && rodar(cmd(&f.git).arg("-C").arg(dir).args(["merge-base", "--is-ancestor", alvo, COMMIT])).ok
}

/// Confere o launcher sem compilar.
pub fn checar(cfg: &Config, raiz: &Raiz, f: &Ferramentas) -> crate::ports::Checagem {
    let mut c = crate::ports::Checagem {
        id: "launcher".into(),
        nome: "Launcher (este programa)".into(),
        instalado: format!("v{} ({COMMIT})", env!("CARGO_PKG_VERSION")),
        ..Default::default()
    };
    match preparar(cfg, raiz, f) {
        Err(e) => c.erro = Some(e),
        Ok((dir, sha, nome)) => {
            c.novo = format!("{nome} ({})", &sha[..9]);
            c.novidade = !em_dia(f, &dir, &sha);
            if c.novidade {
                let (n, r) = crate::ports::diferenca(f, &dir, if COMMIT == "local" { "" } else { COMMIT }, &sha);
                c.commits = n;
                c.resumo = r;
            }
        }
    }
    c
}

pub fn verificar(cfg: &Config, raiz: &Raiz, f: &Ferramentas, simular: bool) -> Auto {
    let (dir, alvo, nome) = match preparar(cfg, raiz, f) {
        Ok(x) => x,
        Err(e) => return Auto::Falhou(e),
    };
    let novo = alvo[..9].to_string();
    if em_dia(f, &dir, &alvo) {
        log(format!("launcher em dia ({COMMIT}; ultimo release {nome})"));
        return Auto::EmDia;
    }
    log(format!("launcher: versao nova {nome} {novo} (esta e {COMMIT})"));
    if simular {
        return Auto::EmDia;
    }
    if crate::jogo_aberto_algum(cfg) {
        log("launcher: jogo aberto; compila quando ele fechar");
        return Auto::Falhou("jogo aberto; fica para quando ele fechar".into());
    }
    rodar(cmd(&f.git).arg("-C").arg(&dir).args(["checkout", "-q", "--force", "--detach", &alvo]));
    let canal = deps::canal_do_port(&dir).unwrap_or_else(|| "stable".into());
    let tc = match deps::garantir_toolchain(f, &canal, false) {
        Ok(t) => t,
        Err(e) => return Auto::Falhou(e),
    };
    let mut c = cmd(&f.cargo);
    c.current_dir(&dir).args(["build", "--release", "--locked"]).env("RUSTUP_TOOLCHAIN", &tc).env_remove("RUSTFLAGS");
    // Icone do exe: o de personalizar\icone (convertido para .ico), senao launcher\icone.ico.
    let icone = crate::personalizar::gerar_ico(raiz).unwrap_or_else(|| raiz.0.join(r"launcher\icone.ico"));
    if icone.is_file() {
        c.env("RXL_ICONE", &icone);
    }
    let log_build = raiz.dados().join("build-launcher.log");
    let (ok, _) = util::rodar_longo(&mut c, &log_build, "launcher");
    if !ok {
        let d = util::diagnosticar_build(&std::fs::read_to_string(&log_build).unwrap_or_default());
        return Auto::Falhou(format!("compilacao falhou, segue a versao atual: {}", d.resumo(&log_build)));
    }
    match trocar_exe(&dir.join(r"target\release\RuntimeXbox.exe"), raiz) {
        Ok(()) => Auto::Atualizado(novo),
        Err(e) => Auto::Falhou(e),
    }
}

/// Backup do exe atual em dados\backup-launcher-<commit>, renomeia o que esta rodando e poe o novo no lugar.
fn trocar_exe(novo: &Path, raiz: &Raiz) -> Result<(), String> {
    let atual = std::env::current_exe().map_err(|e| e.to_string())?;
    let bk = raiz.dados().join(format!("backup-launcher-{COMMIT}"));
    fs::create_dir_all(&bk).map_err(|e| e.to_string())?;
    fs::copy(&atual, bk.join("RuntimeXbox.exe")).map_err(|e| format!("backup: {e}"))?;
    let velho = atual.with_extension("old.exe");
    let _ = fs::remove_file(&velho); // copia ja esta no backup acima
    fs::rename(&atual, &velho).map_err(|e| format!("renomear: {e}"))?;
    if let Err(e) = fs::copy(novo, &atual) {
        let _ = fs::rename(&velho, &atual);
        return Err(format!("copiar o novo: {e}"));
    }
    log(format!("launcher atualizado; backup em {}", bk.display()));
    Ok(())
}

/// Nunca deixa token aparecer em mensagem.
fn limpar(t: &str) -> String {
    t.lines()
        .filter(|l| !l.to_ascii_lowercase().contains("authorization"))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ")
}

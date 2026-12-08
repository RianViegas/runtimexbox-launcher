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

pub fn verificar(cfg: &Config, raiz: &Raiz, f: &Ferramentas, simular: bool) -> Auto {
    let token = crate::cofre::ler();
    let token = token.as_deref();
    let dir = fonte(raiz);
    if !dir.join(".git").is_dir() {
        log(format!("launcher: clonando o codigo-fonte do launcher em {}", dir.display()));
        let _ = fs::create_dir_all(dir.parent().unwrap());
        let s = rodar(git(f, token).args(["clone", "--quiet", "--branch", &cfg.launcher.ramo, &cfg.launcher.repo]).arg(&dir));
        if !s.ok {
            return Auto::Falhou(format!("clone falhou: {}", limpar(&s.texto)));
        }
    } else {
        let s = rodar(git(f, token).arg("-C").arg(&dir).args(["fetch", "--quiet", "origin", &cfg.launcher.ramo]));
        if !s.ok {
            return Auto::Falhou(format!("fetch falhou: {}", limpar(&s.texto)));
        }
    }
    let novo = rodar(cmd(&f.git).arg("-C").arg(&dir).args(["rev-parse", "--short=9", &format!("origin/{}", cfg.launcher.ramo)]))
        .texto
        .trim()
        .to_string();
    if novo.is_empty() || novo == COMMIT {
        log(format!("launcher em dia ({COMMIT})"));
        return Auto::EmDia;
    }
    log(format!("launcher: versao nova {novo} (esta e {COMMIT})"));
    if simular {
        return Auto::EmDia;
    }
    rodar(cmd(&f.git).arg("-C").arg(&dir).args(["checkout", "-q", "--detach", &format!("origin/{}", cfg.launcher.ramo)]));
    let canal = deps::canal_do_port(&dir).unwrap_or_else(|| "stable".into());
    let tc = match deps::garantir_toolchain(f, &canal, false) {
        Ok(t) => t,
        Err(e) => return Auto::Falhou(e),
    };
    let mut c = cmd(&f.cargo);
    c.current_dir(&dir).args(["build", "--release", "--locked"]).env("RUSTUP_TOOLCHAIN", &tc).env_remove("RUSTFLAGS");
    let icone = raiz.0.join(r"launcher\icone.ico");
    if icone.is_file() {
        c.env("RXL_ICONE", &icone);
    }
    let (ok, ult) = util::rodar_longo(&mut c, &raiz.dados().join("build-launcher.log"), "launcher");
    if !ok {
        return Auto::Falhou(format!("compilacao falhou, segue a versao atual: {}", ult.last().cloned().unwrap_or_default()));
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

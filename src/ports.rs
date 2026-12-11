//! Atualizacao de um port: codigo-fonte do repositorio listado -> patches locais -> cargo build -> instala.
//! Backup da versao anterior antes de instalar; se a compilacao falhar, a versao instalada fica e a fonte volta.
use crate::config::{self, Config, EstadoPort, Port, Raiz};
use crate::deps::{self, Ferramentas};
use crate::util::{self, cmd, log, rodar};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Debug, PartialEq)]
pub enum Resultado {
    EmDia(String),
    Atualizado(String),
    Falhou(String),
    Adiado(String),
}

fn git(f: &Ferramentas, dir: &Path) -> std::process::Command {
    let mut c = cmd(&f.git);
    c.arg("-C").arg(dir);
    c
}

fn git_txt(f: &Ferramentas, dir: &Path, args: &[&str]) -> Option<String> {
    let s = rodar(git(f, dir).args(args));
    s.ok.then(|| s.texto.trim().to_string())
}

pub fn curto(c: &str) -> &str {
    &c[..c.len().min(9)]
}

/// Algum processo do port aberto? (o jogo)
pub fn jogo_aberto(port: &Port) -> bool {
    let s = rodar(cmd("tasklist.exe").args(["/fo", "csv", "/nh"]));
    let t = s.texto.to_ascii_lowercase();
    port.processos.iter().any(|p| t.contains(&format!("\"{}\"", p.to_ascii_lowercase())))
}

/// Verifica e, se houver commit novo (ou nada instalado), compila e instala.
pub fn atualizar(cfg: &Config, port: &Port, raiz: &Raiz, f: &Ferramentas, forcar: bool, simular: bool) -> Resultado {
    let id = &port.id;
    let fonte = port.fonte(raiz);
    let mut estado = config::ler_estado(raiz);
    let mut ep = estado.ports.get(id).cloned().unwrap_or_default();

    // 1) codigo-fonte
    if !fonte.join(".git").is_dir() {
        log(format!("{id}: clonando {} em {}", port.repo, fonte.display()));
        if simular {
            return Resultado::EmDia("simulacao: clonaria e compilaria".into());
        }
        let _ = fs::create_dir_all(fonte.parent().unwrap());
        let s = rodar(cmd(&f.git).args(["clone", "--branch", &port.ramo, &port.repo]).arg(&fonte));
        if !s.ok {
            return Resultado::Falhou(format!("git clone falhou: {}", s.texto.trim()));
        }
    }
    let origem = git_txt(f, &fonte, &["remote", "get-url", "origin"]).unwrap_or_default();
    if !mesmo_repo(&origem, &port.repo) {
        if port.repos_antigos.iter().any(|a| mesmo_repo(a, &origem)) || origem.is_empty() {
            log(format!("{id}: origin {origem} -> {}", port.repo));
            if !simular {
                rodar(git(f, &fonte).args(["remote", "set-url", "origin", &port.repo]));
            }
        } else {
            return Resultado::Falhou(format!(
                "a pasta {} aponta para {origem}, que nao esta na lista; nada feito",
                fonte.display()
            ));
        }
    }
    let s = rodar(git(f, &fonte).args(["fetch", "--quiet", "--prune", "origin", &port.ramo]));
    if !s.ok {
        log(format!("{id}: sem conexao com {} ({})", port.repo, s.texto.trim()));
    }
    let Some(novo) = git_txt(f, &fonte, &["rev-parse", &format!("origin/{}", port.ramo)]) else {
        return Resultado::Falhou("ramo remoto nao encontrado".into());
    };
    let head = git_txt(f, &fonte, &["rev-parse", "HEAD"]).unwrap_or_default();
    let exe_inst = port.exe_instalado(raiz);
    // Primeira vez: adota o que ja esta instalado (ex.: larp 447b9cb do Painel antigo).
    if ep.commit.is_empty() && exe_inst.is_file() {
        ep.commit = head.clone();
        ep.instalado_em = "(adotado)".into();
        ep.patches = port.patches.clone();
        estado.ports.insert(id.clone(), ep.clone());
        if !simular {
            config::salvar_estado(raiz, &estado);
        }
    }
    let assunto = git_txt(f, &fonte, &["log", "-1", "--format=%cs %s", &novo]).unwrap_or_default();
    if !forcar && exe_inst.is_file() && ep.commit == novo {
        return Resultado::EmDia(format!("{} {assunto}", curto(&novo)));
    }
    if !forcar && ep.falhou == novo {
        return Resultado::Falhou(format!("{} ja falhou antes; use Recompilar", curto(&novo)));
    }
    let n_novos = git_txt(f, &fonte, &["rev-list", "--count", &format!("{}..{novo}", if ep.commit.is_empty() { &novo } else { &ep.commit })])
        .unwrap_or_default();
    log(format!(
        "{id}: {} -> {} ({} commits) {assunto}",
        if ep.commit.is_empty() { "nada" } else { curto(&ep.commit) },
        curto(&novo),
        n_novos
    ));
    if simular {
        return Resultado::Adiado(format!("simulacao: compilaria {}", curto(&novo)));
    }
    // Compilar disputa a CPU com o jogo: com ele aberto, fica para depois.
    if jogo_aberto(port) {
        return Resultado::Adiado(format!("{} disponivel; compila quando o jogo fechar", curto(&novo)));
    }

    // 2) prepara a fonte no commit novo com os patches
    let anterior = head;
    let avisos_patch = preparar_fonte(f, port, raiz, &fonte, &novo);

    // 3) toolchain fixo do port e compilacao
    let t0 = SystemTime::now();
    let log_build = raiz.dados().join(format!("build-{id}.log"));
    let compilado = (|| -> Result<Option<String>, String> {
        let canal = deps::canal_do_port(&fonte).unwrap_or_else(|| "stable".into());
        let tc = deps::garantir_toolchain(f, &canal, false)?;
        log(format!("{id}: compilando com {tc} (log em {})", log_build.display()));
        let mut c = cmd(&f.cargo);
        c.current_dir(&fonte).args(&port.build).env("RUSTUP_TOOLCHAIN", &tc).env_remove("RUSTFLAGS");
        if let Some(d) = &f.dxc {
            c.env("DXC", d);
        }
        let (ok, _) = util::rodar_longo(&mut c, &log_build, id);
        if !ok {
            let d = util::diagnosticar_build(&fs::read_to_string(&log_build).unwrap_or_default());
            return Err(d.resumo(&log_build));
        }
        let exe = fonte.join(&port.exe);
        if !exe.is_file() {
            // O port pode gerar o exe com outro nome (vodka.exe em vez de larp.exe).
            let pasta = exe.parent().unwrap_or(&fonte);
            return match crate::catalogo::descobrir_exe(pasta, t0) {
                Some(nome) => {
                    let rel = Path::new(&port.exe).with_file_name(&nome).to_string_lossy().to_string();
                    log(format!("{id}: {} nao existe; o build gerou {rel}, que passa a ser o exe do port", port.exe));
                    Ok(Some(rel))
                }
                None => Err(format!("{} nao foi gerado", port.exe)),
            };
        }
        let novo_exe = fs::metadata(&exe).and_then(|m| m.modified()).map(|m| m >= t0).unwrap_or(false);
        if !novo_exe {
            log(format!("{id}: cargo nao precisou refazer {} (ja estava compilado)", port.exe));
        }
        Ok(None)
    })();
    let port_corrigido;
    let port: &Port = match &compilado {
        Ok(Some(rel)) => {
            let antigo = Path::new(&port.exe).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let novo_nome = Path::new(rel).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let processos = crate::catalogo::trocar_processo(&port.processos, &antigo, &novo_nome);
            if let Err(e) = crate::catalogo::gravar_exe(raiz, id, rel, &processos) {
                log(format!("{id}: nao consegui gravar o exe novo no launcher.toml: {e}"));
            }
            port_corrigido = Port { exe: rel.clone(), processos, ..port.clone() };
            &port_corrigido
        }
        _ => port,
    };
    if let Err(e) = compilado {
        log(format!("{id}: COMPILACAO FALHOU: {e}"));
        log(format!("{id}: voltando a fonte para {} e mantendo a versao instalada", curto(&anterior)));
        rodar(git(f, &fonte).args(["checkout", "-q", "--", "."]));
        if !anterior.is_empty() {
            preparar_fonte(f, port, raiz, &fonte, &anterior);
        }
        ep.falhou = novo.clone();
        ep.aviso = format!("build de {} falhou", curto(&novo));
        estado.ports.insert(id.clone(), ep);
        config::salvar_estado(raiz, &estado);
        return Resultado::Falhou(format!("compilacao de {} falhou; mantida a versao {}", curto(&novo), curto(&anterior)));
    }

    // 4) instala com backup (nao instala com o jogo aberto)
    if jogo_aberto(port) {
        return Resultado::Adiado(format!("{} compilado; instala quando o jogo fechar", curto(&novo)));
    }
    match instalar(port, raiz, &fonte, &ep.commit) {
        Ok(bk) => {
            log(format!("{id}: instalado {} (backup anterior em {})", curto(&novo), bk.display()));
            ep.commit = novo.clone();
            ep.instalado_em = util::agora();
            ep.falhou.clear();
            ep.patches = port.patches.iter().filter(|p| !avisos_patch.contains(p)).cloned().collect();
            ep.aviso = if avisos_patch.is_empty() { String::new() } else { format!("patch nao aplicou: {}", avisos_patch.join(", ")) };
            estado.ports.insert(id.clone(), ep);
            config::salvar_estado(raiz, &estado);
            let _ = cfg;
            Resultado::Atualizado(format!("{} {assunto}", curto(&novo)))
        }
        Err(e) => Resultado::Falhou(format!("instalacao falhou e a anterior foi restaurada: {e}")),
    }
}

/// Fonte limpa no commit pedido + patches locais. Devolve os patches que nao aplicaram.
fn preparar_fonte(f: &Ferramentas, port: &Port, raiz: &Raiz, fonte: &Path, commit: &str) -> Vec<String> {
    rodar(git(f, fonte).args(["checkout", "-q", "--", "."]));
    let s = rodar(git(f, fonte).args(["checkout", "-q", "--detach", commit]));
    if !s.ok {
        log(format!("{}: checkout {commit} falhou: {}", port.id, s.texto.trim()));
    }
    let mut falhos = Vec::new();
    for p in &port.patches {
        let arq = patch_path(raiz, p);
        let s = rodar(git(f, fonte).args(["apply", "--whitespace=nowarn"]).arg(&arq));
        if s.ok {
            log(format!("{}: patch local {p} aplicado", port.id));
        } else {
            log(format!("{}: patch {p} NAO aplicou (segue sem ele): {}", port.id, s.texto.trim()));
            falhos.push(p.clone());
        }
    }
    falhos
}

pub fn patch_path(raiz: &Raiz, p: &str) -> PathBuf {
    let c = raiz.p(p);
    if Path::new(p).is_absolute() || c.is_file() { c } else { raiz.0.join("config").join("patches").join(p) }
}

/// Copia o exe e as pastas para bin, com backup do que existia. Se der erro no meio, restaura.
fn instalar(port: &Port, raiz: &Raiz, fonte: &Path, commit_antigo: &str) -> Result<PathBuf, String> {
    let bin = port.bin(raiz);
    fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    let nome_exe = Path::new(&port.exe).file_name().unwrap();
    let bk = raiz.dados().join(format!(
        "backup-{}-{}-{}",
        port.id,
        if commit_antigo.is_empty() { "inicial" } else { curto(commit_antigo) },
        util::carimbo()
    ));
    fs::create_dir_all(&bk).map_err(|e| e.to_string())?;
    let mut itens: Vec<(PathBuf, PathBuf)> = vec![(fonte.join(&port.exe), bin.join(nome_exe))];
    for [de, para] in &port.copiar {
        itens.push((fonte.join(de), bin.join(para)));
    }
    // backup
    for (_, alvo) in &itens {
        if alvo.is_dir() {
            util::copiar_pasta(alvo, &bk.join(alvo.file_name().unwrap())).map_err(|e| format!("backup: {e}"))?;
        } else if alvo.is_file() {
            fs::copy(alvo, bk.join(alvo.file_name().unwrap())).map_err(|e| format!("backup: {e}"))?;
        }
    }
    let r = (|| -> Result<(), String> {
        for (de, alvo) in &itens {
            if de.is_dir() {
                // pasta inteira trocada: a antiga ja esta no backup
                if alvo.is_dir() {
                    fs::remove_dir_all(alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
                }
                util::copiar_pasta(de, alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
            } else if de.is_file() {
                fs::copy(de, alvo).map_err(|e| format!("{}: {e}", alvo.display()))?;
            } else {
                log(format!("{}: {} nao existe no build (ignorado)", port.id, de.display()));
            }
        }
        Ok(())
    })();
    if let Err(e) = r {
        log(format!("{}: erro instalando ({e}); restaurando o backup", port.id));
        for (_, alvo) in &itens {
            let b = bk.join(alvo.file_name().unwrap());
            if b.is_dir() {
                let _ = fs::remove_dir_all(alvo);
                let _ = util::copiar_pasta(&b, alvo);
            } else if b.is_file() {
                let _ = fs::copy(&b, alvo);
            }
        }
        return Err(e);
    }
    Ok(bk)
}

fn mesmo_repo(a: &str, b: &str) -> bool {
    let n = |s: &str| s.trim().trim_end_matches('/').trim_end_matches(".git").to_ascii_lowercase();
    n(a) == n(b)
}

/// Resultado de uma conferencia sem compilar nada (botao Verificar atualizacoes).
#[derive(Clone, Debug, Default)]
pub struct Checagem {
    /// "launcher" ou o id do port
    pub id: String,
    pub nome: String,
    pub instalado: String,
    pub novo: String,
    /// commits de diferenca (None: nao deu para contar)
    pub commits: Option<usize>,
    /// assuntos dos commits novos (ate 5)
    pub resumo: Vec<String>,
    pub novidade: bool,
    pub erro: Option<String>,
}

/// Contagem e assuntos de `de..ate` num repositorio local.
pub fn diferenca(f: &Ferramentas, dir: &Path, de: &str, ate: &str) -> (Option<usize>, Vec<String>) {
    if de.is_empty() {
        return (None, vec![]);
    }
    let faixa = format!("{de}..{ate}");
    let n = git_txt(f, dir, &["rev-list", "--count", &faixa]).and_then(|t| t.parse().ok());
    let resumo = git_txt(f, dir, &["log", "--no-merges", "-n", "5", "--format=%s", &faixa])
        .map(|t| t.lines().map(|l| l.chars().take(90).collect()).collect())
        .unwrap_or_default();
    (n, resumo)
}

/// Busca o codigo novo do port (git fetch) e compara com o instalado, sem compilar.
pub fn checar(port: &Port, raiz: &Raiz, f: &Ferramentas) -> Checagem {
    let mut c = Checagem { id: port.id.clone(), nome: port.nome.clone(), ..Default::default() };
    let fonte = port.fonte(raiz);
    let exe_inst = port.exe_instalado(raiz).is_file();
    if !fonte.join(".git").is_dir() {
        let s = rodar(cmd(&f.git).args(["ls-remote", &port.repo, &format!("refs/heads/{}", port.ramo)]));
        c.instalado = "não instalado".into();
        match s.texto.split_whitespace().next().filter(|h| s.ok && h.len() >= 9) {
            Some(h) => {
                c.novo = curto(h).into();
                c.novidade = true;
                c.resumo = vec!["primeira vez: baixa o código-fonte e compila".into()];
            }
            None => c.erro = Some(format!("sem resposta de {}", port.repo)),
        }
        return c;
    }
    let origem = git_txt(f, &fonte, &["remote", "get-url", "origin"]).unwrap_or_default();
    let fetch = if mesmo_repo(&origem, &port.repo) {
        rodar(git(f, &fonte).args(["fetch", "--quiet", "--prune", "origin", &port.ramo]))
    } else {
        rodar(git(f, &fonte).args(["fetch", "--quiet", &port.repo, &format!("+refs/heads/{0}:refs/remotes/origin/{0}", port.ramo)]))
    };
    if !fetch.ok {
        c.erro = Some(format!("sem conexão com {}", port.repo));
    }
    let Some(novo) = git_txt(f, &fonte, &["rev-parse", &format!("origin/{}", port.ramo)]) else {
        c.erro = Some("ramo remoto não encontrado".into());
        return c;
    };
    let ep = config::ler_estado(raiz).ports.get(&port.id).cloned().unwrap_or_default();
    let inst = if !ep.commit.is_empty() {
        ep.commit.clone()
    } else if exe_inst {
        git_txt(f, &fonte, &["rev-parse", "HEAD"]).unwrap_or_default()
    } else {
        String::new()
    };
    c.instalado = if !exe_inst { "não instalado".into() } else { curto(&inst).to_string() };
    c.novo = curto(&novo).into();
    c.novidade = !exe_inst || inst != novo;
    if c.novidade {
        let (n, r) = diferenca(f, &fonte, &inst, &novo);
        c.commits = n;
        c.resumo = r;
        if ep.falhou == novo {
            c.resumo.insert(0, "atenção: a compilação desta versão já falhou antes".into());
        }
    }
    c
}

/// Resumo para a tela: commit instalado e data.
pub fn descricao_instalada(raiz: &Raiz, port: &Port) -> String {
    let e = config::ler_estado(raiz);
    match e.ports.get(&port.id) {
        Some(ep) if !ep.commit.is_empty() && port.exe_instalado(raiz).is_file() => {
            let mut s = format!("{} ({})", curto(&ep.commit), ep.instalado_em);
            if !ep.aviso.is_empty() {
                s.push_str(&format!(" - {}", ep.aviso));
            }
            s
        }
        _ if port.exe_instalado(raiz).is_file() => "instalado (versao ainda nao lida)".into(),
        _ => "nao instalado: compila ao verificar".into(),
    }
}

#[allow(dead_code)]
pub fn estado_port(raiz: &Raiz, id: &str) -> EstadoPort {
    config::ler_estado(raiz).ports.get(id).cloned().unwrap_or_default()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn repos() {
        assert!(mesmo_repo("https://github.com/larpcity/larp.git", "https://github.com/LarpCity/larp/"));
        assert!(!mesmo_repo("https://github.com/a/larp", "https://github.com/b/larp"));
    }
}

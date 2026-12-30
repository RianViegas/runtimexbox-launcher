//! Catalogo de ports do PortWatch (portwatch-vi.xyz): os mesmos numeros do site
//! (nota, etapas, fps, fidelidade, memoria, RT e GPU) e "Incluir" um port no launcher.toml.
//! So le dados publicos do site e grava config; nao baixa nem compila nada.

use crate::config::{Config, Raiz};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

pub const URL_DADOS: &str = "https://portwatch-vi.xyz/data/community.json";
pub const URL_SITE: &str = "https://portwatch-vi.xyz/";

/// Etapas do site, na ordem: (chave em gta, nome na tela).
pub const ETAPAS: [(&str, &str); 5] = [
    ("loads", "Exe rodando"),
    ("boots", "Primeiro frame"),
    ("menu", "Menu principal"),
    ("world", "No mundo"),
    ("playable", "Jogável"),
];

#[derive(Clone, Debug, Default)]
pub struct Item {
    /// chave do port no site
    #[allow(dead_code)]
    pub id: String,
    pub nome: String,
    /// dono/repositorio no GitHub
    pub repo: String,
    /// testing | held | retired
    pub status: String,
    pub rt: bool,
    /// nota do site (0 a 100)
    pub nota: Option<f64>,
    /// etapa alcancada (playable, world, menu...)
    pub alcancou: String,
    /// fracao 0..1 de cada etapa, na ordem de ETAPAS
    pub etapas: [f64; 5],
    /// barras do site (0..1): taxa de quadros, fidelidade e memoria (lab.tracks)
    pub barra_fps: f64,
    pub barra_fid: f64,
    pub barra_mem: f64,
    pub fps: Option<f64>,
    pub fps_faixa: Option<(f64, f64)>,
    /// fidelidade grafica 0..1
    pub fidelidade: Option<f64>,
    pub vram: Option<f64>,
    pub ram: Option<f64>,
    pub quedas_h: Option<f64>,
    pub testadores: u64,
    pub relatos: u64,
    /// (fabricante, relatos, fps medio)
    pub por_gpu: Vec<(String, u64, Option<f64>)>,
    pub por_so: Vec<(String, u64, Option<f64>)>,
    /// o site marcou rajada de relatos suspeita (muitos relatos em pouco tempo, poucos testadores)
    pub suspeito: bool,
}

impl Item {
    pub fn url(&self) -> String {
        let primeiro = self.repo.split('/').next().unwrap_or("");
        if self.repo.starts_with("https://") {
            self.repo.clone()
        } else if primeiro.contains('.') {
            format!("https://{}", self.repo)
        } else {
            format!("https://github.com/{}", self.repo)
        }
    }
    /// Testado nessa GPU (com relatos)?
    pub fn tem_gpu(&self, gpu: &str) -> bool {
        self.por_gpu.iter().any(|(g, n, _)| g.eq_ignore_ascii_case(gpu) && *n > 0)
    }
    pub fn fps_gpu(&self, gpu: &str) -> Option<f64> {
        self.por_gpu.iter().find(|(g, _, _)| g.eq_ignore_ascii_case(gpu)).and_then(|x| x.2)
    }
    /// GPU com mais relatos (a que o site mostra no cartao).
    pub fn gpu_principal(&self) -> Option<&str> {
        self.por_gpu.iter().max_by_key(|x| x.1).map(|x| x.0.as_str())
    }
    /// Relatos no Windows pelo menos iguais aos do Linux (ou sem dado de sistema).
    pub fn windows_primeiro(&self) -> bool {
        let n = |so: &str| self.por_so.iter().find(|x| x.0.eq_ignore_ascii_case(so)).map(|x| x.1).unwrap_or(0);
        n("Windows") >= n("Linux")
    }
    pub fn etapa_txt(&self) -> &'static str {
        match self.alcancou.as_str() {
            "playable" => "Jogável",
            "world" => "No mundo",
            "menu" => "Menu principal",
            "boots" => "Primeiro frame",
            "loads" => "Exe rodando",
            _ => "Em preparo",
        }
    }
    pub fn status_txt(&self) -> &'static str {
        match self.status.as_str() {
            "testing" => "em teste",
            "held" => "em espera",
            "retired" => "aposentado",
            _ => "",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Catalogo {
    pub itens: Vec<Item>,
    pub atualizado: String,
    /// true quando veio da copia local (sem rede)
    pub do_cache: bool,
}

fn cache(raiz: &Raiz) -> PathBuf {
    raiz.dados().join("portwatch.json")
}

fn f(v: &Value) -> Option<f64> {
    v.as_f64()
}

fn lista_gpu(v: Option<&Value>) -> Vec<(String, u64, Option<f64>)> {
    let mut l: Vec<_> = v
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, x)| (k.clone(), x["reports"].as_u64().unwrap_or(0), f(&x["fps"]))).collect())
        .unwrap_or_default();
    l.sort_by(|a, b| b.1.cmp(&a.1));
    l
}

/// Le o JSON do site (formato de data/community.json).
pub fn interpretar(txt: &str) -> Result<Catalogo, String> {
    let v: Value = serde_json::from_str(txt).map_err(|e| format!("dados do PortWatch invalidos: {e}"))?;
    let builds = v.get("builds").and_then(Value::as_object).ok_or("dados do PortWatch sem 'builds'")?;
    let mut itens = Vec::new();
    for (id, b) in builds {
        let repo = b["repo"].as_str().unwrap_or_default().trim().to_string();
        if repo.is_empty() {
            continue;
        }
        let gta = &b["gta"];
        let mut etapas = [0.0; 5];
        for (i, (k, _)) in ETAPAS.iter().enumerate() {
            etapas[i] = f(&gta[*k]).unwrap_or(0.0).clamp(0.0, 1.0);
        }
        let faixa = b["fpsRange"].as_array().and_then(|a| Some((f(a.first()?)?, f(a.get(1)?)?)));
        itens.push(Item {
            id: id.clone(),
            nome: b["name"].as_str().unwrap_or(id).to_string(),
            repo,
            status: b["status"].as_str().unwrap_or_default().to_string(),
            rt: b["rt"].as_str() == Some("on"),
            nota: f(&b["lab"]["score"]).or_else(|| f(&b["siteScore"])),
            alcancou: b["lab"]["reached"].as_str().unwrap_or_default().to_string(),
            etapas,
            barra_fps: f(&b["lab"]["tracks"]["perf"]).unwrap_or(0.0).clamp(0.0, 1.0),
            barra_fid: f(&b["lab"]["tracks"]["render"]).or_else(|| f(&gta["render"])).unwrap_or(0.0).clamp(0.0, 1.0),
            barra_mem: f(&b["lab"]["tracks"]["memory"]).unwrap_or(0.0).clamp(0.0, 1.0),
            fps: f(&gta["fps"]),
            fps_faixa: faixa,
            fidelidade: f(&gta["render"]),
            vram: f(&gta["vramGb"]),
            ram: f(&gta["ramGb"]),
            quedas_h: f(&b["crashesPerHour"]),
            testadores: b["testers"].as_u64().unwrap_or(0),
            relatos: b["reports"].as_u64().unwrap_or(0),
            por_gpu: lista_gpu(b.get("byVendor")),
            por_so: lista_gpu(b.get("byOs")),
            suspeito: b["burst"].as_bool().unwrap_or(false),
        });
    }
    // mesma ordem do site: nota, depois fps
    itens.sort_by(|a, b| {
        let k = |x: &Item| (x.nota.unwrap_or(-1.0), x.fps.unwrap_or(-1.0));
        k(b).partial_cmp(&k(a)).unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(Catalogo { itens, atualizado: v["updated"].as_str().unwrap_or_default().to_string(), do_cache: false })
}

/// Baixa os dados do site e guarda uma copia em dados\portwatch.json; sem rede, usa a copia.
pub fn carregar(raiz: &Raiz) -> Result<Catalogo, String> {
    let agente = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).build().new_agent();
    let rede = agente
        .get(URL_DADOS)
        .header("User-Agent", "RuntimeXbox-Launcher")
        .call()
        .map_err(|e| e.to_string())
        .and_then(|mut r| r.body_mut().with_config().limit(64 * 1024 * 1024).read_to_string().map_err(|e| e.to_string()));
    match rede.and_then(|t| interpretar(&t).map(|c| (c, t))) {
        Ok((c, txt)) => {
            let _ = fs::create_dir_all(raiz.dados());
            let _ = fs::write(cache(raiz), txt);
            Ok(c)
        }
        Err(e) => {
            crate::util::log(format!("PortWatch: {e}; usando a copia local"));
            let txt = fs::read_to_string(cache(raiz)).map_err(|_| format!("PortWatch fora do ar ({e}) e sem copia local"))?;
            let mut c = interpretar(&txt)?;
            c.do_cache = true;
            Ok(c)
        }
    }
}

/// Ranking da GPU: maior fps medio nela, so ports em teste e com 10 relatos ou mais nela.
/// Com `sem_suspeitos`, tira os que o site marcou com rajada de relatos.
pub fn ranking<'a>(c: &'a Catalogo, gpu: &str, sem_suspeitos: bool) -> Vec<&'a Item> {
    let mut v: Vec<&Item> = c
        .itens
        .iter()
        .filter(|i| i.status != "retired" && !(sem_suspeitos && i.suspeito))
        .filter(|i| i.por_gpu.iter().any(|(g, n, f)| g.eq_ignore_ascii_case(gpu) && *n >= 10 && f.is_some()))
        .collect();
    v.sort_by(|a, b| b.fps_gpu(gpu).partial_cmp(&a.fps_gpu(gpu)).unwrap_or(std::cmp::Ordering::Equal));
    v
}

/// Top 1 do PortWatch para a GPU: ranking sem os relatos suspeitos e sem os ports testados
/// mais no Linux que no Windows (o launcher roda no Windows).
pub fn top1<'a>(c: &'a Catalogo, gpu: &str) -> Option<&'a Item> {
    ranking(c, gpu, true).into_iter().find(|i| i.windows_primeiro())
}

/// O principal acompanha o top 1 da GPU deste PC, quando ele ja esta no launcher e ativo.
/// Devolve o aviso para a tela (None se nada mudou).
pub fn seguir_top1(raiz: &Raiz, cfg: &Config) -> Option<String> {
    let gpu = crate::config::fabricante_gpu()?;
    let c = carregar(raiz).ok()?;
    let top = top1(&c, gpu)?;
    let fps = top.fps_gpu(gpu).unwrap_or(0.0);
    match no_launcher(cfg, &top.repo) {
        Some(p) if !p.ativo => Some(format!("Top 1 {gpu} no PortWatch: {} ({fps:.1} fps), desativado no launcher.", top.nome)),
        Some(p) if cfg.principal().is_some_and(|x| x.id == p.id) => None,
        Some(p) => match crate::config::gravar_principal(raiz, &p.id) {
            Ok(()) => {
                crate::util::log(format!("principal agora e {} (top 1 {gpu} no PortWatch, {fps:.1} fps)", p.id));
                Some(format!("Port principal trocado para {}: é o top 1 {gpu} no PortWatch ({fps:.1} fps).", p.nome))
            }
            Err(e) => Some(format!("Não troquei o principal para {}: {e}", p.nome)),
        },
        None => Some(format!("Top 1 {gpu} no PortWatch: {} ({fps:.1} fps), ainda fora do launcher (aba Ports > Incluir).", top.nome)),
    }
}

/// "dono/repo" a partir do que o usuario colar: URL do GitHub (com ou sem .git, /tree/...),
/// git@github.com:dono/repo.git ou dono/repo. Outros hosts: devolve a URL inteira.
pub fn normalizar_repo(s: &str) -> Result<String, String> {
    let s = crate::config::limpar_caminho(s);
    let s = s.trim_end_matches('/');
    if s.is_empty() {
        return Err("Cole o endereço git do projeto.".into());
    }
    let resto = s
        .strip_prefix("git@github.com:")
        .or_else(|| s.strip_prefix("https://github.com/"))
        .or_else(|| s.strip_prefix("http://github.com/"))
        .or_else(|| s.strip_prefix("github.com/"));
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    match resto {
        Some(r) => {
            let mut p = r.split('/');
            let (dono, repo) = (p.next().unwrap_or(""), p.next().unwrap_or("").trim_end_matches(".git"));
            if dono.is_empty() || repo.is_empty() || !dono.chars().all(ok) || !repo.chars().all(ok) {
                return Err(format!("Endereço do GitHub inválido: {s}"));
            }
            Ok(format!("{dono}/{repo}"))
        }
        None if s.starts_with("https://") => {
            if s.contains(char::is_whitespace) || s.contains('"') || s.contains('\'') {
                return Err(format!("Endereço inválido: {s}"));
            }
            Ok(s.trim_end_matches(".git").to_string())
        }
        None => {
            let mut p = s.split('/');
            match (p.next(), p.next(), p.next()) {
                (Some(d), Some(r), None) if !d.is_empty() && !r.is_empty() && d.chars().all(ok) && r.chars().all(ok) => Ok(format!("{d}/{}", r.trim_end_matches(".git"))),
                _ => Err(format!("Use https://github.com/dono/projeto (ou dono/projeto): {s}")),
            }
        }
    }
}

/// dono/projeto, sem host (o espelho git.larpcity.xyz/larpcity/larp vale como larpcity/larp do GitHub).
fn dono_projeto(s: &str) -> Option<String> {
    let s = crate::config::limpar_caminho(s);
    let s = s.trim_end_matches('/').trim_end_matches(".git");
    let s = s.split("://").last().unwrap_or(s);
    let s = s.strip_prefix("git@").map(|x| x.replacen(':', "/", 1)).unwrap_or(s.to_string());
    let partes: Vec<&str> = s.split('/').filter(|x| !x.is_empty()).collect();
    // com host (tem ponto no primeiro pedaco): os dois seguintes; sem host: os dois primeiros
    let (d, p) = if partes.first().is_some_and(|x| x.contains('.')) { (partes.get(1)?, partes.get(2)?) } else { (partes.first()?, partes.get(1)?) };
    Some(format!("{d}/{}", p.trim_end_matches(".git")).to_lowercase())
}

/// Mesmo repositorio (sem diferenciar maiusculas, host, https:// ou .git)?
pub fn mesmo_repo(a: &str, b: &str) -> bool {
    match (dono_projeto(a), dono_projeto(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// O port do launcher que usa esse repositorio (atual ou antigo), se houver.
pub fn no_launcher<'a>(cfg: &'a Config, repo: &str) -> Option<&'a crate::config::Port> {
    cfg.ports.iter().find(|p| mesmo_repo(&p.repo, repo) || p.repos_antigos.iter().any(|r| mesmo_repo(r, repo)))
}

fn id_de(repo: &str) -> String {
    let nome = repo.rsplit('/').next().unwrap_or(repo);
    let mut id: String = nome.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    id = id.trim_matches('-').to_string();
    if id.is_empty() { "port".into() } else { id }
}

/// Acrescenta um [[port]] ao launcher.toml com o modelo do port principal (larp), DESATIVADO:
/// so entra no launcher; nada e baixado nem compilado. Devolve o id criado.
pub fn incluir(raiz: &Raiz, cfg: &Config, entrada: &str, nome: Option<&str>) -> Result<String, String> {
    use toml_edit::{Array, ArrayOfTables, DocumentMut, Item as TItem, Table, value};
    let repo = normalizar_repo(entrada)?;
    if let Some(p) = no_launcher(cfg, &repo) {
        return Err(format!("{repo} já está no launcher (port {}).", p.id));
    }
    let url = if repo.starts_with("https://") { format!("{repo}.git") } else { format!("https://github.com/{repo}.git") };
    let mut id = id_de(&repo);
    if cfg.port(&id).is_some() {
        let dono = repo.trim_start_matches("https://").split('/').next().unwrap_or("x");
        id = format!("{id}-{}", id_de(dono));
    }
    let mut n = 2;
    let base = id.clone();
    while cfg.port(&id).is_some() {
        id = format!("{base}-{n}");
        n += 1;
    }
    let modelo = cfg.principal().or_else(|| cfg.ports.first());
    let arq = raiz.config();
    let txt = fs::read_to_string(&arq).map_err(|e| format!("{}: {e}", arq.display()))?;
    let mut doc: DocumentMut = txt.parse().map_err(|e| format!("{}: {e}", arq.display()))?;
    let mut t = Table::new();
    t["id"] = value(id.as_str());
    t["nome"] = value(nome.filter(|s| !s.trim().is_empty()).unwrap_or(&id));
    t["ativo"] = value(false);
    t["repo"] = value(url.as_str());
    t["ramo"] = value("main");
    t["fonte"] = value(format!("fontes\\{id}"));
    t["instalacao"] = value(format!("{id}\\bin"));
    t["dados"] = value(format!("dados\\{id}"));
    let arr = |v: &[String]| {
        let mut a = Array::new();
        for s in v {
            a.push(s.as_str());
        }
        a
    };
    match modelo {
        Some(m) => {
            t["build"] = value(arr(&m.build));
            t["exe"] = value(m.exe.as_str());
            t["args"] = value(arr(&m.args));
            if !m.processos.is_empty() {
                t["processos"] = value(arr(&m.processos));
            }
            if !m.runtimes.is_empty() {
                t["runtimes"] = value(arr(&m.runtimes));
            }
            // Pastas geradas pelo build (ex.: target\shader-replace); sem elas forks do larp
            // fecham na hora ("no replacement shaders"). Se o fork nao gerar, a instalacao so avisa.
            if !m.copiar.is_empty() {
                let mut a = Array::new();
                for [de, para] in &m.copiar {
                    a.push(arr(&[de.clone(), para.clone()]));
                }
                t["copiar"] = value(a);
            }
            if !m.env.is_empty() {
                let mut e = Table::new();
                for (k, v) in &m.env {
                    e[k.as_str()] = value(v.as_str());
                }
                t.insert("env", TItem::Table(e));
            }
            // Mesmos saves do principal: sem isso o port novo abre sem o progresso do jogador.
            if let Some(s) = &m.saves {
                let mut e = Table::new();
                e["sub"] = value(s.sub.as_str());
                e["pasta"] = value(s.pasta.as_str());
                e["importar_de"] = value(arr(&s.importar_de));
                e["devolver_para"] = value(arr(&s.devolver_para));
                t.insert("saves", TItem::Table(e));
            }
        }
        None => {
            t["build"] = value(arr(&["build".into(), "--release".into(), "--locked".into()]));
            t["exe"] = value(format!("target\\release\\{id}.exe"));
            t["args"] = value(Array::new());
        }
    }
    t.decor_mut().set_prefix(format!(
        "\n# Incluido pela aba Ports ({}). Desativado: confira build e exe no codigo do projeto antes de ativar.\n",
        crate::util::agora()
    ));
    match doc.get_mut("port").and_then(TItem::as_array_of_tables_mut) {
        Some(a) => a.push(t),
        None => {
            let mut a = ArrayOfTables::new();
            a.push(t);
            doc.insert("port", TItem::ArrayOfTables(a));
        }
    }
    let novo = doc.to_string();
    toml::from_str::<Config>(&novo).map_err(|e| format!("port nao incluido (config ficaria invalida): {e}"))?;
    fs::write(&arq, novo).map_err(|e| format!("Não consegui gravar {}: {e}", arq.display()))?;
    crate::util::log(format!("port {id} incluido ({url}), desativado"));
    Ok(id)
}

/// Liga ou desliga um port (campo ativo) no launcher.toml.
pub fn gravar_ativo(raiz: &Raiz, id: &str, ativo: bool) -> Result<(), String> {
    use toml_edit::{DocumentMut, Item as TItem, value};
    let arq = raiz.config();
    let txt = fs::read_to_string(&arq).map_err(|e| format!("{}: {e}", arq.display()))?;
    let mut doc: DocumentMut = txt.parse().map_err(|e| format!("{}: {e}", arq.display()))?;
    let ports = doc.get_mut("port").and_then(TItem::as_array_of_tables_mut).ok_or("launcher.toml sem [[port]]")?;
    let t = ports.iter_mut().find(|t| t.get("id").and_then(|v| v.as_str()) == Some(id)).ok_or(format!("port {id} nao esta no launcher.toml"))?;
    t["ativo"] = value(ativo);
    fs::write(&arq, doc.to_string()).map_err(|e| format!("{}: {e}", arq.display()))
}

/// Grava o exe descoberto na compilacao e troca o nome antigo na lista de processos.
pub fn gravar_exe(raiz: &Raiz, id: &str, exe: &str, processos: &[String]) -> Result<(), String> {
    use toml_edit::{Array, DocumentMut, Item as TItem, value};
    let arq = raiz.config();
    let txt = fs::read_to_string(&arq).map_err(|e| format!("{}: {e}", arq.display()))?;
    let mut doc: DocumentMut = txt.parse().map_err(|e| format!("{}: {e}", arq.display()))?;
    let ports = doc.get_mut("port").and_then(TItem::as_array_of_tables_mut).ok_or("launcher.toml sem [[port]]")?;
    let t = ports.iter_mut().find(|t| t.get("id").and_then(|v| v.as_str()) == Some(id)).ok_or(format!("port {id} nao esta no launcher.toml"))?;
    t["exe"] = value(exe);
    t["processos"] = value(processos.iter().map(String::as_str).collect::<Array>());
    fs::write(&arq, doc.to_string()).map_err(|e| format!("{}: {e}", arq.display()))
}

/// Exe gerado agora pelo cargo quando o nome configurado nao existe (ex.: vodka gera vodka.exe,
/// nao larp.exe). So aceita se houver exatamente um .exe novo na pasta, para nao chutar.
pub fn descobrir_exe(pasta: &std::path::Path, desde: std::time::SystemTime) -> Option<String> {
    let novos: Vec<String> = fs::read_dir(pasta)
        .ok()?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")))
        .filter(|e| e.metadata().and_then(|m| m.modified()).is_ok_and(|m| m >= desde))
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    (novos.len() == 1).then(|| novos[0].clone())
}

/// Troca o nome antigo do exe pelo novo na lista de processos (o jogo continua na lista).
pub fn trocar_processo(processos: &[String], antigo: &str, novo: &str) -> Vec<String> {
    let mut v: Vec<String> = processos.iter().map(|p| if p.eq_ignore_ascii_case(antigo) { novo.to_string() } else { p.clone() }).collect();
    if !v.iter().any(|p| p.eq_ignore_ascii_case(novo)) {
        v.insert(0, novo.to_string());
    }
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn descobre_exe_com_outro_nome() {
        let d = std::env::temp_dir().join(format!("rxl-exe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let antes = std::time::SystemTime::now() - std::time::Duration::from_secs(2);
        fs::write(d.join("vodka.exe"), b"x").unwrap();
        fs::write(d.join("vodka.pdb"), b"x").unwrap();
        assert_eq!(descobrir_exe(&d, antes).as_deref(), Some("vodka.exe"));
        fs::write(d.join("outro.exe"), b"x").unwrap();
        assert_eq!(descobrir_exe(&d, antes), None, "dois exes novos: nao chuta");
        let _ = fs::remove_dir_all(&d);
        let p = vec!["larp.exe".to_string(), "game_scarlett_master.exe".to_string()];
        assert_eq!(trocar_processo(&p, "larp.exe", "vodka.exe"), vec!["vodka.exe", "game_scarlett_master.exe"]);
    }

    #[test]
    fn normaliza_enderecos() {
        assert_eq!(normalizar_repo("https://github.com/skuza-oss/vodka").unwrap(), "skuza-oss/vodka");
        assert_eq!(normalizar_repo("https://github.com/skuza-oss/vodka.git/").unwrap(), "skuza-oss/vodka");
        assert_eq!(normalizar_repo("git@github.com:larpcity/larp.git").unwrap(), "larpcity/larp");
        assert_eq!(normalizar_repo("https://github.com/a/b/tree/main").unwrap(), "a/b");
        assert_eq!(normalizar_repo(" JustNowaa/JustCity ").unwrap(), "JustNowaa/JustCity");
        assert_eq!(normalizar_repo("https://git.larpcity.xyz/larpcity/larp.git").unwrap(), "https://git.larpcity.xyz/larpcity/larp");
        assert!(normalizar_repo("nada").is_err());
        assert!(normalizar_repo("").is_err());
        assert!(mesmo_repo("https://github.com/larpcity/larp.git", "LarpCity/Larp"));
        assert!(mesmo_repo("https://github.com/larpcity/larp.git", "git.larpcity.xyz/larpcity/larp"));
        assert!(mesmo_repo("git@github.com:a/b.git", "https://github.com/a/b/tree/main"));
        assert!(!mesmo_repo("a/b", "a/c"));
    }

    #[test]
    fn le_dados_do_site() {
        let txt = r#"{"updated":"2026-12-11","builds":{
            "vodka":{"name":"vodka","repo":"skuza-oss/vodka","status":"testing","rt":"off",
              "gta":{"loads":1,"boots":1,"menu":1,"world":1,"playable":1,"render":0.75,"fps":30.4,"vramGb":9.2,"ramGb":11},
              "lab":{"score":92,"reached":"playable"},"testers":194,"reports":92,"crashesPerHour":0.32,"fpsRange":[29,31],
              "byVendor":{"NVIDIA":{"reports":86,"fps":30.8},"AMD":{"reports":0,"fps":null}}},
            "rtx":{"name":"RTX","repo":"a/rtx","status":"held","rt":"on","gta":{"loads":1,"boots":0.5},"lab":{"score":10,"reached":"loads"},
              "byVendor":{"AMD":{"reports":3,"fps":4.1}}},
            "semrepo":{"name":"x"}}}"#;
        let c = interpretar(txt).unwrap();
        assert_eq!(c.itens.len(), 2);
        let v = &c.itens[0];
        assert_eq!(v.repo, "skuza-oss/vodka");
        assert_eq!(v.fps, Some(30.4));
        assert_eq!(v.etapas, [1.0; 5]);
        assert!(v.tem_gpu("nvidia") && !v.tem_gpu("AMD") && !v.rt);
        assert_eq!(v.gpu_principal(), Some("NVIDIA"));
        let r = &c.itens[1];
        assert!(r.rt && r.tem_gpu("AMD"));
        assert_eq!(top1(&c, "NVIDIA").map(|x| x.id.as_str()), Some("vodka"));
        assert!(top1(&c, "AMD").is_none(), "3 relatos nao bastam para ser top 1");
        assert_eq!(r.etapas[1], 0.5);
        assert_eq!(r.fps_gpu("AMD"), Some(4.1));
    }

    #[test]
    fn inclui_port_desativado() {
        let d = std::env::temp_dir().join(format!("rxl-cat-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("config")).unwrap();
        fs::write(d.join(r"config\launcher.toml"), crate::config::MODELO).unwrap();
        let raiz = Raiz(d.clone());
        let cfg = crate::config::carregar(&raiz).unwrap();
        let id = incluir(&raiz, &cfg, "https://github.com/skuza-oss/vodka", Some("vodka")).unwrap();
        let cfg2 = crate::config::carregar(&raiz).unwrap();
        let p = cfg2.port(&id).unwrap();
        assert!(!p.ativo);
        assert_eq!(p.repo, "https://github.com/skuza-oss/vodka.git");
        let principal = cfg.ports.iter().find(|x| x.principal).or(cfg.ports.first()).unwrap();
        assert_eq!(p.copiar, principal.copiar, "leva as pastas do build (shader-replace)");
        let (ps, ms) = (p.saves.as_ref(), principal.saves.as_ref());
        assert!(ms.is_some());
        assert_eq!(ps.map(|s| (&s.sub, &s.pasta, &s.importar_de)), ms.map(|s| (&s.sub, &s.pasta, &s.importar_de)), "leva os saves");
        assert!(incluir(&raiz, &cfg2, "skuza-oss/vodka", None).is_err());
        gravar_ativo(&raiz, &id, true).unwrap();
        assert!(crate::config::carregar(&raiz).unwrap().port(&id).unwrap().ativo);
        let _ = fs::remove_dir_all(&d);
    }
}

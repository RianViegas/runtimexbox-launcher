//! Catalogo de mods do PortWatch (portwatch-vi.xyz/mods): nome, categoria, descricao e em quais
//! ports a comunidade confirmou que funciona. So le dados publicos e abre o link do projeto;
//! nao baixa, nao instala e nao executa nenhum mod.

use crate::config::Raiz;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

pub const URL_DADOS: &str = "https://portwatch-vi.xyz/data/mods.json";
pub const URL_SITE: &str = "https://portwatch-vi.xyz/mods/";

/// Categorias do site: (chave, nome na tela).
pub const CATEGORIAS: [(&str, &str); 8] = [
    ("graphics", "Gráficos"),
    ("fixes", "Correções"),
    ("menus", "Menus"),
    ("hooks", "Hooks"),
    ("multiplayer", "Multijogador"),
    ("launchers", "Launchers"),
    ("fun", "Diversão"),
    ("other", "Outros"),
];

#[derive(Clone, Debug, Default)]
pub struct Funciona {
    /// chave do port no site (ex.: vodka-continued)
    pub build: String,
    pub nome: String,
    pub sim: u64,
    pub total: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Mod {
    pub nome: String,
    pub repo: String,
    pub url: String,
    pub categoria: String,
    pub descricao: String,
    pub estrelas: u64,
    pub curtidas: u64,
    pub versao: String,
    pub atualizado: String,
    pub arquivado: bool,
    pub funciona: Vec<Funciona>,
}

impl Mod {
    pub fn categoria_txt(&self) -> &'static str {
        CATEGORIAS.iter().find(|(k, _)| *k == self.categoria).map(|x| x.1).unwrap_or("Outros")
    }
    /// Confirmado (maioria dos relatos "sim") num port com esse id ou nome?
    pub fn funciona_em(&self, ids: &[String]) -> bool {
        self.funciona.iter().any(|f| f.sim * 2 > f.total && ids.iter().any(|i| i.eq_ignore_ascii_case(&f.build) || i.eq_ignore_ascii_case(&f.nome)))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Catalogo {
    pub mods: Vec<Mod>,
    pub atualizado: String,
    pub do_cache: bool,
}

fn cache(raiz: &Raiz) -> PathBuf {
    raiz.dados().join("portwatch-mods.json")
}

fn url_de(m: &Value, repo: &str) -> String {
    if let Some(u) = m["repoUrl"].as_str().filter(|u| u.starts_with("https://")) {
        return u.to_string();
    }
    if repo.starts_with("https://") {
        repo.to_string()
    } else if repo.split('/').next().is_some_and(|x| x.contains('.')) {
        format!("https://{repo}")
    } else {
        format!("https://github.com/{repo}")
    }
}

/// Le o JSON do site (formato de data/mods.json).
pub fn interpretar(txt: &str) -> Result<Catalogo, String> {
    let v: Value = serde_json::from_str(txt).map_err(|e| format!("mods do PortWatch inválidos: {e}"))?;
    let lista = v["mods"].as_array().ok_or("mods do PortWatch sem a lista 'mods'")?;
    let mut mods: Vec<Mod> = lista
        .iter()
        .filter_map(|m| {
            let repo = m["repo"].as_str()?.trim().to_string();
            let gh = &m["gh"];
            let funciona = m["works"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|w| Funciona {
                            build: w["build"].as_str().unwrap_or_default().to_string(),
                            nome: w["name"].as_str().unwrap_or_default().to_string(),
                            sim: w["yes"].as_u64().unwrap_or(0),
                            total: w["n"].as_u64().unwrap_or(0),
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(Mod {
                nome: m["name"].as_str().unwrap_or(&repo).to_string(),
                url: url_de(m, &repo),
                repo,
                categoria: m["category"].as_str().unwrap_or("other").to_string(),
                descricao: gh["description"].as_str().or(gh["lead"].as_str()).unwrap_or_default().to_string(),
                estrelas: gh["stars"].as_u64().unwrap_or(0),
                curtidas: m["likes"].as_u64().unwrap_or(0),
                versao: gh["release"]["tag"].as_str().unwrap_or_default().to_string(),
                atualizado: gh["pushedAt"].as_str().unwrap_or_default().get(..10).unwrap_or_default().to_string(),
                arquivado: gh["archived"].as_bool().unwrap_or(false) || m["stale"].as_bool().unwrap_or(false),
                funciona,
            })
        })
        .collect();
    // mais confirmados primeiro, depois curtidas e estrelas
    mods.sort_by_key(|m| std::cmp::Reverse((m.funciona.iter().map(|f| f.sim).sum::<u64>(), m.curtidas, m.estrelas)));
    Ok(Catalogo { mods, atualizado: v["updated"].as_str().unwrap_or_default().to_string(), do_cache: false })
}

/// Baixa a lista do site e guarda uma copia em dados\portwatch-mods.json; sem rede, usa a copia.
pub fn carregar(raiz: &Raiz) -> Result<Catalogo, String> {
    let agente = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).build().new_agent();
    let rede = agente
        .get(URL_DADOS)
        .header("User-Agent", "RuntimeXbox-Launcher")
        .call()
        .map_err(|e| e.to_string())
        .and_then(|mut r| r.body_mut().with_config().limit(32 * 1024 * 1024).read_to_string().map_err(|e| e.to_string()));
    match rede.and_then(|t| interpretar(&t).map(|c| (c, t))) {
        Ok((c, txt)) => {
            let _ = fs::create_dir_all(raiz.dados());
            let _ = fs::write(cache(raiz), txt);
            Ok(c)
        }
        Err(e) => {
            crate::util::log(format!("PortWatch (mods): {e}; usando a copia local"));
            let txt = fs::read_to_string(cache(raiz)).map_err(|_| format!("PortWatch fora do ar ({e}) e sem cópia local dos mods"))?;
            let mut c = interpretar(&txt)?;
            c.do_cache = true;
            Ok(c)
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_mods_e_confere_port() {
        let txt = r#"{"updated":"2026-12-29T22:00:00Z","mods":[
            {"name":"Velocimetro","repo":"dono/velo","category":"other","likes":2,
             "works":[{"build":"vodka-continued","name":"vodka-continued","yes":2,"n":2},{"build":"darner","name":"Darner","yes":0,"n":1}],
             "gh":{"description":"mph no minimapa","stars":3,"pushedAt":"2026-12-29T21:35:41Z","release":{"tag":"v0.3.2"}}},
            {"name":"Rad","repo":"rad:zABC@oak.radicle.garden","repoUrl":"https://radicle.network/x","category":"multiplayer","works":[]}
        ]}"#;
        let c = interpretar(txt).unwrap();
        assert_eq!(c.mods.len(), 2);
        let v = &c.mods[0];
        assert_eq!(v.nome, "Velocimetro");
        assert_eq!(v.url, "https://github.com/dono/velo");
        assert_eq!(v.atualizado, "2026-12-29");
        assert!(v.funciona_em(&["vodka-continued".into()]));
        assert!(!v.funciona_em(&["Darner".into()]));
        assert_eq!(c.mods[1].url, "https://radicle.network/x");
        assert_eq!(c.mods[1].categoria_txt(), "Multijogador");
    }
}

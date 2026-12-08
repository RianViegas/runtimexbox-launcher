//! Configuracao (config\launcher.toml) e estado salvo (dados\launcher-estado.json).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const MODELO: &str = include_str!("../config/launcher.exemplo.toml");

#[derive(Deserialize, Clone, Debug)]
pub struct Config {
    #[serde(default)]
    pub jogo: String,
    #[serde(default)]
    pub port_padrao: String,
    #[serde(default = "sim")]
    pub verificar_ao_abrir: bool,
    /// Ao abrir: "principal" (atualiza sozinho o launcher e o port principal; os outros so avisa)
    /// ou "avisar" (so confere e abre a janela de atualizacoes).
    #[serde(default = "principal")]
    pub ao_abrir: String,
    #[serde(default = "tres")]
    pub esconder_cursor_seg: u64,
    #[serde(default = "sim")]
    pub medir_fps: bool,
    pub launcher: LauncherCfg,
    #[serde(rename = "port", default)]
    pub ports: Vec<Port>,
}

fn sim() -> bool {
    true
}
fn principal() -> String {
    "principal".into()
}
fn tres() -> u64 {
    3
}

#[derive(Deserialize, Clone, Debug)]
pub struct LauncherCfg {
    pub repo: String,
    #[serde(default = "main")]
    pub ramo: String,
}

fn main() -> String {
    "main".into()
}

#[derive(Deserialize, Clone, Debug)]
pub struct Port {
    pub id: String,
    pub nome: String,
    #[serde(default = "sim")]
    pub ativo: bool,
    /// Port principal: vem marcado na janela de atualizacoes e e o unico atualizado sozinho ao abrir.
    #[serde(default)]
    pub principal: bool,
    pub repo: String,
    #[serde(default)]
    pub repos_antigos: Vec<String>,
    #[serde(default = "main")]
    pub ramo: String,
    pub fonte: String,
    pub instalacao: String,
    pub dados: String,
    pub build: Vec<String>,
    pub exe: String,
    #[serde(default)]
    pub copiar: Vec<[String; 2]>,
    #[serde(default)]
    pub patches: Vec<String>,
    #[serde(default)]
    pub runtimes: Vec<String>,
    pub args: Vec<String>,
    #[serde(default)]
    pub processos: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub saves: Option<Saves>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Saves {
    pub sub: String,
    pub pasta: String,
    #[serde(default)]
    pub importar_de: Vec<String>,
    #[serde(default)]
    pub devolver_para: Vec<String>,
}

/// Pastas da instalacao.
#[derive(Clone, Debug)]
pub struct Raiz(pub PathBuf);

impl Raiz {
    /// A raiz e a pasta acima de launcher\RuntimeXbox.exe quando ela tem config\;
    /// senao RXL_RAIZ; senao %USERPROFILE%\RuntimeXbox.
    pub fn descobrir() -> Raiz {
        if let Some(r) = std::env::var_os("RXL_RAIZ") {
            return Raiz(PathBuf::from(r));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(acima) = exe.parent().and_then(|p| p.parent()) {
                if acima.join("config").is_dir() && exe.parent().unwrap().file_name().is_some_and(|n| n == "launcher") {
                    return Raiz(acima.to_path_buf());
                }
            }
        }
        Raiz(crate::util::home().join("RuntimeXbox"))
    }
    pub fn p(&self, rel: &str) -> PathBuf {
        let r = Path::new(rel);
        if r.is_absolute() { r.to_path_buf() } else { self.0.join(rel) }
    }
    pub fn config(&self) -> PathBuf {
        self.0.join(r"config\launcher.toml")
    }
    pub fn dados(&self) -> PathBuf {
        self.0.join("dados")
    }
}

pub fn carregar(raiz: &Raiz) -> Result<Config, String> {
    let arq = raiz.config();
    if !arq.exists() {
        fs::create_dir_all(arq.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&arq, MODELO).map_err(|e| e.to_string())?;
        crate::util::log(format!("config criada com o modelo: {}", arq.display()));
    }
    let txt = fs::read_to_string(&arq).map_err(|e| format!("{}: {e}", arq.display()))?;
    toml::from_str::<Config>(&txt).map_err(|e| format!("{}: {e}", arq.display()))
}

/// Tira BOM (arquivo gravado pelo PowerShell/Painel antigo), marcas invisiveis de direcao
/// ("Copiar como caminho" pode trazer U+202A), espacos e aspas.
pub fn limpar_caminho(s: &str) -> String {
    let invisivel = |c: char| matches!(c, '\u{feff}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}');
    let s: String = s.chars().filter(|c| !invisivel(*c)).collect();
    s.trim().trim_matches('"').trim().to_string()
}

impl Config {
    /// Caminho do jogo: o da config ou o de config\jogo-exe.txt.
    pub fn jogo(&self, raiz: &Raiz) -> Option<PathBuf> {
        let s = if limpar_caminho(&self.jogo).is_empty() {
            limpar_caminho(&fs::read_to_string(raiz.0.join(r"config\jogo-exe.txt")).ok()?)
        } else {
            limpar_caminho(&self.jogo)
        };
        if s.is_empty() { None } else { Some(PathBuf::from(crate::util::expandir_env(&s))) }
    }
    pub fn ativos(&self) -> impl Iterator<Item = &Port> {
        self.ports.iter().filter(|p| p.ativo)
    }
    pub fn port(&self, id: &str) -> Option<&Port> {
        self.ports.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }
    /// O port com `principal = true`; se nenhum tiver, o port_padrao.
    pub fn principal(&self) -> Option<&Port> {
        self.ativos().find(|p| p.principal).or_else(|| self.port(&self.port_padrao).filter(|p| p.ativo))
    }
    pub fn so_avisar(&self) -> bool {
        self.ao_abrir.trim().eq_ignore_ascii_case("avisar")
    }
}

/// Troca (ou acrescenta) `chave = valor` no topo do launcher.toml, mantendo os comentarios.
pub fn gravar_opcao(raiz: &Raiz, chave: &str, valor_toml: &str) -> Result<(), String> {
    let arq = raiz.config();
    let txt = fs::read_to_string(&arq).map_err(|e| e.to_string())?;
    let mut feito = false;
    let mut linhas: Vec<String> = Vec::new();
    for l in txt.lines() {
        let t = l.trim_start();
        if !feito && t.starts_with(chave) && t[chave.len()..].trim_start().starts_with('=') {
            linhas.push(format!("{chave} = {valor_toml}"));
            feito = true;
        } else {
            linhas.push(l.to_string());
        }
    }
    if !feito {
        let i = linhas.iter().position(|l| l.trim_start().starts_with('[')).unwrap_or(linhas.len());
        linhas.insert(i, format!("{chave} = {valor_toml}"));
        linhas.insert(i + 1, String::new());
    }
    let novo = linhas.join("\r\n") + "\r\n";
    toml::from_str::<Config>(&novo).map_err(|e| format!("config ficaria invalida: {e}"))?;
    fs::write(&arq, novo).map_err(|e| e.to_string())
}

impl Port {
    pub fn fonte(&self, r: &Raiz) -> PathBuf {
        r.p(&self.fonte)
    }
    pub fn bin(&self, r: &Raiz) -> PathBuf {
        r.p(&self.instalacao)
    }
    pub fn pasta_dados(&self, r: &Raiz) -> PathBuf {
        r.p(&self.dados)
    }
    pub fn exe_instalado(&self, r: &Raiz) -> PathBuf {
        self.bin(r).join(Path::new(&self.exe).file_name().unwrap())
    }
    /// Troca {raiz} {bin} {dados} {jogo} {jogo_dir} e %VAR%.
    pub fn expandir(&self, s: &str, r: &Raiz, jogo: Option<&Path>) -> String {
        let jogo_s = jogo.map(|j| j.to_string_lossy().to_string()).unwrap_or_default();
        let jogo_dir = jogo.and_then(|j| j.parent()).map(|j| j.to_string_lossy().to_string()).unwrap_or_default();
        let t = s
            .replace("{raiz}", &r.0.to_string_lossy())
            .replace("{bin}", &self.bin(r).to_string_lossy())
            .replace("{dados}", &self.pasta_dados(r).to_string_lossy())
            .replace("{jogo_dir}", &jogo_dir)
            .replace("{jogo}", &jogo_s);
        crate::util::expandir_env(&t)
    }
}

// ------------------------------------------------------------------ estado

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct EstadoPort {
    /// Commit instalado em bin (sem os patches locais).
    pub commit: String,
    pub instalado_em: String,
    #[serde(default)]
    pub patches: Vec<String>,
    /// Commit cuja compilacao falhou (nao tenta de novo ate mudar ou forcar).
    #[serde(default)]
    pub falhou: String,
    #[serde(default)]
    pub aviso: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Estado {
    #[serde(default)]
    pub ports: BTreeMap<String, EstadoPort>,
}

pub fn arquivo_estado(r: &Raiz) -> PathBuf {
    r.dados().join("launcher-estado.json")
}

pub fn ler_estado(r: &Raiz) -> Estado {
    fs::read_to_string(arquivo_estado(r)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn salvar_estado(r: &Raiz, e: &Estado) {
    let _ = fs::create_dir_all(r.dados());
    if let Ok(t) = serde_json::to_string_pretty(e) {
        let tmp = arquivo_estado(r).with_extension("json.tmp");
        if fs::write(&tmp, t).is_ok() {
            let _ = fs::rename(&tmp, arquivo_estado(r));
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn principal_e_opcao() {
        let cfg: Config = toml::from_str(MODELO).unwrap();
        assert_eq!(cfg.principal().unwrap().id, "larp");
        assert!(!cfg.so_avisar());
        let dir = std::env::temp_dir().join(format!("rxl-teste-{}", std::process::id()));
        let raiz = Raiz(dir.clone());
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(raiz.config(), MODELO).unwrap();
        gravar_opcao(&raiz, "ao_abrir", "\"avisar\"").unwrap();
        let txt = fs::read_to_string(raiz.config()).unwrap();
        let cfg: Config = toml::from_str(&txt).unwrap();
        assert!(cfg.so_avisar());
        assert!(txt.contains("# Configuracao do launcher"), "comentarios mantidos");
        let _ = fs::remove_dir_all(dir);
    }
    #[test]
    fn modelo_le() {
        let c: Config = toml::from_str(MODELO).unwrap();
        assert_eq!(c.ports.len(), 3);
        let l = c.port("larp").unwrap();
        assert_eq!(l.env["LARP_BORDERLESS_EXACT"], "1");
        assert_eq!(l.patches, vec!["larp-painel2.patch"]);
        let r = Raiz(PathBuf::from(r"C:\RX"));
        assert_eq!(l.expandir("{bin}\\dlss", &r, None), r"C:\RX\larp\bin\dlss");
        assert_eq!(
            l.expandir("{jogo_dir}", &r, Some(Path::new(r"D:\G\game.exe"))),
            r"D:\G"
        );
    }

    #[test]
    fn caminho_com_bom() {
        assert_eq!(super::limpar_caminho("\u{feff}C:\\Jogo\\a.exe\r\n"), r"C:\Jogo\a.exe");
        assert_eq!(super::limpar_caminho("\u{202a}\"C:\\x y\\a.exe\""), r"C:\x y\a.exe");
    }
}

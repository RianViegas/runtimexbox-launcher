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
    /// Tela "Configuracoes do jogo" ([port.ajustes]). Ausente: valem as variaveis de [port.env].
    #[serde(default)]
    pub ajustes: Option<Ajustes>,
}

/// Como o jogo abre (tela "Configuracoes do jogo"), salvo por port em [port.ajustes].
/// Os valores sao os que o larp aceita (conferidos no codigo-fonte dele).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Ajustes {
    /// larp run --console: "series-x" (saida 4K, mais memoria de video) | "series-s" (1080p, mais leve)
    pub console: String,
    /// LARP_PROMPTS: "playstation" | "xbox" | "keys"
    pub controle: String,
    /// LARP_DISPLAY_MODE: "borderless" (com LARP_BORDERLESS_EXACT=1) | "windowed"
    pub tela: String,
    /// LARP_RESOLUTION: "1440p" | "1080p" | "4k"
    pub resolucao: String,
    /// LARP_FRAME_RATE: 1 a 1000
    pub fps: u32,
    /// DLSS ligado (LARP_UPSCALER=dlss); false desliga o DLSS e a geracao de quadros
    pub dlss: bool,
    /// LARP_UPSCALER_SCALE: "quality" | "balanced" | "performance"
    pub escala: String,
    /// LARP_FRAME_GENERATION com DLSS: "off" | "2x" | "3x" | "4x" (so com DLSS ligado)
    pub frame_gen: String,
    /// Painel de desempenho compacto no canto superior direito
    pub painel: bool,
    pub esconder_mouse: bool,
    pub tela_acordada: bool,
    /// LDR Menu (mod menu com o co-op), compilado do codigo-fonte; desligado por padrao.
    pub ldr_menu: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes::padrao_rian()
    }
}

impl Ajustes {
    /// Como o Rian joga hoje (referencia\Iniciar-Larp.ps1).
    pub fn padrao_rian() -> Self {
        Ajustes {
            console: "series-x".into(),
            controle: "playstation".into(),
            tela: "borderless".into(),
            resolucao: "1440p".into(),
            fps: 100,
            dlss: true,
            escala: "performance".into(),
            frame_gen: "off".into(),
            painel: true,
            esconder_mouse: true,
            tela_acordada: true,
            ldr_menu: false,
        }
    }

    /// O que as variaveis de [port.env] ja fazem (para a tela abrir mostrando o estado real).
    pub fn de_env(env: &BTreeMap<String, String>) -> Self {
        let p = Ajustes::padrao_rian();
        let v = |k: &str| env.get(k).map(|s| s.trim().to_ascii_lowercase());
        Ajustes {
            console: p.console.clone(),
            controle: v("LARP_PROMPTS").filter(|s| ["playstation", "xbox", "keys"].contains(&s.as_str())).unwrap_or(p.controle),
            tela: if v("LARP_DISPLAY_MODE").as_deref() == Some("windowed") { "windowed".into() } else { p.tela },
            resolucao: match v("LARP_RESOLUTION").as_deref() {
                Some("1080p" | "1920x1080") => "1080p".into(),
                Some("4k" | "2160p" | "3840x2160") => "4k".into(),
                _ => p.resolucao,
            },
            fps: v("LARP_FRAME_RATE").and_then(|s| s.parse().ok()).filter(|n| (1..=1000).contains(n)).unwrap_or(p.fps),
            dlss: v("LARP_UPSCALER").as_deref() == Some("dlss"),
            escala: match v("LARP_UPSCALER_SCALE").as_deref() {
                Some("quality" | "0.667" | "0.67") => "quality".into(),
                Some("balanced" | "0.58") => "balanced".into(),
                _ => p.escala,
            },
            frame_gen: v("LARP_FRAME_GENERATION").filter(|s| ["2x", "3x", "4x"].contains(&s.as_str())).unwrap_or(p.frame_gen),
            painel: v("LARP_PERF_OVERLAY").is_some_and(|s| !matches!(s.as_str(), "" | "0" | "off")),
            esconder_mouse: true,
            tela_acordada: true,
            ldr_menu: false,
        }
    }

    /// Variaveis que estes ajustes definem (por cima de [port.env]).
    pub fn variaveis(&self) -> Vec<(&'static str, String)> {
        let mut v = vec![
            ("LARP_PROMPTS", self.controle.clone()),
            ("LARP_DISPLAY_MODE", self.tela.clone()),
            ("LARP_BORDERLESS_EXACT", if self.tela == "borderless" { "1" } else { "0" }.into()),
            // Series S sai sempre em 1080p; a resolucao escolhida so vale no Series X.
            ("LARP_RESOLUTION", if self.console == "series-s" { "1080p".into() } else { self.resolucao.clone() }),
            ("LARP_FRAME_RATE", self.fps.clamp(1, 1000).to_string()),
        ];
        if self.dlss {
            v.extend([("LARP_UPSCALER", "dlss".into()), ("LARP_UPSCALER_SCALE", self.escala.clone())]);
            if matches!(self.frame_gen.as_str(), "2x" | "3x" | "4x") {
                v.extend([("LARP_FRAME_GENERATION", self.frame_gen.clone()), ("LARP_FRAME_GENERATOR", "dlss".into())]);
            } else {
                v.push(("LARP_FRAME_GENERATION", "off".into()));
            }
        } else {
            v.extend([("LARP_UPSCALER", "off".into()), ("LARP_FRAME_GENERATION", "off".into())]);
        }
        if self.painel {
            v.extend([("LARP_PERF_OVERLAY", "1".into()), ("LARP_PERF_COMPACT", "1".into()), ("LARP_PANEL_CORNER", "top-right".into())]);
        } else {
            v.push(("LARP_PERF_OVERLAY", "0".into()));
        }
        v
    }
}

impl Port {
    /// Port do larp (usa as variaveis LARP_*): so nele valem controle, tela, resolucao, fps, DLSS e painel.
    pub fn usa_larp(&self) -> bool {
        self.env.keys().any(|k| k.starts_with("LARP_"))
    }
    pub fn ajustes_efetivos(&self) -> Ajustes {
        self.ajustes.clone().unwrap_or_else(|| Ajustes::de_env(&self.env))
    }
}

/// Troca o campo `jogo` do launcher.toml, mantendo comentarios e o resto do arquivo.
pub fn gravar_jogo(raiz: &Raiz, caminho: &str) -> Result<(), String> {
    use toml_edit::{DocumentMut, value};
    let arq = raiz.config();
    let txt = fs::read_to_string(&arq).map_err(|e| format!("{}: {e}", arq.display()))?;
    let mut doc: DocumentMut = txt.parse().map_err(|e| format!("{}: {e}", arq.display()))?;
    doc["jogo"] = value(caminho);
    fs::write(&arq, doc.to_string()).map_err(|e| format!("Não consegui gravar {}: {e}", arq.display()))
}

/// Grava [port.ajustes] do port `id` no launcher.toml, mantendo comentarios e o resto do arquivo.
pub fn gravar_ajustes(raiz: &Raiz, id: &str, a: &Ajustes) -> Result<(), String> {
    use toml_edit::{DocumentMut, Item, Table, value};
    let arq = raiz.config();
    let txt = fs::read_to_string(&arq).map_err(|e| format!("{}: {e}", arq.display()))?;
    let mut doc: DocumentMut = txt.parse().map_err(|e| format!("{}: {e}", arq.display()))?;
    let ports = doc.get_mut("port").and_then(Item::as_array_of_tables_mut).ok_or("launcher.toml sem [[port]]")?;
    let t = ports
        .iter_mut()
        .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(id))
        .ok_or(format!("port {id} nao esta no launcher.toml"))?;
    let mut aj = Table::new();
    aj["console"] = value(a.console.as_str());
    aj["controle"] = value(a.controle.as_str());
    aj["tela"] = value(a.tela.as_str());
    aj["resolucao"] = value(a.resolucao.as_str());
    aj["fps"] = value(a.fps.clamp(1, 1000) as i64);
    aj["dlss"] = value(a.dlss);
    aj["escala"] = value(a.escala.as_str());
    aj["frame_gen"] = value(a.frame_gen.as_str());
    aj["painel"] = value(a.painel);
    aj["esconder_mouse"] = value(a.esconder_mouse);
    aj["tela_acordada"] = value(a.tela_acordada);
    aj["ldr_menu"] = value(a.ldr_menu);
    t.insert("ajustes", Item::Table(aj));
    let novo = doc.to_string();
    toml::from_str::<Config>(&novo).map_err(|e| format!("ajustes nao gravados (config ficaria invalida): {e}"))?;
    fs::write(&arq, novo).map_err(|e| format!("{}: {e}", arq.display()))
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
    fn ajustes_gravam_e_voltam() {
        let d = std::env::temp_dir().join(format!("rxl-aj-{}", std::process::id()));
        std::fs::create_dir_all(d.join("config")).unwrap();
        std::fs::write(d.join(r"config\launcher.toml"), super::MODELO).unwrap();
        let r = Raiz(d.clone());
        let cfg = super::carregar(&r).unwrap();
        let larp = cfg.port("larp").unwrap();
        // sem [port.ajustes], a tela mostra o que o env ja faz: o padrao do Rian
        assert_eq!(larp.ajustes_efetivos(), super::Ajustes::padrao_rian());
        let mut a = super::Ajustes::padrao_rian();
        a.controle = "xbox".into();
        a.fps = 144;
        a.dlss = false;
        a.tela = "windowed".into();
        super::gravar_ajustes(&r, "larp", &a).unwrap();
        let txt = std::fs::read_to_string(d.join(r"config\launcher.toml")).unwrap();
        assert!(txt.contains("# Configuracao do launcher Runtime Xbox."), "comentarios mantidos");
        let cfg = super::carregar(&r).unwrap();
        assert_eq!(cfg.port("larp").unwrap().ajustes.as_ref(), Some(&a));
        assert!(cfg.port("larp-amd").unwrap().ajustes.is_none());
        let v: std::collections::BTreeMap<_, _> = a.variaveis().into_iter().collect();
        assert_eq!(v["LARP_PROMPTS"], "xbox");
        assert_eq!(v["LARP_FRAME_RATE"], "144");
        assert_eq!(v["LARP_UPSCALER"], "off");
        assert_eq!(v["LARP_FRAME_GENERATION"], "off");
        // DLSS e frame gen separados; Series S fixa a saida em 1080p
        let mut b = super::Ajustes::padrao_rian();
        b.escala = "quality".into();
        b.frame_gen = "3x".into();
        b.console = "series-s".into();
        b.resolucao = "4k".into();
        let w: std::collections::BTreeMap<_, _> = b.variaveis().into_iter().collect();
        assert_eq!(w["LARP_UPSCALER_SCALE"], "quality");
        assert_eq!(w["LARP_FRAME_GENERATION"], "3x");
        assert_eq!(w["LARP_FRAME_GENERATOR"], "dlss");
        assert_eq!(w["LARP_RESOLUTION"], "1080p");
        b.frame_gen = "off".into();
        let w: std::collections::BTreeMap<_, _> = b.variaveis().into_iter().collect();
        assert_eq!(w["LARP_FRAME_GENERATION"], "off");
        assert!(!w.contains_key("LARP_FRAME_GENERATOR"));
        assert_eq!(v["LARP_DISPLAY_MODE"], "windowed");
        assert_eq!(v["LARP_BORDERLESS_EXACT"], "0");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn caminho_com_bom() {
        assert_eq!(super::limpar_caminho("\u{feff}C:\\Jogo\\a.exe\r\n"), r"C:\Jogo\a.exe");
        assert_eq!(super::limpar_caminho("\u{202a}\"C:\\x y\\a.exe\""), r"C:\x y\a.exe");
    }
}

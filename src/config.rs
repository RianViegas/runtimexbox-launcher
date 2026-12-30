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
    /// Jogar remoto: IP ou nome do PC anfitriao (o que roda o jogo e o Sunshine).
    #[serde(default)]
    pub remoto_host: String,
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
    /// Tela "Configuracoes do jogo" ([port.ajustes]). Ausente: importa [port.env] na primeira abertura.
    #[serde(default)]
    pub ajustes: Option<Ajustes>,
}

/// Como o jogo abre (tela "Configuracoes do jogo"), salvo por port em [port.ajustes].
/// Os valores sao os que o larp aceita (conferidos no codigo-fonte dele).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Ajustes {
    pub perfil_pc: PerfilPc,
    /// Aquecimento extra de shaders/variantes antes de liberar o menu, sem sair do jogo.
    pub precarregar: bool,
    /// Zero deixa o larp escolher conforme CPU/RAM; numeros explicitos sao limitados a CPU local.
    pub threads_precarga: u32,
    /// Limite de blobs retidos na RAM (nao e um limite de VRAM).
    pub blobs_memoria_mb: u32,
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
    /// LARP_RT: ray tracing por hardware (true) ou desligado (off: o jogo traça raios num TLAS vazio)
    pub rt: bool,
    /// Painel de desempenho compacto no canto superior direito
    pub painel: bool,
    pub esconder_mouse: bool,
    pub tela_acordada: bool,
    /// LDR Menu (mod menu com o co-op), compilado do codigo-fonte; desligado por padrao.
    pub ldr_menu: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        // Configs antigas sem estes campos conservam a escala anterior e os workers automaticos.
        Self { perfil_pc: PerfilPc::Personalizado, threads_precarga: 0, escala: "performance".into(), ..Ajustes::padrao_rian() }
    }
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PerfilPc {
    Rian,
    Henrik,
    #[default]
    Personalizado,
}

impl PerfilPc {
    pub fn nome(self) -> &'static str {
        match self {
            Self::Rian => "PC Rian",
            Self::Henrik => "PC Henrik",
            Self::Personalizado => "Personalizado",
        }
    }
    pub fn valor(self) -> &'static str {
        match self {
            Self::Rian => "rian",
            Self::Henrik => "henrik",
            Self::Personalizado => "personalizado",
        }
    }
}

/// Sem efeitos colaterais: a 3050 tem prioridade mesmo com uma leitura imprecisa de VRAM.
pub fn perfil_da_gpu(nome: &str, vram_mb: Option<u64>) -> PerfilPc {
    let nome = nome.to_ascii_lowercase();
    if nome.contains("rtx 3050") {
        PerfilPc::Henrik
    } else if nome.contains("rtx 5060") || vram_mb.is_some_and(|mb| mb >= 12 * 1024) {
        PerfilPc::Rian
    } else {
        PerfilPc::Personalizado
    }
}

/// Registro local, somente leitura. QWORD evita o estouro de AdapterRAM acima de 4 GB.
/// Placas de video registradas no Windows: (nome, VRAM em MB).
fn adaptadores() -> Vec<(String, Option<u64>)> {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_QWORD, RRF_RT_REG_SZ, RegGetValueW};
    let largo = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let mut v = Vec::new();
    for i in 0..100 {
        let chave = largo(&format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"));
        let mut nome = [0u16; 512];
        let mut tamanho = std::mem::size_of_val(&nome) as u32;
        let ok = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                chave.as_ptr(),
                largo("DriverDesc").as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                nome.as_mut_ptr().cast(),
                &mut tamanho,
            )
        };
        if ok != 0 {
            continue;
        }
        let nome = String::from_utf16_lossy(&nome[..nome.iter().position(|c| *c == 0).unwrap_or(nome.len())]);
        let mut memoria = None;
        for (campo, tipo) in [("HardwareInformation.qwMemorySize", RRF_RT_REG_QWORD), ("HardwareInformation.MemorySize", RRF_RT_REG_DWORD)] {
            let mut bytes = 0u64;
            let mut tamanho = std::mem::size_of_val(&bytes) as u32;
            if unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    chave.as_ptr(),
                    largo(campo).as_ptr(),
                    tipo,
                    std::ptr::null_mut(),
                    (&mut bytes as *mut u64).cast(),
                    &mut tamanho,
                )
            } == 0
            {
                memoria = Some(bytes >> 20);
                break;
            }
        }
        v.push((nome, memoria));
    }
    v
}

fn detectar_perfil() -> PerfilPc {
    let mut melhor = (0u64, PerfilPc::Personalizado);
    for (nome, memoria) in adaptadores() {
        let perfil = perfil_da_gpu(&nome, memoria);
        // Havendo varios adaptadores registrados, prefere o reconhecido com maior VRAM.
        let peso = memoria.unwrap_or(match perfil {
            PerfilPc::Rian => 16 * 1024,
            PerfilPc::Henrik => 8 * 1024,
            _ => 0,
        });
        if perfil != PerfilPc::Personalizado && peso >= melhor.0 {
            melhor = (peso, perfil);
        }
    }
    melhor.1
}

/// Leitura única para a interface; em PCs híbridos é uma estimativa, não a GPU ativa do jogo.
pub fn gpu_detectada() -> crate::validacao::Gpu {
    adaptadores().into_iter().max_by_key(|(_, m)| m.unwrap_or(0))
        .map(|(nome, vram_mb)| crate::validacao::Gpu { nome, vram_mb }).unwrap_or_default()
}

/// Fabricante da placa com mais VRAM, no nome que o PortWatch usa ("NVIDIA", "AMD", "Intel").
pub fn fabricante_gpu() -> Option<&'static str> {
    // Capturas de teste (RXL_DEMO) podem simular outra GPU: RXL_GPU=NVIDIA|AMD|Intel.
    if std::env::var_os("RXL_DEMO").is_some() {
        if let Ok(g) = std::env::var("RXL_GPU") {
            return ["NVIDIA", "AMD", "Intel"].into_iter().find(|x| x.eq_ignore_ascii_case(&g));
        }
    }
    let l: Vec<_> = adaptadores().into_iter().filter_map(|(n, m)| fabricante_do_nome(&n).map(|f| (f, m.unwrap_or(0)))).collect();
    l.into_iter().max_by_key(|x| x.1).map(|x| x.0)
}

fn fabricante_do_nome(nome: &str) -> Option<&'static str> {
    let n = nome.to_ascii_lowercase();
    if n.contains("nvidia") || n.contains("geforce") || n.contains("rtx") {
        Some("NVIDIA")
    } else if n.contains("radeon") || n.contains("amd") {
        Some("AMD")
    } else if n.contains("intel") && n.contains("arc") {
        Some("Intel")
    } else {
        None
    }
}

impl Ajustes {
    /// Perfil do Rian: 1440p, DLSS qualidade, frame gen 2x e ray tracing.
    pub fn padrao_rian() -> Self {
        Ajustes {
            perfil_pc: PerfilPc::Rian,
            precarregar: true,
            threads_precarga: 8,
            blobs_memoria_mb: 1024,
            console: "series-x".into(),
            controle: "playstation".into(),
            tela: "borderless".into(),
            resolucao: "1440p".into(),
            fps: 100,
            dlss: true,
            escala: "quality".into(),
            frame_gen: "2x".into(),
            rt: true,
            painel: true,
            esconder_mouse: true,
            tela_acordada: true,
            ldr_menu: false,
        }
    }

    pub fn aplicar_perfil(&mut self, perfil: PerfilPc) {
        if perfil == PerfilPc::Personalizado {
            self.perfil_pc = perfil;
            return;
        }
        // Preferencias de controle, mouse, tela e co-op continuam sendo do usuario.
        self.perfil_pc = perfil;
        self.console = if perfil == PerfilPc::Henrik { "series-s" } else { "series-x" }.into();
        self.resolucao = if perfil == PerfilPc::Henrik { "1080p" } else if self.resolucao == "4k" { "4k" } else { "1440p" }.into();
        self.fps = if perfil == PerfilPc::Henrik { 60 } else { 100 };
        self.dlss = true;
        self.escala = if perfil == PerfilPc::Henrik { "performance" } else { "quality" }.into();
        // frame gen 2x nos dois; ray tracing so no PC do Rian (a 3050 nao aguenta)
        self.frame_gen = "2x".into();
        self.rt = perfil != PerfilPc::Henrik;
        self.precarregar = true;
        // os dois PCs tem 32 GB de RAM; R5 5500 (12 threads) e Xeon (28) aguentam 8 na precarga
        self.threads_precarga = 8;
        self.blobs_memoria_mb = 1024;
    }

    /// Chamar depois de uma edicao manual, nunca depois do seletor de presets.
    pub fn marcar_personalizado_se_mudou(&mut self, antes: &Self) {
        if self != antes {
            self.perfil_pc = PerfilPc::Personalizado;
        }
    }

    /// O que as variaveis de [port.env] ja fazem (para a tela abrir mostrando o estado real).
    pub fn de_env(env: &BTreeMap<String, String>) -> Self {
        let p = Ajustes::default();
        let v = |k: &str| env.get(k).map(|s| s.trim().to_ascii_lowercase());
        Ajustes {
            perfil_pc: PerfilPc::Personalizado,
            precarregar: v("LARP_QUAD_PREWARM").or_else(|| v("LARP_PRELOAD")).map(|s| matches!(s.as_str(), "1" | "on" | "true" | "yes")).unwrap_or(true),
            threads_precarga: v("LARP_PRELOAD_THREADS").or_else(|| v("LARP_PRELOAD_CPU")).and_then(|s| s.parse().ok()).unwrap_or(0),
            blobs_memoria_mb: v("LARP_PIPELINE_BLOBS_MEMORY_MB").and_then(|s| s.parse().ok()).unwrap_or(1024),
            console: p.console.clone(),
            controle: v("LARP_PROMPTS").filter(|s| ["playstation", "xbox", "keys"].contains(&s.as_str())).unwrap_or(p.controle),
            tela: if v("LARP_DISPLAY_MODE").as_deref() == Some("windowed") { "windowed".into() } else { p.tela },
            resolucao: match v("LARP_RESOLUTION").as_deref() {
                Some("1080p" | "1920x1080") => "1080p".into(),
                Some("1440p" | "2560x1440") => "1440p".into(),
                Some("4k" | "2160p" | "3840x2160") => "4k".into(),
                _ => p.resolucao,
            },
            fps: v("LARP_FRAME_RATE").and_then(|s| s.parse().ok()).filter(|n| (1..=1000).contains(n)).unwrap_or(p.fps),
            dlss: v("LARP_UPSCALER").as_deref() == Some("dlss"),
            escala: match v("LARP_UPSCALER_SCALE").as_deref() {
                Some("quality" | "0.667" | "0.67") => "quality".into(),
                Some("balanced" | "0.58") => "balanced".into(),
                Some("performance" | "0.5") => "performance".into(),
                _ => p.escala,
            },
            frame_gen: v("LARP_FRAME_GENERATION").filter(|s| ["2x", "3x", "4x"].contains(&s.as_str())).unwrap_or(p.frame_gen),
            rt: v("LARP_RT").as_deref() != Some("off"),
            painel: v("LARP_PERF_OVERLAY").is_some_and(|s| !matches!(s.as_str(), "" | "0" | "off")),
            esconder_mouse: true,
            tela_acordada: true,
            ldr_menu: false,
        }
    }

    /// Variaveis que estes ajustes definem (por cima de [port.env]).
    pub fn variaveis(&self) -> Vec<(&'static str, String)> {
        let cpu = std::thread::available_parallelism().map_or(4, |n| n.get() as u32);
        let mut v = vec![
            // PRELOAD=1 encerra o processo. A abertura normal ja aquece os shaders/pipelines
            // conhecidos e segura o menu; QUAD_PREWARM acrescenta variantes ainda nao usadas.
            ("LARP_PRELOAD", "0".into()),
            ("LARP_QUAD_PREWARM", if self.precarregar { "1" } else { "0" }.into()),
            ("LARP_PIPELINE_BLOBS", "1".into()),
            ("LARP_WARM_MANIFEST", "1".into()),
            ("LARP_PRELOAD_THREADS", if self.threads_precarga == 0 { "auto".into() } else { self.threads_precarga.clamp(1, 32).min(cpu).to_string() }),
            ("LARP_PIPELINE_BLOBS_MEMORY_MB", self.blobs_memoria_mb.min(4096).to_string()),
            ("LARP_PROMPTS", self.controle.clone()),
            ("LARP_DISPLAY_MODE", self.tela.clone()),
            ("LARP_BORDERLESS_EXACT", if self.tela == "borderless" { "1" } else { "0" }.into()),
            // Series S sai sempre em 1080p; a resolucao escolhida so vale no Series X.
            // Tamanho por extenso (2560x1440): o vodka so aceita assim; o larp aceita os dois.
            ("LARP_RESOLUTION", tamanho_saida(if self.console == "series-s" { "1080p" } else { &self.resolucao }).into()),
            ("LARP_FRAME_RATE", self.fps.clamp(1, 1000).to_string()),
            ("LARP_RT", if self.rt { "hardware" } else { "off" }.into()),
        ];
        if self.dlss {
            // Escala em numero: o vodka recusa "quality" e caia no padrao 0.5.
            v.extend([("LARP_UPSCALER", "dlss".into()), ("LARP_UPSCALER_SCALE", escala_numero(&self.escala).into())]);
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
        // MiniXS compartilha caminhos LARP_*, mas usa outra CLI e nao oferece estes ajustes.
        self.args.first().is_some_and(|a| a == "run") && self.env.keys().any(|k| k.starts_with("LARP_"))
    }
    pub fn ajustes_efetivos(&self) -> Ajustes {
        self.ajustes.clone().unwrap_or_else(|| {
            let mut a = Ajustes::de_env(&self.env);
            if let Some(console) = self.args.windows(2).find(|x| x[0] == "--console") {
                a.console = console[1].clone();
            }
            a
        })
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
    let cfg: Config = toml::from_str(&txt).map_err(|_| "Configuração inválida; ajustes não foram salvos.")?;
    let port = cfg.port(id).ok_or("Port não encontrado na configuração.")?;
    let conflitos: Vec<_> = crate::validacao::verificar(a, port.usa_larp(), &Default::default(), true)
        .into_iter().filter(|v| v.impede).map(|v| v.mensagem).collect();
    if !conflitos.is_empty() { return Err(conflitos.join(" ")); }
    let mut doc: DocumentMut = txt.parse().map_err(|e| format!("{}: {e}", arq.display()))?;
    let ports = doc.get_mut("port").and_then(Item::as_array_of_tables_mut).ok_or("launcher.toml sem [[port]]")?;
    let t = ports.iter_mut().find(|t| t.get("id").and_then(|v| v.as_str()) == Some(id)).ok_or(format!("port {id} nao esta no launcher.toml"))?;
    let mut aj = Table::new();
    aj["perfil_pc"] = value(a.perfil_pc.valor());
    aj["precarregar"] = value(a.precarregar);
    aj["threads_precarga"] = value(a.threads_precarga as i64);
    aj["blobs_memoria_mb"] = value(a.blobs_memoria_mb as i64);
    aj["console"] = value(a.console.as_str());
    aj["controle"] = value(a.controle.as_str());
    aj["tela"] = value(a.tela.as_str());
    aj["resolucao"] = value(a.resolucao.as_str());
    aj["fps"] = value(a.fps.clamp(1, 1000) as i64);
    aj["dlss"] = value(a.dlss);
    aj["escala"] = value(a.escala.as_str());
    aj["frame_gen"] = value(a.frame_gen.as_str());
    aj["rt"] = value(a.rt);
    aj["painel"] = value(a.painel);
    aj["esconder_mouse"] = value(a.esconder_mouse);
    aj["tela_acordada"] = value(a.tela_acordada);
    aj["ldr_menu"] = value(a.ldr_menu);
    t.insert("ajustes", Item::Table(aj));
    let novo = doc.to_string();
    toml::from_str::<Config>(&novo).map_err(|e| format!("ajustes nao gravados (config ficaria invalida): {e}"))?;
    fs::write(&arq, novo).map_err(|e| format!("{}: {e}", arq.display()))
}

/// Marca `principal = true` so no port `id` e tira a marca dos outros, mantendo o resto do arquivo.
pub fn gravar_principal(raiz: &Raiz, id: &str) -> Result<(), String> {
    use toml_edit::{DocumentMut, Item, value};
    let arq = raiz.config();
    let txt = fs::read_to_string(&arq).map_err(|e| format!("{}: {e}", arq.display()))?;
    let mut doc: DocumentMut = txt.parse().map_err(|e| format!("{}: {e}", arq.display()))?;
    let ports = doc.get_mut("port").and_then(Item::as_array_of_tables_mut).ok_or("launcher.toml sem [[port]]")?;
    let mut achou = false;
    for t in ports.iter_mut() {
        if t.get("id").and_then(|v| v.as_str()) == Some(id) {
            t["principal"] = value(true);
            achou = true;
        } else {
            t.remove("principal");
        }
    }
    if !achou {
        return Err(format!("port {id} nao esta no launcher.toml"));
    }
    let novo = doc.to_string();
    toml::from_str::<Config>(&novo).map_err(|e| format!("config ficaria invalida: {e}"))?;
    fs::write(&arq, novo).map_err(|e| format!("{}: {e}", arq.display()))
}

/// "1440p" -> "2560x1440" (valor que larp e vodka aceitam em LARP_RESOLUTION).
pub fn tamanho_saida(r: &str) -> &str {
    match r {
        "1080p" => "1920x1080",
        "4k" => "3840x2160",
        "1440p" => "2560x1440",
        outro => outro,
    }
}

/// "quality" -> "0.667" (valor que larp e vodka aceitam em LARP_UPSCALER_SCALE).
pub fn escala_numero(e: &str) -> &str {
    match e {
        "quality" => "0.667",
        "balanced" => "0.58",
        "performance" => "0.5",
        outro => outro,
    }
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

/// Migracao unica por port. Ajustes antigos explicitos permanecem personalizados.
pub fn inicializar_perfis(raiz: &Raiz, cfg: &mut Config) -> Result<(), String> {
    inicializar_perfis_com(raiz, cfg, detectar_perfil)
}

fn inicializar_perfis_com(raiz: &Raiz, cfg: &mut Config, detectar: impl FnOnce() -> PerfilPc) -> Result<(), String> {
    let txt = fs::read_to_string(raiz.config()).map_err(|e| e.to_string())?;
    let doc: toml_edit::DocumentMut = txt.parse().map_err(|e| format!("config: {e}"))?;
    let perfil = std::cell::LazyCell::new(detectar);
    for port in &mut cfg.ports {
        if !port.usa_larp() {
            continue;
        }
        let ja_gravado = doc.get("port").and_then(|v| v.as_array_of_tables()).is_some_and(|ports| {
            ports.iter().any(|p| p.get("id").and_then(|v| v.as_str()) == Some(&port.id) && p.get("ajustes").and_then(|a| a.get("perfil_pc")).is_some())
        });
        if ja_gravado {
            // Com perfil Rian/Henrik escolhido, os valores do perfil acompanham o launcher
            // (uma edicao manual vira Personalizado e deixa de ser tocada).
            if let Some(mut a) = port.ajustes.clone().filter(|a| a.perfil_pc != PerfilPc::Personalizado) {
                let antes = a.clone();
                a.aplicar_perfil(a.perfil_pc);
                if a != antes {
                    gravar_ajustes(raiz, &port.id, &a)?;
                    port.ajustes = Some(a);
                }
            }
            continue;
        }
        let mut a = port.ajustes_efetivos();
        if port.ajustes.is_none() {
            // Quando a GPU nao e reconhecida, de_env conserva os valores anteriores.
            a.aplicar_perfil(*perfil);
        } else {
            a.perfil_pc = PerfilPc::Personalizado;
        }
        gravar_ajustes(raiz, &port.id, &a)?;
        port.ajustes = Some(a);
    }
    Ok(())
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
    fn precarga_aquece_sem_encerrar_e_desliga_so_o_extra() {
        let mut a = Ajustes::default();
        assert!(a.precarregar);
        for ligado in [true, false] {
            a.precarregar = ligado;
            let v: BTreeMap<_, _> = a.variaveis().into_iter().collect();
            assert_eq!(v["LARP_PRELOAD"], "0", "Jogar nunca entra no modo que encerra");
            assert_eq!(v["LARP_QUAD_PREWARM"], if ligado { "1" } else { "0" });
            assert_eq!(v["LARP_PIPELINE_BLOBS"], "1", "cache normal continua util sem o extra");
            assert_eq!(v["LARP_WARM_MANIFEST"], "1");
            assert_eq!(v["LARP_PRELOAD_THREADS"], "auto");
        }
        let antigo: Ajustes = toml::from_str("fps = 72").unwrap();
        assert!(antigo.precarregar);
        assert_eq!(antigo.fps, 72);
    }

    #[test]
    fn precarga_importa_env_antigo() {
        let mut env = BTreeMap::from([
            ("LARP_PRELOAD".into(), " true ".into()),
            ("LARP_PRELOAD_THREADS".into(), "4".into()),
            ("LARP_PIPELINE_BLOBS_MEMORY_MB".into(), "256".into()),
        ]);
        let a = Ajustes::de_env(&env);
        assert!(a.precarregar);
        assert_eq!(a.threads_precarga, 4);
        assert_eq!(a.blobs_memoria_mb, 256);
        env.insert("LARP_QUAD_PREWARM".into(), "0".into());
        assert!(!Ajustes::de_env(&env).precarregar, "opcao extra explicita prevalece");
        env.remove("LARP_QUAD_PREWARM");
        env.insert("LARP_PRELOAD".into(), "OFF".into());
        assert!(!Ajustes::de_env(&env).precarregar);
    }

    #[test]
    fn presets_e_personalizacao() {
        let mut a = Ajustes { controle: "xbox".into(), ldr_menu: true, ..Ajustes::default() };
        for (perfil, console, resolucao, escala, fps, threads, memoria) in
            [(PerfilPc::Rian, "series-x", "1440p", "quality", 100, 8, 1024), (PerfilPc::Henrik, "series-s", "1080p", "performance", 60, 8, 1024)]
        {
            a.aplicar_perfil(perfil);
            assert_eq!(
                (&*a.console, &*a.resolucao, &*a.escala, a.fps, a.threads_precarga, a.blobs_memoria_mb),
                (console, resolucao, escala, fps, threads, memoria)
            );
            assert!(a.precarregar && a.dlss && a.ldr_menu);
            assert_eq!(a.frame_gen, "2x");
            assert_eq!(a.rt, perfil == PerfilPc::Rian);
            assert_eq!(a.controle, "xbox");
            let v: BTreeMap<_, _> = a.variaveis().into_iter().collect();
            assert_eq!(v["LARP_PIPELINE_BLOBS_MEMORY_MB"], memoria.to_string());
            let cpu = std::thread::available_parallelism().map_or(4, |n| n.get() as u32);
            assert_eq!(v["LARP_PRELOAD_THREADS"], threads.min(cpu).to_string());
            let antes = a.clone();
            a.marcar_personalizado_se_mudou(&antes);
            assert_eq!(a.perfil_pc, perfil);
            a.fps = 72;
            a.marcar_personalizado_se_mudou(&antes);
            assert_eq!(a.perfil_pc, PerfilPc::Personalizado);
            a.aplicar_perfil(PerfilPc::Personalizado);
            assert_eq!(a.fps, 72);
        }
    }

    #[test]
    fn gpu_detecta_sem_exigir_vram_e_respeita_prioridade() {
        for (nome, memoria, esperado) in [
            ("NVIDIA GeForce RTX 3050", None, PerfilPc::Henrik),
            ("nvidia geforce rtx 3050", Some(16384), PerfilPc::Henrik),
            ("NVIDIA GeForce RTX 5060 Ti", None, PerfilPc::Rian),
            ("NVIDIA RTX 5060", Some(8192), PerfilPc::Rian),
            ("Outra GPU", Some(12288), PerfilPc::Rian),
            ("Outra GPU", Some(12287), PerfilPc::Personalizado),
            ("Intel UHD", None, PerfilPc::Personalizado),
            ("", None, PerfilPc::Personalizado),
        ] {
            assert_eq!(perfil_da_gpu(nome, memoria), esperado, "{nome}");
        }
    }

    #[test]
    fn rian_conserva_4k_e_gpu_desconhecida_conserva_env() {
        let env = BTreeMap::from([("LARP_RESOLUTION".into(), "4k".into()), ("LARP_FRAME_RATE".into(), "72".into())]);
        let mut a = Ajustes::de_env(&env);
        let antes = a.clone();
        a.aplicar_perfil(perfil_da_gpu("GPU desconhecida", None));
        assert_eq!(a, antes);
        a.aplicar_perfil(PerfilPc::Rian);
        assert_eq!(a.resolucao, "4k");
        a.aplicar_perfil(PerfilPc::Henrik);
        assert_eq!(a.resolucao, "1080p");
        a.aplicar_perfil(PerfilPc::Rian);
        assert_eq!(a.resolucao, "1440p");
    }

    #[test]
    fn minixs_nao_herda_suporte_por_ter_caminhos_larp() {
        let c: Config = toml::from_str(MODELO).unwrap();
        assert!(c.port("larp").unwrap().usa_larp());
        assert!(c.port("larp-amd").unwrap().usa_larp());
        assert!(!c.port("minixs").unwrap().usa_larp());
        let mut fork = c.port("larp").unwrap().clone();
        fork.id = "meu-fork".into();
        fork.nome = "Fork com outro nome".into();
        assert!(fork.usa_larp());
    }

    #[test]
    fn migracao_unica_preserva_edicoes_e_config_antiga() {
        let dir = std::env::temp_dir().join(format!("rxl-perfis-{}", std::process::id()));
        let raiz = Raiz(dir.clone());
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(raiz.config(), MODELO).unwrap();
        let mut c = carregar(&raiz).unwrap();
        // Um port com ajustes antigos nao perde escolhas manuais ao migrar.
        let mut antigo = Ajustes::default();
        antigo.fps = 73;
        antigo.resolucao = "4k".into();
        c.ports[1].ajustes = Some(antigo.clone());
        inicializar_perfis_com(&raiz, &mut c, || PerfilPc::Henrik).unwrap();
        assert_eq!(c.ports[0].ajustes_efetivos().perfil_pc, PerfilPc::Henrik);
        assert_eq!(c.ports[1].ajustes_efetivos(), antigo);
        assert!(c.ports[2].ajustes.is_none());
        let mut c = carregar(&raiz).unwrap();
        let salvo = c.ports[0].ajustes_efetivos();
        inicializar_perfis_com(&raiz, &mut c, || panic!("nao detectar de novo")).unwrap();
        assert_eq!(c.ports[0].ajustes_efetivos(), salvo);
        assert!(fs::read_to_string(raiz.config()).unwrap().contains("# Configuracao do launcher"));
        fs::remove_dir_all(dir).unwrap();
    }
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
        assert_eq!(l.expandir("{jogo_dir}", &r, Some(Path::new(r"D:\G\game.exe"))), r"D:\G");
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
        assert_eq!(larp.ajustes_efetivos().escala, "performance");
        assert_eq!(larp.ajustes_efetivos().perfil_pc, PerfilPc::Personalizado);
        let mut a = super::Ajustes::padrao_rian();
        a.controle = "xbox".into();
        a.fps = 144;
        a.dlss = false;
        a.frame_gen = "off".into();
        a.tela = "windowed".into();
        super::gravar_ajustes(&r, "larp", &a).unwrap();
        let txt = std::fs::read_to_string(d.join(r"config\launcher.toml")).unwrap();
        assert!(txt.contains("# Configuracao do launcher Runtime Xbox."), "comentarios mantidos");
        let cfg = super::carregar(&r).unwrap();
        assert_eq!(cfg.port("larp").unwrap().ajustes.as_ref(), Some(&a));
        let mut invalido = a.clone();
        invalido.frame_gen = "2x".into();
        assert!(super::gravar_ajustes(&r, "larp", &invalido).is_err());
        assert_eq!(std::fs::read_to_string(r.config()).unwrap(), txt, "falha não altera o arquivo");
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
        assert_eq!(w["LARP_UPSCALER_SCALE"], "0.667");
        assert_eq!(w["LARP_FRAME_GENERATION"], "3x");
        assert_eq!(w["LARP_FRAME_GENERATOR"], "dlss");
        assert_eq!(w["LARP_RESOLUTION"], "1920x1080");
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

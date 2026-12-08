//! Copia do jogo entre PCs com o Syncthing: instalar (winget ou release oficial com sha256 conferido),
//! iniciar com o Windows, compartilhar/receber a pasta e ler o progresso pela API REST local.
//! A chave da API sai do config.xml do Syncthing e nunca vai para log nem para mensagem.
use crate::config::Raiz;
use crate::{runtime, util};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const VERSAO: &str = "2.2.0";
pub const PASTA_ID: &str = "gta6-jogo";
pub const PASTA_ROTULO: &str = "GTA6 jogo";
const TAREFA: &str = "RuntimeXbox-Syncthing";
const RELEASE: &str = "https://github.com/syncthing/syncthing/releases/download";

fn zip_nome() -> String {
    format!("syncthing-windows-amd64-v{VERSAO}.zip")
}

fn local_appdata() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| util::home().join(r"AppData\Local"))
}

/// syncthing.exe: o baixado pelo launcher, o do winget ou o do PATH.
pub fn exe(raiz: &Raiz) -> Option<PathBuf> {
    let mut candidatos = Vec::new();
    let nosso = raiz.0.join(r"ferramentas\syncthing");
    if let Ok(rd) = fs::read_dir(&nosso) {
        candidatos.extend(rd.flatten().map(|e| e.path().join("syncthing.exe")));
    }
    let pacotes = local_appdata().join(r"Microsoft\WinGet\Packages");
    if let Ok(rd) = fs::read_dir(&pacotes) {
        for e in rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("Syncthing.Syncthing_")) {
            if let Ok(sub) = fs::read_dir(e.path()) {
                candidatos.extend(sub.flatten().map(|s| s.path().join("syncthing.exe")));
            }
        }
    }
    candidatos.push(local_appdata().join(r"Microsoft\WinGet\Links\syncthing.exe"));
    if let Some(c) = candidatos.into_iter().find(|c| c.is_file()) {
        return Some(c);
    }
    let s = util::rodar(util::cmd("where").arg("syncthing"));
    s.ok.then(|| s.texto.lines().next().map(|l| PathBuf::from(l.trim()))).flatten().filter(|p| p.is_file())
}

pub fn versao(exe: &Path) -> String {
    let s = util::rodar(util::cmd(exe).arg("--version"));
    s.texto.split_whitespace().nth(1).unwrap_or("?").to_string()
}

/// Instala se faltar: winget primeiro; sem winget, o release oficial com hash conferido.
pub fn instalar(raiz: &Raiz) -> Result<(PathBuf, String), String> {
    if let Some(e) = exe(raiz) {
        return Ok((e.clone(), format!("Syncthing {} ja instalado", versao(&e))));
    }
    if util::rodar(util::cmd("winget").arg("--version")).ok {
        util::log("syncthing: instalando pelo winget (Syncthing.Syncthing)");
        let s = util::rodar(util::cmd("winget").args([
            "install", "--id", "Syncthing.Syncthing", "-e", "--silent",
            "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity",
        ]));
        if let Some(e) = exe(raiz) {
            return Ok((e.clone(), format!("Syncthing {} instalado pelo winget", versao(&e))));
        }
        util::log(format!("syncthing: winget nao instalou ({}); indo ao release oficial", s.texto.lines().last().unwrap_or("").trim()));
    }
    baixar_oficial(raiz)
}

/// Baixa o zip fixado do release oficial (github.com/syncthing/syncthing) e confere o sha256
/// contra o sha256sum.txt.asc do mesmo release antes de extrair.
pub fn baixar_oficial(raiz: &Raiz) -> Result<(PathBuf, String), String> {
    let dir = raiz.dados().join(r"runtime\syncthing");
    let zip = dir.join(zip_nome());
    let somas = dir.join(format!("sha256sum-v{VERSAO}.txt.asc"));
    util::log(format!("syncthing: baixando {} do release oficial v{VERSAO}", zip_nome()));
    runtime::baixar(&format!("{RELEASE}/v{VERSAO}/sha256sum.txt.asc"), &somas)?;
    let lista = fs::read_to_string(&somas).map_err(|e| e.to_string())?;
    let esperado = esperado_de(&lista, &zip_nome()).ok_or("sha256sum.txt.asc nao lista o zip de Windows")?;
    runtime::baixar(&format!("{RELEASE}/v{VERSAO}/{}", zip_nome()), &zip)?;
    let obtido = sha256(&zip)?;
    if obtido != esperado {
        let _ = fs::rename(&zip, zip.with_extension("zip.rejeitado"));
        return Err(format!("sha256 NAO confere (esperado {esperado}, veio {obtido}); arquivo recusado"));
    }
    let destino = raiz.0.join(r"ferramentas\syncthing");
    runtime::extrair_zip(&zip, &destino, |n| n.ends_with("syncthing.exe") || n.contains("LICENSE"))?;
    let e = exe(raiz).ok_or("zip extraido sem syncthing.exe")?;
    let msg = format!("Syncthing v{VERSAO} oficial baixado; sha256 {} confere com o sha256sum.txt.asc do release", &obtido[..16]);
    util::log(format!("syncthing: {msg}"));
    Ok((e, msg))
}

fn esperado_de(lista: &str, nome: &str) -> Option<String> {
    lista.lines().find_map(|l| {
        let mut p = l.split_whitespace();
        let (h, n) = (p.next()?, p.next()?);
        (n.trim_start_matches('*') == nome && h.len() == 64).then(|| h.to_ascii_lowercase())
    })
}

fn sha256(p: &Path) -> Result<String, String> {
    let mut f = fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Inicia com o Windows: usa a tarefa RuntimeXbox-Syncthing se existir; senao, chave Run do usuario.
pub fn iniciar_com_windows(exe: &Path) -> Result<String, String> {
    if util::rodar(util::cmd("schtasks").args(["/query", "/tn", TAREFA])).ok {
        return Ok(format!("inicia com o Windows pela tarefa {TAREFA}"));
    }
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let chave = w(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let nome = w(TAREFA);
    let valor = w(&format!("\"{}\" serve --no-browser --no-console", exe.display()));
    let r = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, chave.as_ptr(), nome.as_ptr(), REG_SZ, valor.as_ptr().cast(), (valor.len() * 2) as u32)
    };
    if r == 0 { Ok("inicia com o Windows (HKCU\\...\\Run)".into()) } else { Err(format!("nao consegui registrar o inicio automatico (erro {r})")) }
}

/// Sobe o Syncthing em segundo plano (sem janela, sem navegador) e espera a API responder.
pub fn garantir_rodando(exe: &Path) -> Result<(), String> {
    if saudavel() {
        return Ok(());
    }
    use std::os::windows::process::CommandExt;
    std::process::Command::new(exe)
        .args(["serve", "--no-browser", "--no-console"])
        .creation_flags(0x0800_0000 | 0x0000_0008) // CREATE_NO_WINDOW | DETACHED_PROCESS
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("iniciar syncthing: {e}"))?;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(800));
        if saudavel() {
            return Ok(());
        }
    }
    Err("o Syncthing nao respondeu em 60 s".into())
}

/// Ao abrir o launcher: se a pasta do jogo ja esta configurada no Syncthing e ele caiu, sobe de novo.
pub fn religar_se_configurado(raiz: &Raiz) {
    let cfg = fs::read_to_string(local_appdata().join(r"Syncthing\config.xml")).unwrap_or_default();
    if !cfg.contains(&format!("id=\"{PASTA_ID}\"")) || saudavel() {
        return;
    }
    if let Some(e) = exe(raiz) {
        match garantir_rodando(&e) {
            Ok(()) => util::log("syncthing: estava parado; iniciado em segundo plano"),
            Err(x) => util::log(format!("syncthing: {x}")),
        }
    }
}

fn endereco() -> String {
    ler_config().map(|(a, _)| a).unwrap_or_else(|| "127.0.0.1:8384".into())
}

pub fn saudavel() -> bool {
    ureq::get(&format!("http://{}/rest/noauth/health", endereco()))
        .config()
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .call()
        .is_ok()
}

/// (endereco, chave) do config.xml do Syncthing.
fn ler_config() -> Option<(String, String)> {
    let x = fs::read_to_string(local_appdata().join(r"Syncthing\config.xml")).ok()?;
    let gui = &x[x.find("<gui")?..];
    let gui = &gui[..gui.find("</gui>")?];
    let tag = |t: &str| -> Option<String> {
        let a = gui.find(&format!("<{t}>"))? + t.len() + 2;
        let b = gui[a..].find(&format!("</{t}>"))? + a;
        Some(gui[a..b].trim().to_string())
    };
    let end = tag("address")?;
    let end = end.replace("0.0.0.0", "127.0.0.1");
    Some((end, tag("apikey")?))
}

pub struct Api {
    base: String,
    chave: String,
}

impl Api {
    pub fn abrir() -> Result<Api, String> {
        let (end, chave) = ler_config().ok_or("config.xml do Syncthing sem endereco ou chave")?;
        Ok(Api { base: format!("http://{end}"), chave })
    }

    fn pedir(&self, metodo: &str, caminho: &str, corpo: Option<&Value>) -> Result<Value, String> {
        let url = format!("{}{caminho}", self.base);
        let agente = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().new_agent();
        let erro = |e: ureq::Error| format!("{metodo} {caminho}: {e}");
        let resp = match (metodo, corpo) {
            ("GET", _) => agente.get(&url).header("X-API-Key", &self.chave).call().map_err(erro)?,
            ("PUT", Some(c)) => agente.put(&url).header("X-API-Key", &self.chave).header("Content-Type", "application/json").send(c.to_string()).map_err(erro)?,
            ("PATCH", Some(c)) => agente.patch(&url).header("X-API-Key", &self.chave).header("Content-Type", "application/json").send(c.to_string()).map_err(erro)?,
            ("POST", Some(c)) => agente.post(&url).header("X-API-Key", &self.chave).header("Content-Type", "application/json").send(c.to_string()).map_err(erro)?,
            _ => return Err(format!("metodo {metodo}")),
        };
        let mut s = String::new();
        resp.into_body().into_reader().read_to_string(&mut s).map_err(|e| e.to_string())?;
        if s.trim().is_empty() { Ok(Value::Null) } else { serde_json::from_str(&s).map_err(|e| e.to_string()) }
    }

    pub fn get(&self, c: &str) -> Result<Value, String> {
        self.pedir("GET", c, None)
    }

    pub fn meu_id(&self) -> Result<String, String> {
        Ok(self.get("/rest/system/status")?["myID"].as_str().unwrap_or_default().to_string())
    }

    pub fn pasta(&self) -> Option<Value> {
        self.get(&format!("/rest/config/folders/{PASTA_ID}")).ok().filter(|v| v.is_object())
    }

    /// Cria ou corrige a pasta do jogo (tipo e caminho), mantendo os dispositivos que ja tinha.
    pub fn garantir_pasta(&self, caminho: &Path, tipo: &str, extra: Option<&str>) -> Result<(), String> {
        let meu = self.meu_id()?;
        let mut f = match self.pasta() {
            Some(f) => f,
            None => self.get("/rest/config/defaults/folder")?,
        };
        f["id"] = json!(PASTA_ID);
        f["label"] = json!(PASTA_ROTULO);
        f["path"] = json!(caminho.display().to_string());
        f["type"] = json!(tipo);
        if tipo == "receiveonly" {
            f["minDiskFree"] = json!({"value": 2, "unit": "GB"});
        }
        let mut devs: Vec<String> = f["devices"]
            .as_array()
            .map(|a| a.iter().filter_map(|d| d["deviceID"].as_str().map(String::from)).collect())
            .unwrap_or_default();
        for d in [Some(meu.as_str()), extra].into_iter().flatten() {
            if !devs.iter().any(|x| x == d) {
                devs.push(d.to_string());
            }
        }
        f["devices"] = json!(devs.iter().map(|d| json!({"deviceID": d})).collect::<Vec<_>>());
        self.pedir("PUT", &format!("/rest/config/folders/{PASTA_ID}"), Some(&f)).map(|_| ())
    }

    pub fn adicionar_dispositivo(&self, id: &str, nome: &str) -> Result<(), String> {
        let mut d = match self.get(&format!("/rest/config/devices/{id}")) {
            Ok(v) if v.is_object() => v,
            _ => self.get("/rest/config/defaults/device")?,
        };
        d["deviceID"] = json!(id);
        if d["name"].as_str().unwrap_or("").is_empty() {
            d["name"] = json!(nome);
        }
        self.pedir("PUT", &format!("/rest/config/devices/{id}"), Some(&d)).map(|_| ())
    }

    pub fn pausar(&self, sim: bool) -> Result<(), String> {
        self.pedir("PATCH", &format!("/rest/config/folders/{PASTA_ID}"), Some(&json!({"paused": sim}))).map(|_| ())
    }
}

/// Normaliza o ID colado (aceita minusculas, espacos e sem tracos). Formato: 8 grupos de 7.
pub fn normalizar_id(s: &str) -> Result<String, String> {
    let limpo: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect();
    if limpo.len() != 56 || !limpo.chars().all(|c| c.is_ascii_uppercase() || ('2'..='7').contains(&c)) {
        return Err("ID invalido: sao 8 blocos de 7 letras/numeros (ex.: ABCDEFG-HIJKLMN-...)".into());
    }
    Ok(limpo.as_bytes().chunks(7).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("-"))
}

pub fn espaco_livre(p: &Path) -> Option<u64> {
    let mut alvo = p.to_path_buf();
    while !alvo.exists() {
        alvo = alvo.parent()?.to_path_buf();
    }
    let w: Vec<u16> = alvo.as_os_str().to_string_lossy().encode_utf16().chain([0]).collect();
    let mut livre = 0u64;
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(w.as_ptr(), &mut livre, std::ptr::null_mut(), std::ptr::null_mut())
    };
    (ok != 0).then_some(livre)
}

pub fn gb(b: u64) -> String {
    format!("{:.1} GB", b as f64 / 1e9)
}

/// Uma linha de progresso por dispositivo (origem: o outro PC recebendo; destino: este PC recebendo).
#[derive(Clone, Default)]
pub struct Progresso {
    pub nome: String,
    pub conectado: bool,
    pub pct: f64,
    pub feito: u64,
    pub total: u64,
}

#[derive(Clone, Default)]
pub struct Info {
    pub instalado: Option<String>,
    pub rodando: bool,
    pub meu_id: String,
    pub tipo: String,
    pub caminho: String,
    pub pausada: bool,
    pub estado: String,
    pub progresso: Vec<Progresso>,
    pub vel_rx: f64,
    pub vel_tx: f64,
    pub aviso: String,
}

/// Le o estado atual. `anterior` serve para calcular a velocidade.
pub fn ler(raiz: &Raiz, anterior: &mut Option<(Instant, u64, u64)>) -> Info {
    let mut i = Info { instalado: exe(raiz).map(|e| e.display().to_string()), ..Default::default() };
    if !saudavel() {
        return i;
    }
    i.rodando = true;
    let Ok(api) = Api::abrir() else { return i };
    i.meu_id = api.meu_id().unwrap_or_default();
    let nomes: Vec<(String, String)> = api
        .get("/rest/config/devices")
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|d| (d["deviceID"].as_str().unwrap_or("").to_string(), d["name"].as_str().unwrap_or("").to_string()))
        .collect();
    let con = api.get("/rest/system/connections").unwrap_or(Value::Null);
    let (rx, tx) = (con["total"]["inBytesTotal"].as_u64().unwrap_or(0), con["total"]["outBytesTotal"].as_u64().unwrap_or(0));
    if let Some((t, r0, t0)) = anterior {
        let s = t.elapsed().as_secs_f64().max(0.5);
        i.vel_rx = rx.saturating_sub(*r0) as f64 / s;
        i.vel_tx = tx.saturating_sub(*t0) as f64 / s;
    }
    *anterior = Some((Instant::now(), rx, tx));
    let Some(f) = api.pasta() else { return i };
    i.tipo = f["type"].as_str().unwrap_or("").into();
    i.caminho = f["path"].as_str().unwrap_or("").into();
    i.pausada = f["paused"].as_bool().unwrap_or(false);
    let outros: Vec<String> = f["devices"]
        .as_array()
        .map(|a| a.iter().filter_map(|d| d["deviceID"].as_str().map(String::from)).filter(|d| *d != i.meu_id).collect())
        .unwrap_or_default();
    let nome = |id: &str| {
        nomes.iter().find(|(d, _)| d == id).map(|(_, n)| n.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| id[..7.min(id.len())].to_string())
    };
    let conectado = |id: &str| con["connections"][id]["connected"].as_bool().unwrap_or(false);
    if i.tipo == "receiveonly" {
        if let Ok(s) = api.get(&format!("/rest/db/status?folder={PASTA_ID}")) {
            let total = s["globalBytes"].as_u64().unwrap_or(0);
            let feito = s["inSyncBytes"].as_u64().unwrap_or(0);
            let falta = s["needBytes"].as_u64().unwrap_or(0);
            i.estado = s["state"].as_str().unwrap_or("").into();
            let origem = outros.first().cloned().unwrap_or_default();
            i.progresso.push(Progresso {
                nome: format!("este PC recebendo de {}", nome(&origem)),
                conectado: outros.iter().any(|d| conectado(d)),
                pct: if total > 0 { feito as f64 * 100.0 / total as f64 } else { 0.0 },
                feito,
                total,
            });
            // Confere o espaco assim que o tamanho do jogo chega (antes de copiar quase nada).
            if !i.pausada && falta > 0 {
                if let Some(livre) = espaco_livre(Path::new(&i.caminho)) {
                    if falta + 2_000_000_000 > livre {
                        let _ = api.pausar(true);
                        i.pausada = true;
                        i.aviso = format!("Pausado: faltam {} e so ha {} livres no disco. Libere espaco e clique Retomar.", gb(falta), gb(livre));
                        util::log(format!("syncthing: {}", i.aviso));
                    }
                }
            }
        }
    } else {
        for d in &outros {
            let c = api.get(&format!("/rest/db/completion?folder={PASTA_ID}&device={d}")).unwrap_or(Value::Null);
            let total = c["globalBytes"].as_u64().unwrap_or(0);
            let falta = c["needBytes"].as_u64().unwrap_or(0);
            i.progresso.push(Progresso {
                nome: nome(d),
                conectado: conectado(d),
                pct: c["completion"].as_f64().unwrap_or(0.0),
                feito: total.saturating_sub(falta),
                total,
            });
        }
    }
    i
}

/// Depois de receber tudo: acha o game_scarlett_master.exe e grava em config\jogo-exe.txt se ainda nao houver.
pub fn apontar_jogo(raiz: &Raiz, pasta: &Path) -> Option<PathBuf> {
    let arq = raiz.config().join("jogo-exe.txt");
    if fs::read_to_string(&arq).map(|s| Path::new(s.trim().trim_matches('"')).is_file()).unwrap_or(false) {
        return None;
    }
    fn achar(p: &Path, prof: u32) -> Option<PathBuf> {
        let alvo = p.join("game_scarlett_master.exe");
        if alvo.is_file() {
            return Some(alvo);
        }
        if prof == 0 {
            return None;
        }
        fs::read_dir(p).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|e| achar(&e.path(), prof - 1))
    }
    let exe = achar(pasta, 3)?;
    fs::create_dir_all(raiz.config()).ok()?;
    fs::write(&arq, exe.display().to_string()).ok()?;
    util::log(format!("syncthing: jogo recebido; config\\jogo-exe.txt -> {}", exe.display()));
    Some(exe)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn id() {
        let ok = "AAAAAAA-BBBBBBB-CCCCCCC-DDDDDDD-EEEEEEE-FFFFFFF-GGGGGGG-HHHHHHH";
        assert_eq!(normalizar_id(&ok.to_lowercase().replace('-', " ")).unwrap(), ok);
        assert!(normalizar_id("ABC").is_err());
    }

    #[test]
    fn hash_da_lista() {
        let l = "aa  outro.zip\nb1d231de3656f3f0160f0cac88c6652da8e568827971a7b418b2c07de3184315  syncthing-windows-amd64-v2.2.0.zip\n";
        assert_eq!(esperado_de(l, "syncthing-windows-amd64-v2.2.0.zip").unwrap().len(), 64);
    }
}

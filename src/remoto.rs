//! Jogar remoto: o jogo roda no PC anfitriao e outro PC joga por streaming (video para la,
//! controle e teclado para ca). O convidado nao precisa do jogo nem dos ports, so do launcher.
//! Anfitriao: Sunshine (LizardByte, open source). Convidado: Moonlight (open source).
//! Os dois vem pelo winget, das fontes oficiais dos projetos.
use crate::util::log;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Nome do app no Sunshine (o Moonlight abre por este nome).
pub const APP: &str = "RuntimeXbox";
pub const PAINEL: &str = "https://localhost:47990";
const SUNSHINE_ID: &str = "LizardByte.Sunshine";
const MOONLIGHT_ID: &str = "MoonlightGameStreamingProject.Moonlight";

fn arquivos_de_programas() -> PathBuf {
    std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
}

pub fn sunshine() -> Option<PathBuf> {
    let p = arquivos_de_programas().join(r"Sunshine\sunshine.exe");
    p.is_file().then_some(p)
}

pub fn moonlight() -> Option<PathBuf> {
    let p = arquivos_de_programas().join(r"Moonlight Game Streaming\Moonlight.exe");
    p.is_file().then_some(p)
}

/// Entrada do RuntimeXbox no apps.json do Sunshine: abre o port principal e o stream acaba
/// quando o jogo fecha (o --jogar so volta depois disso).
fn entrada(launcher: &Path) -> Value {
    json!({
        "name": APP,
        "cmd": format!("\"{}\" --jogar", launcher.display()),
        "working-dir": launcher.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        "auto-detach": "false",
        "wait-all": "true",
        "exit-timeout": "10",
    })
}

/// Poe (ou troca) a entrada do RuntimeXbox no apps.json, mantendo os outros apps.
pub fn mesclar_apps(atual: &str, launcher: &Path) -> Result<String, String> {
    let mut v: Value = if atual.trim().is_empty() {
        json!({ "env": {}, "apps": [] })
    } else {
        serde_json::from_str(atual).map_err(|e| format!("apps.json do Sunshine ilegivel: {e}"))?
    };
    let obj = v.as_object_mut().ok_or("apps.json do Sunshine sem objeto na raiz")?;
    let apps = obj.entry("apps").or_insert_with(|| json!([]));
    let lista = apps.as_array_mut().ok_or("apps.json do Sunshine: 'apps' nao e lista")?;
    lista.retain(|a| a["name"].as_str() != Some(APP));
    lista.push(entrada(launcher));
    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())
}

/// Este PC recebe: instala o Sunshine (UAC) e cadastra o RuntimeXbox nele.
pub fn preparar_anfitriao() -> Result<String, String> {
    if sunshine().is_none() {
        crate::deps::winget_instalar(SUNSHINE_ID, None)?;
    }
    let sun = sunshine().ok_or("o Sunshine nao ficou instalado")?;
    let arq = sun.parent().unwrap().join(r"config\apps.json");
    let launcher = std::env::current_exe().map_err(|e| e.to_string())?;
    let atual = fs::read_to_string(&arq).unwrap_or_default();
    let novo = mesclar_apps(&atual, &launcher)?;
    if atual.trim() != novo.trim() {
        // Arquivos de Programas so aceita escrita com UAC: copia e reinicia o servico de uma vez.
        let tmp = std::env::temp_dir().join("rxl-sunshine-apps.json");
        fs::write(&tmp, &novo).map_err(|e| e.to_string())?;
        let script = std::env::temp_dir().join("rxl-sunshine-apps.cmd");
        fs::write(
            &script,
            format!(
                "@echo off\r\ncopy /y \"{}\" \"{}\" >nul || exit /b 1\r\nnet stop SunshineService >nul 2>&1\r\nnet start SunshineService >nul 2>&1\r\nexit /b 0\r\n",
                tmp.display(),
                arq.display()
            ),
        )
        .map_err(|e| e.to_string())?;
        log("remoto: cadastrando o RuntimeXbox no Sunshine (pede UAC)...");
        if !crate::deps::elevado::rodar(Path::new("cmd.exe"), &["/c".into(), script.display().to_string()]) {
            return Err("nao consegui gravar o apps.json do Sunshine (UAC negado?)".into());
        }
    }
    log(format!("remoto: Sunshine pronto com o app {APP}"));
    Ok(format!(
        "Este PC está pronto para receber. Na primeira vez, abra o painel do Sunshine ({PAINEL}) e crie o usuário e a senha dele."
    ))
}

/// O outro PC: instala o Moonlight (UAC).
pub fn preparar_convidado() -> Result<String, String> {
    if moonlight().is_none() {
        crate::deps::winget_instalar(MOONLIGHT_ID, None)?;
    }
    moonlight().map(|_| "Moonlight instalado.".into()).ok_or("o Moonlight nao ficou instalado".into())
}

/// PIN de 4 digitos para parear (digitado no painel do Sunshine do anfitriao).
pub fn novo_pin() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(1234);
    format!("{:04}", n % 10_000)
}

fn host_valido(host: &str) -> Result<&str, String> {
    let h = host.trim();
    if h.is_empty() || !h.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')) {
        return Err("informe o IP ou o nome do PC anfitrião (ex.: 192.168.1.248 ou o nome no Tailscale)".into());
    }
    Ok(h)
}

/// Pareia com o anfitriao: o Moonlight espera o PIN ser digitado la.
pub fn parear(host: &str, pin: &str) -> Result<(), String> {
    let h = host_valido(host)?;
    let ml = moonlight().ok_or("instale o Moonlight primeiro")?;
    Command::new(ml).args(["pair", h, "--pin", pin]).spawn().map(|_| ()).map_err(|e| format!("Moonlight: {e}"))
}

/// Abre o jogo do anfitriao em tela cheia neste PC.
pub fn jogar(host: &str) -> Result<(), String> {
    let h = host_valido(host)?;
    let ml = moonlight().ok_or("instale o Moonlight primeiro")?;
    log(format!("remoto: jogando no {h}"));
    Command::new(ml).args(["stream", h, APP]).spawn().map(|_| ()).map_err(|e| format!("Moonlight: {e}"))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn mescla_sem_perder_os_outros_apps() {
        let atual = r#"{"env":{"PATH":"x"},"apps":[{"name":"Desktop"},{"name":"RuntimeXbox","cmd":"velho"}]}"#;
        let novo = mesclar_apps(atual, Path::new(r"C:\RX\launcher\RuntimeXbox.exe")).unwrap();
        let v: Value = serde_json::from_str(&novo).unwrap();
        let apps = v["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0]["name"], "Desktop");
        assert_eq!(apps[1]["cmd"], r#""C:\RX\launcher\RuntimeXbox.exe" --jogar"#);
        assert_eq!(v["env"]["PATH"], "x");
        assert!(mesclar_apps("", Path::new(r"C:\a.exe")).unwrap().contains(APP));
    }

    #[test]
    fn host_so_com_caracteres_de_endereco() {
        assert!(host_valido("192.168.1.248").is_ok());
        assert!(host_valido("pc-rian").is_ok());
        assert!(host_valido("a & calc").is_err());
        assert!(host_valido(" ").is_err());
        assert_eq!(novo_pin().len(), 4);
    }
}

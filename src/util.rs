//! Registro (log), execucao de comandos e utilidades de arquivo.
use std::collections::VecDeque;
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

/// Processos filhos sem janela de console piscando.
pub const SEM_JANELA: u32 = 0x0800_0000;

struct Registro {
    arquivo: Option<PathBuf>,
    linhas: VecDeque<String>,
}

fn registro() -> &'static Mutex<Registro> {
    static R: OnceLock<Mutex<Registro>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(Registro { arquivo: None, linhas: VecDeque::new() }))
}

pub fn iniciar_log(arquivo: PathBuf) {
    if let Some(p) = arquivo.parent() {
        let _ = fs::create_dir_all(p);
    }
    // Mantem o log pequeno: guarda o anterior como .1
    if fs::metadata(&arquivo).map(|m| m.len() > 4 << 20).unwrap_or(false) {
        let _ = fs::rename(&arquivo, arquivo.with_extension("log.1"));
    }
    registro().lock().unwrap().arquivo = Some(arquivo);
}

pub fn agora() -> String {
    // Hora local via chrono-free: usa o relogio do Windows.
    let mut st = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
    )
}

/// Data compacta para nomes de pasta: 20261208-1730
pub fn carimbo() -> String {
    let a = agora();
    format!("{}{}{}-{}{}", &a[0..4], &a[5..7], &a[8..10], &a[11..13], &a[14..16])
}

pub fn log(msg: impl AsRef<str>) {
    let linha = format!("{} {}", &agora()[11..], msg.as_ref());
    println!("{linha}");
    let mut r = registro().lock().unwrap();
    if let Some(a) = &r.arquivo {
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(a) {
            let _ = writeln!(f, "{} {}", &agora()[..10], linha);
        }
    }
    r.linhas.push_back(linha);
    while r.linhas.len() > 400 {
        r.linhas.pop_front();
    }
}

pub fn linhas_log() -> Vec<String> {
    registro().lock().unwrap().linhas.iter().cloned().collect()
}

/// Monta um comando sem janela, com PATH incluindo Git e cargo (instalados agora ou nao).
pub fn cmd(prog: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(prog);
    c.creation_flags(SEM_JANELA);
    c.env("PATH", path_completo());
    c.env("CARGO_TERM_COLOR", "never");
    c.env("GIT_TERMINAL_PROMPT", "0");
    c
}

pub fn path_completo() -> String {
    let atual = std::env::var("PATH").unwrap_or_default();
    let mut extra = vec![cargo_bin().to_string_lossy().to_string()];
    for g in [r"C:\Program Files\Git\cmd", r"C:\Program Files\Git\usr\bin"] {
        extra.push(g.to_string());
    }
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        extra.push(Path::new(&la).join(r"Microsoft\WindowsApps").to_string_lossy().to_string());
    }
    let mut v: Vec<String> = Vec::new();
    for p in extra.into_iter().chain(atual.split(';').map(String::from)) {
        if !p.is_empty() && !v.iter().any(|x| x.eq_ignore_ascii_case(&p)) {
            v.push(p);
        }
    }
    v.join(";")
}

pub fn cargo_bin() -> PathBuf {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".cargo"))
        .join("bin")
}

pub fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Users\Default"))
}

/// Resultado de um comando: codigo e saida (stdout+stderr juntos).
pub struct Saida {
    pub ok: bool,
    pub texto: String,
}

/// Roda e captura tudo (para comandos curtos).
pub fn rodar(c: &mut Command) -> Saida {
    match c.stdin(Stdio::null()).output() {
        Ok(o) => {
            let mut t = String::from_utf8_lossy(&o.stdout).to_string();
            t.push_str(&String::from_utf8_lossy(&o.stderr));
            Saida { ok: o.status.success(), texto: t }
        }
        Err(e) => Saida { ok: false, texto: format!("nao rodou: {e}") },
    }
}

/// Roda um comando longo gravando a saida num arquivo e mandando um resumo para o log.
/// `prefixo` aparece nas linhas do log. Devolve sucesso e as ultimas linhas.
pub fn rodar_longo(c: &mut Command, arquivo_log: &Path, prefixo: &str) -> (bool, Vec<String>) {
    if let Some(p) = arquivo_log.parent() {
        let _ = fs::create_dir_all(p);
    }
    let mut f = fs::File::create(arquivo_log).ok();
    let mut filho = match c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(f) => f,
        Err(e) => {
            log(format!("{prefixo}: nao rodou: {e}"));
            return (false, vec![e.to_string()]);
        }
    };
    let err = filho.stderr.take().unwrap();
    let out = filho.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let tx2 = tx.clone();
    let t1 = std::thread::spawn(move || {
        for l in BufReader::new(err).lines().map_while(Result::ok) {
            let _ = tx.send(l);
        }
    });
    let t2 = std::thread::spawn(move || {
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            let _ = tx2.send(l);
        }
    });
    let mut ultimas: VecDeque<String> = VecDeque::new();
    let mut ultima_msg = std::time::Instant::now();
    for l in rx {
        if let Some(f) = f.as_mut() {
            let _ = writeln!(f, "{l}");
        }
        let t = l.trim();
        // Mostra o progresso do cargo sem inundar o log.
        let importante = t.starts_with("error") || t.starts_with("Finished") || t.starts_with("warning: unused");
        if importante || (t.starts_with("Compiling") && ultima_msg.elapsed().as_secs() >= 15) {
            log(format!("{prefixo}: {t}"));
            ultima_msg = std::time::Instant::now();
        }
        ultimas.push_back(l);
        if ultimas.len() > 30 {
            ultimas.pop_front();
        }
    }
    let _ = t1.join();
    let _ = t2.join();
    let ok = filho.wait().map(|s| s.success()).unwrap_or(false);
    if !ok {
        let d = diagnosticar_build(&fs::read_to_string(arquivo_log).unwrap_or_default());
        for l in &d.causas {
            log(format!("{prefixo}: causa: {l}"));
        }
        if let Some(dica) = &d.dica {
            log(format!("{prefixo}: dica: {dica}"));
        }
        log(format!("{prefixo}: log completo em {}", arquivo_log.display()));
    }
    (ok, ultimas.into_iter().collect())
}

/// Resumo de uma compilacao que falhou: as linhas que explicam a causa e uma dica de correcao.
#[derive(Debug, Default)]
pub struct Diagnostico {
    pub causas: Vec<String>,
    pub dica: Option<String>,
}

impl Diagnostico {
    /// Texto curto para a tela: primeira causa e a dica.
    pub fn resumo(&self, log: &Path) -> String {
        let causa = self.causas.first().cloned().unwrap_or_else(|| "sem detalhe no log".into());
        match &self.dica {
            Some(d) => format!("{causa} | {d} | log: {}", log.display()),
            None => format!("{causa} | log: {}", log.display()),
        }
    }
}

/// Le a saida do cargo e separa o que explica a falha. O cargo termina com
/// "could not compile X due to 1 previous error", que nao diz nada: a causa real
/// (linker, bloqueio do Windows, antivirus) aparece antes.
pub fn diagnosticar_build(texto: &str) -> Diagnostico {
    let generica = |t: &str| t.starts_with("error: could not compile") || t.starts_with("warning:");
    let mut causas: Vec<String> = Vec::new();
    let mut apos_caused = false;
    for l in texto.lines() {
        let t = l.trim();
        if t.is_empty() {
            continue;
        }
        if t == "Caused by:" {
            apos_caused = true;
            continue;
        }
        let relevante = std::mem::take(&mut apos_caused)
            || (t.starts_with("error") && !generica(t))
            || t.contains("os error")
            || t.contains("LNK")
            || t.contains("fatal error")
            || t.contains("note: link.exe")
            || t.contains("note: the msvc targets");
        if relevante {
            let mut s: String = t.chars().take(220).collect();
            if s.len() < t.len() {
                s.push_str("...");
            }
            if !causas.contains(&s) {
                causas.push(s);
            }
        }
    }
    // Causas mais especificas (Caused by, os error, LNK) ficam na frente.
    causas.sort_by_key(|c| {
        if c.contains("os error") || c.contains("LNK") || c.contains("link.exe") {
            0
        } else if c.starts_with("error") {
            2
        } else {
            1
        }
    });
    causas.truncate(8);
    let b = texto.to_lowercase();
    let dica = if b.contains("os error 4551") || b.contains("application control") || b.contains("controle de aplicativo") {
        Some("o Controle Inteligente de Aplicativos do Windows bloqueou o build; desligue em Seguranca do Windows > Controle de aplicativos e navegador e tente de novo")
    } else if b.contains("os error 225") || b.contains("virus") {
        Some("o antivirus bloqueou o build; crie uma exclusao da pasta RuntimeXbox no Defender e tente de novo")
    } else if b.contains("linker `link.exe` not found") || b.contains("link.exe` not found") || b.contains("msvc targets depend on the msvc linker") {
        Some("falta o compilador C++ (VS Build Tools); reinstale pela Manutencao ou reinicie o Windows se acabou de instalar")
    } else if b.contains("lnk1181") || b.contains("kernel32.lib") || b.contains("cannot open input file") {
        Some("falta o Windows SDK no VS Build Tools; reinstale o C++ pela Manutencao")
    } else if b.contains("lnk1104") || b.contains("os error 5") || b.contains("access is denied") || b.contains("acesso negado") {
        Some("arquivo bloqueado (antivirus ou programa aberto); feche o jogo, crie exclusao da pasta RuntimeXbox no Defender e tente de novo")
    } else if b.contains("os error 32") {
        Some("arquivo em uso por outro programa; feche o jogo e o launcher antigo e tente de novo")
    } else if b.contains("os error 112") || b.contains("not enough space") || b.contains("espaco insuficiente") {
        Some("disco cheio; libere espaco e tente de novo")
    } else if b.contains("lock file") && b.contains("needs to be updated") {
        Some("o Cargo.lock do repositorio esta desatualizado; espere o proximo commit do autor")
    } else if b.contains("could not resolve host") || b.contains("failed to download") || b.contains("spurious network error") {
        Some("falha de rede ao baixar dependencias; confira a internet e tente de novo")
    } else {
        None
    };
    Diagnostico { causas, dica: dica.map(String::from) }
}

/// Copia uma pasta inteira (sobrescreve arquivos com o mesmo nome).
pub fn copiar_pasta(de: &Path, para: &Path) -> std::io::Result<()> {
    fs::create_dir_all(para)?;
    for e in fs::read_dir(de)? {
        let e = e?;
        let alvo = para.join(e.file_name());
        if e.file_type()?.is_dir() {
            copiar_pasta(&e.path(), &alvo)?;
        } else {
            fs::copy(e.path(), &alvo)?;
        }
    }
    Ok(())
}

/// Momento da ultima escrita de qualquer arquivo dentro da pasta.
pub fn ultima_escrita(p: &Path) -> SystemTime {
    let mut m = SystemTime::UNIX_EPOCH;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten() {
            let t = if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                ultima_escrita(&e.path())
            } else {
                e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)
            };
            if t > m {
                m = t;
            }
        }
    }
    m
}

/// Troca %VAR% pelas variaveis de ambiente.
pub fn expandir_env(s: &str) -> String {
    let mut out = String::new();
    let mut resto = s;
    while let Some(i) = resto.find('%') {
        out.push_str(&resto[..i]);
        let depois = &resto[i + 1..];
        if let Some(j) = depois.find('%') {
            let nome = &depois[..j];
            match std::env::var(nome) {
                Ok(v) if !nome.is_empty() => out.push_str(&v),
                _ => {
                    out.push('%');
                    out.push_str(nome);
                    out.push('%');
                }
            }
            resto = &depois[j + 1..];
        } else {
            out.push('%');
            resto = depois;
        }
    }
    out.push_str(resto);
    out
}

pub fn base64(dados: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in dados.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

/// Assinatura digital (Authenticode) valida e de quem: usa o PowerShell do proprio Windows.
pub fn assinatura(arquivo: &Path) -> Option<String> {
    let script = format!(
        "$s = Get-AuthenticodeSignature -LiteralPath '{}'; if ($s.Status -eq 'Valid') {{ $s.SignerCertificate.Subject }}",
        arquivo.to_string_lossy().replace('\'', "''")
    );
    let s = rodar(cmd("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]));
    let t = s.texto.trim().to_string();
    if s.ok && t.starts_with("CN=") { Some(t) } else { None }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn diagnostico_linker_e_bloqueio() {
        let linker = "   Compiling num-traits v0.2.19\nerror: linker `link.exe` not found\n  |\n  = note: program not found\nnote: the msvc targets depend on the msvc linker but `link.exe` was not found\nerror: could not compile `num-traits` (build script) due to 1 previous error\n";
        let d = diagnosticar_build(linker);
        assert_eq!(d.causas[0], "error: linker `link.exe` not found");
        assert!(d.causas.iter().all(|c| !c.starts_with("error: could not compile")));
        assert!(d.dica.unwrap().contains("VS Build Tools"));
        let sac = "error: failed to run custom build command for `num-traits v0.2.19`\n\nCaused by:\n  could not execute process `build-script-build` (never executed)\n\nCaused by:\n  An Application Control policy has blocked this file. (os error 4551)\n";
        let d = diagnosticar_build(sac);
        assert!(d.causas[0].contains("os error 4551"));
        assert!(d.dica.unwrap().contains("Controle Inteligente"));
        assert!(diagnosticar_build("error: algo estranho\n").dica.is_none());
    }
    #[test]
    fn b64() {
        assert_eq!(base64(b"x-access-token:abc"), "eC1hY2Nlc3MtdG9rZW46YWJj");
        assert_eq!(base64(b"ab"), "YWI=");
    }
    #[test]
    fn env() {
        unsafe { std::env::set_var("RXL_T", "ok") };
        assert_eq!(expandir_env(r"%RXL_T%\x %NAO_EXISTE% 5%"), r"ok\x %NAO_EXISTE% 5%");
    }
}

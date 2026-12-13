//! Dependencias para compilar os ports num Windows novo: confere o que existe e instala so o que falta,
//! sempre por fontes oficiais (winget, rustup, instalador da Microsoft, releases oficiais da Microsoft e da Intel).
use crate::config::Raiz;
use crate::util::{self, cmd, log, rodar};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Ferramentas {
    pub git: PathBuf,
    pub cargo: PathBuf,
    pub rustup: PathBuf,
    /// dxc.exe com HLSL 2021 (vai em DXC= para o build dos ports).
    pub dxc: Option<PathBuf>,
    pub presentmon: Option<PathBuf>,
}

/// Versao oficial do DXC usada quando o do Windows SDK nao serve (a mesma que o CI do MiniXS usa).
const DXC_URL: &str =
    "https://github.com/microsoft/DirectXShaderCompiler/releases/download/v1.10.2611/dxc_2026_11_26.zip";
const VS_COMPONENTES: &[&str] = &[
    "Microsoft.VisualStudio.Workload.VCTools",
    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
    "Microsoft.VisualStudio.Component.Windows11SDK.26100",
];

/// Para simular um Windows sem nada: RXL_FINGIR_AUSENTE=git,rustup,vs,sdk,dxc,presentmon,winget,toolchain
fn fingir(item: &str) -> bool {
    std::env::var("RXL_FINGIR_AUSENTE")
        .map(|v| v.split(',').any(|x| x.trim().eq_ignore_ascii_case(item) || x.trim() == "*"))
        .unwrap_or(false)
}

struct Passo {
    nome: &'static str,
    achado: Option<String>,
    acao: String,
}

/// Confere tudo; com `simular` so descreve o que faria. Devolve as ferramentas achadas/instaladas.
pub fn garantir(raiz: &Raiz, medir_fps: bool, simular: bool) -> Result<Ferramentas, String> {
    let mut f = Ferramentas::default();
    let mut plano: Vec<Passo> = Vec::new();

    // 1) Git
    let git = achar_git();
    plano.push(Passo {
        nome: "Git",
        achado: git.as_ref().map(|p| p.display().to_string()),
        acao: winget_txt("Git.Git", None),
    });
    // 2) rustup / cargo
    let rustup = util::cargo_bin().join("rustup.exe");
    let tem_rustup = rustup.is_file() && !fingir("rustup");
    plano.push(Passo {
        nome: "rustup (Rust)",
        achado: tem_rustup.then(|| rustup.display().to_string()),
        acao: winget_txt("Rustlang.Rustup", None),
    });
    // 3) Visual Studio Build Tools com C++
    let vs = achar_vs_cpp();
    let vs_qualquer = achar_vs_qualquer();
    let acao_vs = match (&vs, &vs_qualquer) {
        (None, Some(inst)) => format!(
            "(UAC) setup.exe modify --installPath \"{inst}\" {} --passive --norestart",
            VS_COMPONENTES.iter().map(|c| format!("--add {c}")).collect::<Vec<_>>().join(" ")
        ),
        _ => winget_txt("Microsoft.VisualStudio.2022.BuildTools", Some(&override_vs())),
    };
    plano.push(Passo { nome: "VS Build Tools C++", achado: vs.clone(), acao: acao_vs });
    // 4) Windows SDK
    let sdk = achar_sdk();
    plano.push(Passo {
        nome: "Windows SDK",
        achado: sdk.clone(),
        acao: "vem junto com o VS Build Tools (componente Windows11SDK)".into(),
    });
    // 5) DXC com HLSL 2021
    let dxc = achar_dxc(raiz);
    plano.push(Passo {
        nome: "DXC (HLSL 2021)",
        achado: dxc.as_ref().map(|p| p.display().to_string()),
        acao: format!("baixar o DXC oficial da Microsoft ({DXC_URL}) em ferramentas\\dxc"),
    });
    // 6) PresentMon (so para medir o fps)
    let pm = achar_presentmon(raiz);
    if medir_fps {
        plano.push(Passo {
            nome: "PresentMon (fps)",
            achado: pm.as_ref().map(|p| p.display().to_string()),
            acao: "baixar o PresentMon oficial da Intel (GameTechDev/PresentMon, assinatura conferida) em ferramentas\\PresentMon".into(),
        });
    }
    let falta_winget = plano.iter().any(|p| p.achado.is_none() && p.acao.starts_with("winget"));
    let winget = achar_winget();
    if falta_winget {
        plano.insert(
            0,
            Passo {
                nome: "winget",
                achado: winget.clone(),
                acao: "Add-AppxPackage -RegisterByFamilyName -MainPackage Microsoft.DesktopAppInstaller_8wekyb3d8bbwe".into(),
            },
        );
    }

    for p in &plano {
        match &p.achado {
            Some(a) => log(format!("dep ok   {:<20} {a}", p.nome)),
            None => log(format!("dep FALTA {:<19} -> {}", p.nome, p.acao)),
        }
    }
    if simular {
        log("simulacao: nada foi instalado.");
        f.git = git.unwrap_or_else(|| PathBuf::from("git.exe"));
        f.rustup = rustup;
        f.cargo = util::cargo_bin().join("cargo.exe");
        f.dxc = dxc;
        f.presentmon = pm;
        return Ok(f);
    }

    // ---- instala o que falta, na ordem
    if falta_winget && winget.is_none() {
        log("registrando o winget (App Installer da Microsoft)...");
        rodar(cmd("powershell.exe").args([
            "-NoProfile",
            "-Command",
            "Add-AppxPackage -RegisterByFamilyName -MainPackage Microsoft.DesktopAppInstaller_8wekyb3d8bbwe",
        ]));
    }
    f.git = match git {
        Some(g) => g,
        None => {
            winget_instalar("Git.Git", None)?;
            achar_git().ok_or("Git instalado mas git.exe nao encontrado")?
        }
    };
    if !tem_rustup {
        winget_instalar("Rustlang.Rustup", None)?;
        if !rustup.is_file() {
            return Err("rustup instalado mas nao encontrado em .cargo\\bin".into());
        }
    }
    f.rustup = rustup;
    f.cargo = util::cargo_bin().join("cargo.exe");
    if vs.is_none() || sdk.is_none() {
        match achar_vs_qualquer() {
            Some(inst) => {
                let setup = programfiles_x86().join(r"Microsoft Visual Studio\Installer\setup.exe");
                let mut a = vec!["modify".to_string(), "--installPath".into(), inst.clone()];
                for c in VS_COMPONENTES {
                    a.push("--add".into());
                    a.push(c.to_string());
                }
                a.extend(["--passive".into(), "--norestart".into()]);
                log("adicionando C++ e Windows SDK ao Visual Studio (pede UAC)...");
                if !elevado::rodar(&setup, &a) {
                    return Err("o instalador do Visual Studio nao concluiu".into());
                }
            }
            None => winget_instalar("Microsoft.VisualStudio.2022.BuildTools", Some(&override_vs()))?,
        }
        if achar_vs_cpp().is_none() {
            return Err("VS Build Tools C++ ainda nao encontrado (reinicie o Windows e abra de novo)".into());
        }
    }
    f.dxc = match dxc {
        Some(d) => Some(d),
        None => Some(baixar_dxc(raiz)?),
    };
    f.presentmon = match pm {
        Some(p) => Some(p),
        None if medir_fps => baixar_presentmon(raiz).map_err(|e| log(format!("PresentMon: {e} (fps nao sera medido)"))).ok(),
        None => None,
    };
    Ok(f)
}

/// Instala (se faltar) o toolchain fixo que o port pede no rust-toolchain.toml.
pub fn garantir_toolchain(f: &Ferramentas, canal: &str, simular: bool) -> Result<String, String> {
    let nome = if canal.contains("windows") { canal.to_string() } else { format!("{canal}-x86_64-pc-windows-msvc") };
    let lista = rodar(cmd(&f.rustup).args(["toolchain", "list"])).texto;
    if lista.lines().any(|l| l.starts_with(&nome)) && !fingir("toolchain") {
        return Ok(nome);
    }
    log(format!("toolchain {nome} falta -> rustup toolchain install {nome} --profile minimal"));
    if simular {
        return Ok(nome);
    }
    let (ok, ult) = util::rodar_longo(
        cmd(&f.rustup).args(["toolchain", "install", &nome, "--profile", "minimal"]),
        &std::env::temp_dir().join("rxl-rustup.log"),
        "rustup",
    );
    if ok { Ok(nome) } else { Err(format!("rustup falhou: {}", ult.join(" | "))) }
}

/// Le o canal do rust-toolchain.toml do port (ex.: 1.98.1).
pub fn canal_do_port(fonte: &Path) -> Option<String> {
    let t = fs::read_to_string(fonte.join("rust-toolchain.toml")).ok()?;
    let v: toml::Value = toml::from_str(&t).ok()?;
    v.get("toolchain")?.get("channel")?.as_str().map(String::from)
}

// ------------------------------------------------------------------ procura

fn programfiles_x86() -> PathBuf {
    std::env::var_os("ProgramFiles(x86)").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
}

fn achar_git() -> Option<PathBuf> {
    if fingir("git") {
        return None;
    }
    for p in [r"C:\Program Files\Git\cmd\git.exe", r"C:\Program Files (x86)\Git\cmd\git.exe"] {
        if Path::new(p).is_file() {
            return Some(PathBuf::from(p));
        }
    }
    let s = rodar(cmd("where.exe").arg("git.exe"));
    s.texto.lines().next().filter(|_| s.ok).map(|l| PathBuf::from(l.trim()))
}

fn achar_winget() -> Option<String> {
    if fingir("winget") {
        return None;
    }
    let s = rodar(cmd("winget.exe").arg("--version"));
    s.ok.then(|| format!("winget {}", s.texto.trim()))
}

fn vswhere(args: &[&str]) -> Option<String> {
    let w = programfiles_x86().join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    if !w.is_file() {
        return None;
    }
    let s = rodar(cmd(w).args(args));
    s.texto.lines().map(str::trim).find(|l| !l.is_empty()).filter(|_| s.ok).map(String::from)
}

pub(crate) fn achar_vs_cpp() -> Option<String> {
    if fingir("vs") {
        return None;
    }
    vswhere(&[
        "-latest",
        "-products",
        "*",
        "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "-property",
        "installationPath",
    ])
}

fn achar_vs_qualquer() -> Option<String> {
    if fingir("vs") {
        return None;
    }
    vswhere(&["-latest", "-products", "*", "-property", "installationPath"])
}

fn achar_sdk() -> Option<String> {
    if fingir("sdk") {
        return None;
    }
    let lib = programfiles_x86().join(r"Windows Kits\10\Lib");
    let mut v: Vec<_> = fs::read_dir(&lib)
        .ok()?
        .flatten()
        .filter(|e| e.path().join(r"um\x64\kernel32.lib").is_file())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    v.sort();
    v.pop().map(|ver| format!("Windows Kits 10 {ver}"))
}

/// dxc do Windows SDK mais novo que compile HLSL 2021; senao o baixado em ferramentas\dxc.
fn achar_dxc(raiz: &Raiz) -> Option<PathBuf> {
    if fingir("dxc") {
        return None;
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    let kits = programfiles_x86().join(r"Windows Kits\10\bin");
    if let Ok(rd) = fs::read_dir(&kits) {
        let mut vers: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        vers.sort();
        vers.reverse();
        cands.extend(vers.into_iter().map(|v| v.join(r"x64\dxc.exe")).filter(|p| p.is_file()));
    }
    cands.push(raiz.0.join(r"ferramentas\dxc\bin\x64\dxc.exe"));
    cands.into_iter().filter(|p| p.is_file()).find(|p| dxc_serve(p))
}

fn dxc_serve(dxc: &Path) -> bool {
    let dir = std::env::temp_dir().join("rxl-dxc");
    let _ = fs::create_dir_all(&dir);
    let src = dir.join("probe.hlsl");
    let _ = fs::write(&src, "[numthreads(1,1,1)] void main() {}\n");
    rodar(cmd(dxc).args(["-nologo", "-T", "cs_6_6", "-HV", "2021", "-E", "main"]).arg(&src).arg("-Fo").arg(dir.join("probe.dxil"))).ok
}

fn achar_presentmon(raiz: &Raiz) -> Option<PathBuf> {
    if fingir("presentmon") {
        return None;
    }
    let p = raiz.0.join(r"ferramentas\PresentMon\PresentMon.exe");
    p.is_file().then_some(p)
}

// ------------------------------------------------------------------ instalacao

fn override_vs() -> String {
    format!(
        "--wait --passive --norestart {} --includeRecommended",
        VS_COMPONENTES.iter().map(|c| format!("--add {c}")).collect::<Vec<_>>().join(" ")
    )
}

fn winget_args(id: &str, over: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = [
        "install",
        "--id",
        id,
        "--exact",
        "--source",
        "winget",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
        "--silent",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    if let Some(o) = over {
        a.push("--override".into());
        a.push(o.into());
    }
    a
}

fn winget_txt(id: &str, over: Option<&str>) -> String {
    winget_args(id, over)
        .iter()
        .map(|s| if s.contains(' ') { format!("\"{s}\"") } else { s.clone() })
        .fold("winget".to_string(), |a, b| a + " " + &b)
}

/// O winget pede o UAC sozinho quando o instalador e da maquina toda.
pub fn winget_instalar(id: &str, over: Option<&str>) -> Result<(), String> {
    log(format!("instalando {id} pelo winget (pode pedir UAC)..."));
    let (ok, ult) = util::rodar_longo(
        cmd("winget.exe").args(winget_args(id, over)),
        &std::env::temp_dir().join(format!("rxl-winget-{id}.log")),
        "winget",
    );
    // -1978335189 = ja instalado / nada novo: tambem serve
    if ok || ult.iter().any(|l| l.contains("already installed") || l.contains("instalado")) {
        log(format!("{id}: ok"));
        Ok(())
    } else {
        Err(format!("winget {id} falhou: {}", ult.join(" | ")))
    }
}

fn baixar_dxc(raiz: &Raiz) -> Result<PathBuf, String> {
    let destino = raiz.0.join(r"ferramentas\dxc");
    let zip = std::env::temp_dir().join("rxl-dxc.zip");
    log("baixando o DXC oficial da Microsoft...");
    crate::runtime::baixar(DXC_URL, &zip)?;
    crate::runtime::extrair_zip(&zip, &destino, |_| true)?;
    let dxc = destino.join(r"bin\x64\dxc.exe");
    let dll = destino.join(r"bin\x64\dxcompiler.dll");
    match util::assinatura(&dll) {
        Some(s) if s.contains("Microsoft") => log(format!("DXC assinado: {s}")),
        _ => return Err("o DXC baixado nao tem assinatura valida da Microsoft; nao foi usado".into()),
    }
    if dxc_serve(&dxc) { Ok(dxc) } else { Err("o DXC baixado nao compilou o teste HLSL 2021".into()) }
}

fn baixar_presentmon(raiz: &Raiz) -> Result<PathBuf, String> {
    let rel: serde_json::Value = crate::runtime::json("https://api.github.com/repos/GameTechDev/PresentMon/releases/latest")?;
    let url = rel["assets"]
        .as_array()
        .and_then(|a| {
            a.iter().find_map(|x| {
                let n = x["name"].as_str()?;
                (n.starts_with("PresentMon-") && n.ends_with("-x64.exe")).then(|| x["browser_download_url"].as_str().map(String::from))?
            })
        })
        .ok_or("release do PresentMon sem o exe x64")?;
    let destino = raiz.0.join(r"ferramentas\PresentMon\PresentMon.exe");
    let tmp = destino.with_extension("baixando");
    crate::runtime::baixar(&url, &tmp)?;
    match util::assinatura(&tmp) {
        Some(s) if s.contains("Intel") => {
            fs::rename(&tmp, &destino).map_err(|e| e.to_string())?;
            log(format!("PresentMon instalado ({s})"));
            Ok(destino)
        }
        _ => {
            let _ = fs::remove_file(&tmp);
            Err("PresentMon baixado sem assinatura valida da Intel; descartado".into())
        }
    }
}

/// Executar com UAC (so quando precisa).
pub mod elevado {
    use std::path::Path;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};

    fn largo(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn rodar(exe: &Path, args: &[String]) -> bool {
        let params = args
            .iter()
            .map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() })
            .collect::<Vec<_>>()
            .join(" ");
        let verbo = largo("runas");
        let arquivo = largo(&exe.to_string_lossy());
        let p = largo(&params);
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verbo.as_ptr();
        info.lpFile = arquivo.as_ptr();
        info.lpParameters = p.as_ptr();
        info.nShow = 1;
        unsafe {
            if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
                return false;
            }
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut codigo = 1u32;
            GetExitCodeProcess(info.hProcess, &mut codigo);
            CloseHandle(info.hProcess);
            // 3010 = concluido, pede reinicio
            codigo == 0 || codigo == 3010
        }
    }
}

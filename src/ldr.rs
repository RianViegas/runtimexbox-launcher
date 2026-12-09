//! LDR Menu (o mod menu com o co-op, do Launcher do Rafa), compilado do codigo-fonte como os ports.
//!
//! Fonte: RParagon/Launcher-do-rafa, so as pastas mods/zrox e mods/rafa-loader, travado no commit revisado
//! [`COMMIT`] (o LDR Menu e o Z-ROX sao GPL-3.0; o launcher do Rafa e MIT). Nada pronto e usado:
//! - o visual do menu (menu.gfx) e recompilado do Menu.hx com o Haxe oficial (zip com sha256 conferido);
//! - lrafa_menu.dll: o LDR Menu (cargo, alvo MSVC) embutido na zrox_rafa.dll (cargo, alvo MSVC);
//! - d3dcompiler_47.dll: o Carregador do Rafa (rafa_loader.c) compilado com o cl do VS Build Tools; os saltos
//!   para o d3dcompiler do Windows, que no MinGW sao asm inline, vem de um .asm gerado aqui (ml64).
//!
//! Ligado num port: o carregador vai ao lado do .exe do port, a DLL em <pasta do jogo>\zrox e o launcher abre o
//! jogo com LAUNCHERDORAFA_MODS=1 e LAUNCHERDORAFA_MODMENU=lrafa. Desligado: o carregador sai da pasta do port.
use crate::config::{Port, Raiz};
use crate::util::{self, cmd, log, rodar, rodar_longo};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const REPO: &str = "https://github.com/RParagon/Launcher-do-rafa.git";
/// Commit revisado (LDR Menu 1.2.2). Trocar so depois de revisar o que mudou em mods/zrox e mods/rafa-loader.
pub const COMMIT: &str = "c1b0c15d1ff9780a65316fd30e89c88e165dba1e";
const PASTAS: &[&str] = &["mods/zrox", "mods/rafa-loader"];

/// Haxe 4.3.7 oficial (github.com/HaxeFoundation/haxe), so para gerar o menu.gfx.
const HAXE_URL: &str = "https://github.com/HaxeFoundation/haxe/releases/download/4.3.7/haxe-4.3.7-win64.zip";
const HAXE_SHA256: &str = "29f7acb0fb9fc66a2b9f6bd9453af3474ccb14ebd9fd0142f351d7311c4010c9";

pub const CARREGADOR: &str = "d3dcompiler_47.dll";
pub const MENU: &str = "lrafa_menu.dll";

pub fn fonte(r: &Raiz) -> PathBuf {
    r.0.join(r"fontes\ldr-menu")
}
pub fn saida(r: &Raiz) -> PathBuf {
    r.0.join(r"mods\ldr-menu")
}

/// O que esta compilado: o commit, se as duas DLLs estao la.
pub fn pronto(r: &Raiz) -> Option<String> {
    let s = saida(r);
    if !s.join(CARREGADOR).is_file() || !s.join(MENU).is_file() {
        return None;
    }
    let v = fs::read_to_string(s.join("versao.txt")).unwrap_or_default();
    Some(v.lines().next().unwrap_or("").trim().to_string())
}

pub fn sha256(p: &Path) -> Result<String, String> {
    let d = fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(hex(&Sha256::digest(&d)))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Baixa o codigo, compila tudo e deixa as DLLs em mods\ldr-menu. Demora uns minutos na primeira vez.
pub fn preparar(r: &Raiz, git: &Path, cargo: &Path) -> Result<String, String> {
    let fonte = fonte(r);
    let logs = r.dados().join("ldr-menu");
    let _ = fs::create_dir_all(&logs);
    let g = |args: &[&str]| -> util::Saida {
        let mut c = cmd(git);
        c.arg("-C").arg(&fonte).args(args);
        rodar(&mut c)
    };

    // 1) codigo-fonte, so as pastas do mod, no commit revisado
    if !fonte.join(".git").is_dir() {
        log(format!("LDR Menu: clonando {REPO} (so {})", PASTAS.join(", ")));
        let _ = fs::create_dir_all(fonte.parent().unwrap());
        let s = rodar(cmd(git).args(["clone", "--filter=blob:none", "--no-checkout", REPO]).arg(&fonte));
        if !s.ok {
            return Err(format!("git clone falhou: {}", ultima(&s.texto)));
        }
    }
    let mut sp = vec!["sparse-checkout", "set"];
    sp.extend(PASTAS);
    let s = g(&sp);
    if !s.ok {
        return Err(format!("git sparse-checkout falhou: {}", ultima(&s.texto)));
    }
    if !g(&["cat-file", "-e", &format!("{COMMIT}^{{commit}}")]).ok {
        let s = g(&["fetch", "--quiet", "origin"]);
        if !s.ok {
            return Err(format!("git fetch falhou: {}", ultima(&s.texto)));
        }
    }
    let s = g(&["checkout", "--quiet", "--force", "--detach", COMMIT]);
    if !s.ok {
        return Err(format!("git checkout {} falhou: {}", &COMMIT[..9], ultima(&s.texto)));
    }
    log(format!("LDR Menu: codigo no commit {}", &COMMIT[..9]));
    let zrox = fonte.join(r"mods\zrox");
    let menu_dir = zrox.join(r"lrafa-menu\menu");

    // 2) visual do menu: Menu.hx -> menu.swf (Haxe) -> menu.gfx
    let haxe = garantir_haxe(r)?;
    let mut c = cmd(&haxe);
    c.current_dir(&menu_dir).env("HAXE_STD_PATH", haxe.parent().unwrap().join("std")).args([
        "-cp",
        ".",
        "-main",
        "Menu",
        "-swf",
        "menu.swf",
        "-swf-version",
        "10",
        "-D",
        "swf-header=1920:1080:30:000000",
        "-D",
        "no-swf-compress",
        "-D",
        "swf-script-timeout=5",
        "--macro",
        "addGlobalMetadata(\"flash.Boot\", \"@:build(MenuBuild.rootFields())\", false)",
    ]);
    let (ok, ult) = rodar_longo(&mut c, &logs.join("haxe.log"), "LDR Menu (haxe)");
    if !ok {
        return Err(format!("Haxe falhou: {}", ult.join(" | ")));
    }
    let swf = fs::read(menu_dir.join("menu.swf")).map_err(|e| format!("menu.swf: {e}"))?;
    let gfx = swf_para_gfx(&swf)?;
    let antes = fs::read(menu_dir.join("menu.gfx")).unwrap_or_default();
    log(format!(
        "LDR Menu: menu.gfx recompilado ({} bytes; {} o do repositorio)",
        gfx.len(),
        if antes == gfx { "igual a" } else { "diferente do" }
    ));
    fs::write(menu_dir.join("menu.gfx"), &gfx).map_err(|e| format!("menu.gfx: {e}"))?;

    // 3) o LDR Menu e a DLL que o leva para dentro do jogo
    let lrafa = zrox.join("lrafa-menu");
    let mut c = cmd(cargo);
    c.current_dir(&lrafa).args(["build", "--release", "--locked"]);
    let (ok, ult) = rodar_longo(&mut c, &logs.join("lrafa-menu.log"), "LDR Menu (cargo)");
    if !ok {
        return Err(format!("cargo (lrafa-menu) falhou: {}", ult.join(" | ")));
    }
    let mod_dll = lrafa.join(r"target\x86_64-pc-windows-msvc\release\lrafa_menu.dll");
    let mut c = cmd(cargo);
    c.current_dir(zrox.join("rafa"))
        .env("ZROX_DEFAULT_MOD", &mod_dll)
        .env("ZROX_DEFAULT_CONFIG", lrafa.join("zrox.toml"))
        .env("RUSTFLAGS", "-C target-feature=+crt-static")
        .args(["build", "--release", "--locked", "--features", "lrafa", "--target", "x86_64-pc-windows-msvc", "--target-dir", r"target\lrafa"]);
    let (ok, ult) = rodar_longo(&mut c, &logs.join("zrox-rafa.log"), "LDR Menu (cargo)");
    if !ok {
        return Err(format!("cargo (zrox-rafa) falhou: {}", ult.join(" | ")));
    }
    let menu = zrox.join(r"rafa\target\lrafa\x86_64-pc-windows-msvc\release\zrox_rafa.dll");
    let bytes = fs::read(&menu).map_err(|e| format!("zrox_rafa.dll: {e}"))?;
    if !contem(&bytes, b"victory_on_title_mapped") || !contem(&bytes, b"lrafa_menu.log") {
        return Err("zrox_rafa.dll saiu sem o LDR Menu dentro".into());
    }

    // 4) o carregador
    let carregador = compilar_carregador(&fonte.join(r"mods\rafa-loader"), &logs)?;

    // 5) mods\ldr-menu
    let out = saida(r);
    fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    fs::copy(&menu, out.join(MENU)).map_err(|e| format!("copiar {MENU}: {e}"))?;
    fs::copy(&carregador, out.join(CARREGADOR)).map_err(|e| format!("copiar {CARREGADOR}: {e}"))?;
    let info = format!(
        "{COMMIT}\n{MENU} {}\n{CARREGADOR} {}\nmenu.gfx {}\n",
        sha256(&out.join(MENU))?,
        sha256(&out.join(CARREGADOR))?,
        hex(&Sha256::digest(&gfx))
    );
    fs::write(out.join("versao.txt"), info).map_err(|e| e.to_string())?;
    log(format!("LDR Menu pronto em {}", out.display()));
    Ok(format!("LDR Menu compilado (commit {})", &COMMIT[..9]))
}

fn ultima(t: &str) -> String {
    t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string()
}

fn contem(h: &[u8], agulha: &[u8]) -> bool {
    h.windows(agulha.len()).any(|w| w == agulha)
}

/// Haxe em ferramentas\haxe (zip oficial, sha256 conferido); baixa so se faltar.
fn garantir_haxe(r: &Raiz) -> Result<PathBuf, String> {
    let dir = r.0.join(r"ferramentas\haxe");
    if let Some(h) = achar_haxe(&dir) {
        return Ok(h);
    }
    log("LDR Menu: baixando o Haxe 4.3.7 oficial...");
    let zip = std::env::temp_dir().join("rxl-haxe.zip");
    crate::runtime::baixar(HAXE_URL, &zip)?;
    let soma = sha256(&zip)?;
    if soma != HAXE_SHA256 {
        let _ = fs::remove_file(&zip);
        return Err(format!("o zip do Haxe veio com sha256 diferente ({soma}); descartado"));
    }
    crate::runtime::extrair_zip(&zip, &dir, |_| true)?;
    let _ = fs::remove_file(&zip);
    achar_haxe(&dir).ok_or("haxe.exe nao achado no zip".into())
}

fn achar_haxe(dir: &Path) -> Option<PathBuf> {
    let direto = dir.join("haxe.exe");
    if direto.is_file() {
        return Some(direto);
    }
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path().join("haxe.exe")).find(|p| p.is_file())
}

/// O swf2gfx.py do LDR Menu, em Rust: SWF sem compressao -> GFX (assinatura "GFX", ExporterInfo logo depois do
/// cabecalho e sem a cor de fundo).
pub fn swf_para_gfx(d: &[u8]) -> Result<Vec<u8>, String> {
    if d.len() < 12 || &d[..3] != b"FWS" {
        return Err("menu.swf nao e um SWF sem compressao (FWS)".into());
    }
    let nbits = (d[8] >> 3) as usize;
    let fim_cab = 8 + (5 + 4 * nbits).div_ceil(8) + 4;
    let exporter: [u8; 12] = {
        let h = ((1000u16 << 6) | 10).to_le_bytes();
        [h[0], h[1], 0x0A, 0x01, 0, 0, 0, 0, 0, 0, 0, 0]
    };
    let mut tags = Vec::new();
    let mut o = fim_cab;
    while o + 2 <= d.len() {
        let ini = o;
        let h = u16::from_le_bytes([d[o], d[o + 1]]);
        let (cod, mut tam) = (h >> 6, (h & 63) as usize);
        o += 2;
        if tam == 63 {
            if o + 4 > d.len() {
                return Err("menu.swf truncado".into());
            }
            tam = u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as usize;
            o += 4;
        }
        o += tam;
        if o > d.len() {
            return Err("menu.swf truncado".into());
        }
        if cod != 9 {
            tags.extend_from_slice(&d[ini..o]);
        }
        if cod == 0 {
            break;
        }
    }
    let mut corpo = d[8..fim_cab].to_vec();
    corpo.extend_from_slice(&exporter);
    corpo.extend_from_slice(&tags);
    let mut out = b"GFX".to_vec();
    out.push(d[3]);
    out.extend_from_slice(&((8 + corpo.len()) as u32).to_le_bytes());
    out.extend_from_slice(&corpo);
    Ok(out)
}

/// rafa_loader.c com o cl/ml64 do VS Build Tools. O codigo do Rafa fica como esta: so o bloco do asm inline do
/// GCC vai para dentro de #ifdef __GNUC__, numa copia em dados\ldr-menu\carregador.
pub fn compilar_carregador(dir: &Path, logs: &Path) -> Result<PathBuf, String> {
    let c = fs::read_to_string(dir.join("rafa_loader.c")).map_err(|e| format!("rafa_loader.c: {e}"))?;
    let (c_msvc, nomes) = adaptar_carregador(&c)?;
    let b = logs.join("carregador");
    let _ = fs::remove_dir_all(&b);
    fs::create_dir_all(&b).map_err(|e| e.to_string())?;
    fs::write(b.join("rafa_loader_msvc.c"), c_msvc).map_err(|e| e.to_string())?;
    fs::write(b.join("rafa_stubs.asm"), stubs_asm(&nomes)).map_err(|e| e.to_string())?;
    fs::copy(dir.join("rafa_loader.def"), b.join("rafa_loader.def")).map_err(|e| format!("rafa_loader.def: {e}"))?;
    let vs = crate::deps::achar_vs_cpp().ok_or("VS Build Tools com C++ nao encontrado")?;
    let vcvars = Path::new(&vs).join(r"VC\Auxiliary\Build\vcvars64.bat");
    let script = format!(
        "@echo off\r\ncall \"{}\" >nul || exit /b 1\r\n\
         ml64 /nologo /c /Fo rafa_stubs.obj rafa_stubs.asm || exit /b 1\r\n\
         cl /nologo /O2 /W3 /utf-8 /D_CRT_SECURE_NO_WARNINGS /DUNICODE /D_UNICODE /LD rafa_loader_msvc.c rafa_stubs.obj \
         /link /DEF:rafa_loader.def /OUT:{CARREGADOR} shell32.lib psapi.lib || exit /b 1\r\n",
        vcvars.display()
    );
    fs::write(b.join("compilar.cmd"), script).map_err(|e| e.to_string())?;
    let mut c = Command::new("cmd.exe");
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.current_dir(&b).args(["/d", "/c", "compilar.cmd"]);
    let (ok, ult) = rodar_longo(&mut c, &logs.join("carregador.log"), "LDR Menu (cl)");
    let dll = b.join(CARREGADOR);
    if !ok || !dll.is_file() {
        return Err(format!("o carregador nao compilou: {}", ult.join(" | ")));
    }
    Ok(dll)
}

/// Copia do rafa_loader.c para o MSVC e a lista das funcoes do d3dcompiler que ele repassa.
pub fn adaptar_carregador(c: &str) -> Result<(String, Vec<String>), String> {
    let c = c.replace("\r\n", "\n");
    let mut l: Vec<String> = c.split('\n').map(String::from).collect();
    let i: Vec<usize> = l.iter().enumerate().filter(|(_, x)| x.contains("__attribute__((naked))")).map(|(i, _)| i).collect();
    let [i] = i[..] else { return Err("rafa_loader.c mudou: nao achei o bloco do asm (revise o codigo novo)".into()) };
    if i == 0 || !l[i - 1].starts_with("#define X(name)") || l.get(i + 1).map(String::as_str) != Some("D3D_EXPORTS(X)") || l.get(i + 2).map(String::as_str) != Some("#undef X") {
        return Err("rafa_loader.c mudou em volta do asm (revise o codigo novo)".into());
    }
    l.insert(i + 3, "#endif /* RuntimeXbox: no MSVC os saltos vem do rafa_stubs.asm */".into());
    l.insert(i - 1, "#ifdef __GNUC__".into());
    let ini = c.find("#define D3D_EXPORTS(X)").ok_or("rafa_loader.c sem D3D_EXPORTS")?;
    let bloco = &c[ini..];
    let bloco = &bloco[..bloco.find("\n\n").unwrap_or(bloco.len())];
    let mut nomes = Vec::new();
    for parte in bloco.split("X(").skip(1) {
        let n: String = parte.chars().take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_').collect();
        if !n.is_empty() {
            nomes.push(n);
        }
    }
    if nomes.len() < 10 || !nomes.iter().any(|n| n == "D3DCompile") {
        return Err(format!("lista de funcoes do carregador estranha ({} nomes)", nomes.len()));
    }
    Ok((l.join("\n"), nomes))
}

fn stubs_asm(nomes: &[String]) -> String {
    let mut a = String::from("; gerado pelo RuntimeXbox: salta para o d3dcompiler_47 do Windows (p_* vem do rafa_loader.c)\r\n");
    for n in nomes {
        a += &format!("EXTERN p_{n}:QWORD\r\n");
    }
    a += "_TEXT SEGMENT\r\n";
    for n in nomes {
        a += &format!("{n} PROC\r\n    jmp QWORD PTR [p_{n}]\r\n{n} ENDP\r\n");
    }
    a + "_TEXT ENDS\r\nEND\r\n"
}

/// O zrox.toml ao lado do .exe do port (o Z-ROX le por cima do embutido): idioma e o F8 livre para a camera do larp.
const ZROX_TOML: &str = "# Gravado pelo RuntimeXbox a cada jogo com o LDR Menu ligado.\r\n\
[keys]\r\n\
# F8 e a camera do carro no larp: o \"nunca procurado\" fica sem atalho (continua no menu).\r\n\
never_wanted = \"none\"\r\n\
\r\n\
[mod]\r\n\
idioma = \"pt\"\r\n";

/// Antes de abrir o jogo: poe ou tira o LDR Menu do port e devolve as variaveis para o carregador.
pub fn aplicar(port: &Port, r: &Raiz, jogo: &Path, ligado: bool) -> Result<Vec<(&'static str, String)>, String> {
    let bin = port.exe_instalado(r).parent().map(Path::to_path_buf).ok_or("port sem pasta")?;
    let no_port = bin.join(CARREGADOR);
    let nosso = saida(r).join(CARREGADOR);
    if !ligado {
        // so tira o que e nosso (mesmo sha256 do compilado aqui)
        if no_port.is_file() && nosso.is_file() && sha256(&no_port).ok() == sha256(&nosso).ok() {
            fs::remove_file(&no_port).map_err(|e| format!("tirar {}: {e}", no_port.display()))?;
            log(format!("LDR Menu desligado: {} removido", no_port.display()));
        }
        return Ok(vec![("LAUNCHERDORAFA_MODS", "0".into())]);
    }
    if pronto(r).is_none() {
        return Err("LDR Menu ligado, mas ainda nao compilado: aba Co-op > Preparar o LDR Menu".into());
    }
    let jogo_dir = jogo.parent().ok_or("pasta do jogo")?;
    let zdir = jogo_dir.join("zrox");
    fs::create_dir_all(&zdir).map_err(|e| format!("{}: {e}", zdir.display()))?;
    copiar_se_mudou(&saida(r).join(MENU), &zdir.join(MENU))?;
    copiar_se_mudou(&nosso, &no_port)?;
    let toml = bin.join("zrox.toml");
    if fs::read_to_string(&toml).ok().as_deref() != Some(ZROX_TOML) {
        fs::write(&toml, ZROX_TOML).map_err(|e| format!("{}: {e}", toml.display()))?;
    }
    log(format!("LDR Menu ligado em {} (F4 ou RB + seta esquerda no jogo)", port.nome));
    Ok(vec![("LAUNCHERDORAFA_MODS", "1".into()), ("LAUNCHERDORAFA_MODMENU", "lrafa".into())])
}

fn copiar_se_mudou(de: &Path, para: &Path) -> Result<(), String> {
    if para.is_file() && sha256(de).ok() == sha256(para).ok() {
        return Ok(());
    }
    fs::copy(de, para).map(|_| ()).map_err(|e| format!("copiar para {}: {e}", para.display()))
}

#[cfg(test)]
mod testes {
    use super::*;

    const TRECHO: &str = "#define D3D_EXPORTS(X)   \\\r\n    X(D3DAssemble) X(D3DCompile) X(D3DCompile2) X(D3DCompileFromFile) X(D3DCompressShaders) X(D3DCreateBlob) \\\r\n    X(D3DCreateLinker) X(D3DDisassemble) X(D3DReflect) X(D3DStripShader) X(DebugSetMute)\r\n\r\n\
/* x */\r\n#define X(name) void *p_##name;\r\nD3D_EXPORTS(X)\r\n#undef X\r\n\r\n\
#define X(name)    \\\r\n    __attribute__((naked)) void name(void) { __asm__(\"jmp *p_\" #name \"(%rip)\"); }\r\nD3D_EXPORTS(X)\r\n#undef X\r\n";

    #[test]
    fn carregador_adaptado_para_msvc() {
        let (c, nomes) = adaptar_carregador(TRECHO).unwrap();
        assert_eq!(nomes.first().map(String::as_str), Some("D3DAssemble"));
        assert_eq!(nomes.len(), 11);
        let gnuc = c.find("#ifdef __GNUC__").unwrap();
        let naked = c.find("__attribute__((naked))").unwrap();
        let endif = c.find("#endif").unwrap();
        assert!(gnuc < naked && naked < endif);
        // a declaracao dos ponteiros p_* continua fora do #ifdef
        assert!(c.find("void *p_##name;").unwrap() < gnuc);
        let asm = stubs_asm(&nomes);
        assert!(asm.contains("D3DCompile PROC\r\n    jmp QWORD PTR [p_D3DCompile]"));
    }

    #[test]
    fn carregador_mudado_e_recusado() {
        assert!(adaptar_carregador("int main(){}").is_err());
    }

    #[test]
    fn swf_vira_gfx() {
        // cabecalho: FWS, versao 10, tamanho, RECT com nbits=0 (1 byte), frame rate (2), frames (2)
        let mut swf = b"FWS\x0a\0\0\0\0".to_vec();
        swf.push(0); // RECT nbits 0
        swf.extend_from_slice(&[0, 30, 1, 0]);
        swf.extend_from_slice(&((9u16 << 6) | 3).to_le_bytes()); // SetBackgroundColor (sai)
        swf.extend_from_slice(&[1, 2, 3]);
        swf.extend_from_slice(&((1u16 << 6) | 0).to_le_bytes()); // ShowFrame
        swf.extend_from_slice(&[0, 0]); // End
        let tam = swf.len() as u32;
        swf[4..8].copy_from_slice(&tam.to_le_bytes());
        let g = swf_para_gfx(&swf).unwrap();
        assert_eq!(&g[..4], b"GFX\x0a");
        assert_eq!(u32::from_le_bytes([g[4], g[5], g[6], g[7]]) as usize, g.len());
        assert!(!g.windows(3).any(|w| w == [1, 2, 3]));
        // menu.swf de verdade (se der: RXL_TESTE_SWF=menu.swf e RXL_TESTE_GFX=menu.gfx do repositorio)
        if let (Ok(s), Ok(gf)) = (std::env::var("RXL_TESTE_SWF"), std::env::var("RXL_TESTE_GFX")) {
            assert_eq!(swf_para_gfx(&fs::read(s).unwrap()).unwrap(), fs::read(gf).unwrap());
        }
    }
}

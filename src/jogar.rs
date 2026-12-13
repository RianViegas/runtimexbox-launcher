//! Jogar: saves, variaveis do port, tela cheia (borderless exata), cursor escondido sem mexer o mouse,
//! tela acordada e medicao de fps enquanto o jogo roda.
use crate::config::{Config, Port, Raiz};
use crate::util::{self, log};
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Abre o jogo e bloqueia ate ele fechar.
pub fn jogar(cfg: &Config, port: &Port, raiz: &Raiz, presentmon: Option<&Path>) -> Result<(), String> {
    let jogo = cfg.jogo(raiz).ok_or("jogo nao definido: preencha 'jogo' no launcher.toml ou config\\jogo-exe.txt")?;
    if !jogo.is_file() {
        return Err(format!("jogo nao encontrado: {}", jogo.display()));
    }
    let exe = port.exe_instalado(raiz);
    if !exe.is_file() {
        return Err(format!("{} ainda nao instalado (verifique as atualizacoes)", port.nome));
    }
    if crate::ports::jogo_aberto(port) {
        return Err("o jogo ja esta aberto".into());
    }
    // Frame gen ligado sem o Streamline: busca antes de abrir (uma vez; depois copia do cache).
    if crate::runtime::precisa_streamline(port) && !crate::runtime::tem_streamline(port, raiz) {
        log("frame gen ligado e sem o Streamline: preparando (NVIDIA, assinatura conferida)...");
        crate::runtime::garantir(cfg, port, raiz, false);
        if !crate::runtime::tem_streamline(port, raiz) {
            log("Streamline indisponivel: o jogo abre sem frame gen");
        }
    }
    let dados = port.pasta_dados(raiz);
    let _ = fs::create_dir_all(&dados);
    if let Some(s) = &port.saves {
        saves_antes(port, s, raiz, &jogo);
    }

    let mut c = util::cmd(&exe);
    c.current_dir(exe.parent().unwrap());
    let mut args: Vec<String> = port.args.iter().map(|a| port.expandir(a, raiz, Some(&jogo))).collect();
    // Series S ou X escolhido em Configuracoes do jogo: troca o valor de --console (ou acrescenta).
    if let (true, Some(a)) = (port.usa_larp(), &port.ajustes) {
        if matches!(a.console.as_str(), "series-x" | "series-s") {
            match args.iter().position(|x| x == "--console") {
                Some(i) if i + 1 < args.len() => args[i + 1] = a.console.clone(),
                Some(_) => args.push(a.console.clone()),
                None if args.first().map(String::as_str) == Some("run") => args.extend(["--console".into(), a.console.clone()]),
                None => {}
            }
        }
    }
    c.args(&args);
    for (k, v) in &port.env {
        c.env(k, port.expandir(v, raiz, Some(&jogo)));
    }
    // Configuracoes do jogo ([port.ajustes]) por cima de [port.env]; sem elas migramos o env.
    // (tela cheia sem fresta = borderless do tamanho exato do monitor).
    let aj = port.ajustes_efetivos();
    if port.usa_larp() {
        for (k, v) in aj.variaveis() {
            c.env(k, v);
        }
    }
    // LDR Menu (co-op): poe ou tira do port; sem ele compilado, o jogo abre sem o mod.
    if port.usa_larp() {
        match crate::ldr::aplicar(port, raiz, &jogo, aj.ldr_menu) {
            Ok(vars) => {
                for (k, v) in vars {
                    c.env(k, v);
                }
            }
            Err(e) => {
                log(format!("LDR Menu: {e}; o jogo abre sem ele"));
                c.env("LAUNCHERDORAFA_MODS", "0");
            }
        }
    }
    let log_run = dados.join("ultimo-run.log");
    let saida = fs::File::create(&log_run).map_err(|e| e.to_string())?;
    let erro = saida.try_clone().map_err(|e| e.to_string())?;
    c.stdout(Stdio::from(saida)).stderr(Stdio::from(erro)).stdin(Stdio::null());
    let _ = fs::write(raiz.0.join(r"config\fonte-ativa.txt"), &port.id);

    let medicao = if cfg.medir_fps { presentmon.and_then(|pm| crate::fps::iniciar(pm, raiz, port)) } else { None };
    log(format!("jogando {} ({})", port.nome, exe.display()));
    let inicio = Instant::now();
    let mut filho = c.spawn().map_err(|e| format!("nao abriu {}: {e}", exe.display()))?;

    let fim = Arc::new(AtomicBool::new(false));
    let vigia = {
        let fim = fim.clone();
        let procs: Vec<String> = port.processos.iter().map(|p| p.to_ascii_lowercase()).collect();
        let seg = if aj.esconder_mouse { cfg.esconder_cursor_seg } else { 0 };
        let acordada = aj.tela_acordada;
        std::thread::spawn(move || vigiar(fim, procs, seg, acordada))
    };
    let status = filho.wait();
    fim.store(true, Ordering::SeqCst);
    let _ = vigia.join();
    cursor::mostrar();
    let min = inicio.elapsed().as_secs() / 60;
    log(format!("{} fechou ({:?}) depois de {min} min; log em {}", port.nome, status.ok().and_then(|s| s.code()), log_run.display()));

    if let Some(m) = medicao {
        crate::fps::parar(m, raiz, port);
    }
    if let Some(s) = &port.saves {
        saves_depois(port, s, raiz, &jogo);
    }
    Ok(())
}

/// Enquanto o jogo roda: tela e PC acordados; cursor some depois de `seg` segundos sem mexer o mouse
/// com o jogo em primeiro plano (jogando no controle) e volta assim que o mouse mexe.
fn vigiar(fim: Arc<AtomicBool>, procs: Vec<String>, seg: u64, acordada: bool) {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let manter = || {
        if acordada {
            unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        }
    };
    manter();
    let mut ultimo = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut ultimo) };
    let mut mexeu = Instant::now();
    let mut escondido = false;
    let mut renovar = Instant::now();
    while !fim.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
        let mut p = POINT { x: 0, y: 0 };
        unsafe { GetCursorPos(&mut p) };
        if p.x != ultimo.x || p.y != ultimo.y {
            ultimo = p;
            mexeu = Instant::now();
            if escondido {
                cursor::mostrar();
                escondido = false;
            }
        } else if seg > 0 && !escondido && mexeu.elapsed() >= Duration::from_secs(seg) && jogo_em_primeiro_plano(&procs) {
            cursor::esconder();
            escondido = true;
            // GetCursorPos pode variar 1 px ao trocar o cursor: recomeca a referencia
            unsafe { GetCursorPos(&mut ultimo) };
        }
        if renovar.elapsed() > Duration::from_secs(30) {
            manter();
            renovar = Instant::now();
        }
    }
    if escondido {
        cursor::mostrar();
    }
    unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
}

fn jogo_em_primeiro_plano(procs: &[String]) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return false;
        }
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut n) != 0;
        CloseHandle(p);
        if !ok {
            return false;
        }
        let nome = String::from_utf16_lossy(&buf[..n as usize]).to_ascii_lowercase();
        let arq = nome.rsplit('\\').next().unwrap_or("").to_string();
        procs.iter().any(|x| *x == arq)
    }
}

/// Cursor do sistema trocado por um transparente (vale para todas as janelas) e restaurado depois.
pub mod cursor {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateCursor, OCR_APPSTARTING, OCR_CROSS, OCR_HAND, OCR_IBEAM, OCR_NO, OCR_NORMAL, OCR_SIZEALL, OCR_SIZENESW,
        OCR_SIZENS, OCR_SIZENWSE, OCR_SIZEWE, OCR_UP, OCR_WAIT, SPI_SETCURSORS, SetSystemCursor, SystemParametersInfoW,
    };

    pub fn esconder() {
        let e = [0xFFu8; 128];
        let x = [0u8; 128];
        for id in [
            OCR_NORMAL, OCR_IBEAM, OCR_WAIT, OCR_CROSS, OCR_UP, OCR_SIZENWSE, OCR_SIZENESW, OCR_SIZEWE, OCR_SIZENS,
            OCR_SIZEALL, OCR_NO, OCR_HAND, OCR_APPSTARTING,
        ] {
            unsafe {
                let c = CreateCursor(std::ptr::null_mut(), 0, 0, 32, 32, e.as_ptr() as _, x.as_ptr() as _);
                if !c.is_null() {
                    SetSystemCursor(c, id);
                }
            }
        }
    }

    /// Recarrega os cursores do usuario (tambem usado ao abrir o launcher, por seguranca).
    pub fn mostrar() {
        unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0) };
    }
}

// ------------------------------------------------------------------ saves

fn pasta_save(p: &Path, sub: &str) -> std::path::PathBuf {
    p.join(sub)
}

fn saves_antes(port: &Port, s: &crate::config::Saves, raiz: &Raiz, jogo: &Path) {
    let meu = pasta_save(Path::new(&port.expandir(&s.pasta, raiz, Some(jogo))), &s.sub);
    if meu.is_dir() {
        let bk = raiz.dados().join("backup-saves").join(format!("{}-{}", port.id, util::carimbo()));
        match util::copiar_pasta(&meu, &bk) {
            Ok(()) => log(format!("saves de {} com backup em {}", port.nome, bk.display())),
            Err(e) => log(format!("backup dos saves falhou: {e}")),
        }
    }
    for de in &s.importar_de {
        let origem = pasta_save(Path::new(&port.expandir(de, raiz, Some(jogo))), &s.sub);
        trazer(&origem, &meu, de, &raiz.dados().join("backup-saves").join(format!("substituidos-{}", util::carimbo())));
    }
}

fn saves_depois(port: &Port, s: &crate::config::Saves, raiz: &Raiz, jogo: &Path) {
    let meu = pasta_save(Path::new(&port.expandir(&s.pasta, raiz, Some(jogo))), &s.sub);
    for para in &s.devolver_para {
        let alvo = pasta_save(Path::new(&port.expandir(para, raiz, Some(jogo))), &s.sub);
        trazer(&meu, &alvo, &port.nome, &raiz.dados().join("backup-saves").join(format!("substituidos-{}", util::carimbo())));
    }
}

/// Copia cada slot SARC* de `de` para `para` quando o de origem e mais novo (como o Iniciar-Larp fazia).
fn trazer(de: &Path, para: &Path, nome: &str, bk: &Path) {
    let Ok(rd) = fs::read_dir(de) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if !n.starts_with("SARC") || !e.path().is_dir() {
            continue;
        }
        let alvo = para.join(&n);
        if util::ultima_escrita(&e.path()) > util::ultima_escrita(&alvo) {
            let _ = fs::create_dir_all(para);
            if alvo.is_dir() {
                // backup do slot que vai ser substituido
                if util::copiar_pasta(&alvo, &bk.join(&n)).is_err() {
                    log(format!("save {n}: backup falhou; nao substituido"));
                    continue;
                }
                let _ = fs::remove_dir_all(&alvo);
            }
            match util::copiar_pasta(&e.path(), &alvo) {
                Ok(()) => log(format!("save {n} veio de {nome}")),
                Err(err) => log(format!("save {n} de {nome} falhou: {err}")),
            }
        }
    }
}

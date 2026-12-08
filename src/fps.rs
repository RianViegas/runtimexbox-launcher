//! FPS das partidas com o PresentMon (Intel): cada partida vira dados\fps\partida-*.csv
//! e uma linha em dados\fps\historico.csv (o mesmo arquivo do Painel antigo).
use crate::config::{Port, Raiz};
use crate::util::{self, cmd, log};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const SESSAO: &str = "RuntimeXboxFps";

pub struct Medicao {
    pm: PathBuf,
    filho: std::process::Child,
    csv: PathBuf,
    inicio: String,
}

pub fn iniciar(pm: &Path, raiz: &Raiz, port: &Port) -> Option<Medicao> {
    let dir = raiz.dados().join("fps");
    let _ = fs::create_dir_all(&dir);
    let c = util::carimbo().replace('-', "");
    let csv = dir.join(format!("partida-{}-{}00.csv", &c[..8], &c[8..]));
    let mut k = cmd(pm);
    for p in &port.processos {
        k.args(["--process_name", p]);
    }
    k.arg("--output_file").arg(&csv).args(["--session_name", SESSAO, "--stop_existing_session", "--no_console_stats"]);
    match k.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn() {
        Ok(filho) => Some(Medicao { pm: pm.to_path_buf(), filho, csv, inicio: util::agora()[..16].to_string() }),
        Err(e) => {
            log(format!("fps: PresentMon nao abriu ({e})"));
            None
        }
    }
}

pub fn parar(mut m: Medicao, raiz: &Raiz, port: &Port) {
    let _ = util::rodar(cmd(&m.pm).args(["--session_name", SESSAO, "--terminate_existing_session"]));
    for _ in 0..50 {
        if m.filho.try_wait().ok().flatten().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let _ = m.filho.kill();
    let Ok(txt) = fs::read_to_string(&m.csv) else {
        log("fps: sem dados (o jogo chegou a mostrar quadros?)");
        return;
    };
    let mut linhas = txt.lines();
    let cab: Vec<&str> = linhas.next().unwrap_or("").split(',').collect();
    let col = |n: &str| cab.iter().position(|c| c.trim() == n);
    let (Some(ca), Some(cp)) = (col("Application"), col("MsBetweenPresents").or(col("FrameTime"))) else {
        log("fps: CSV do PresentMon sem as colunas esperadas");
        return;
    };
    let cd = col("MsBetweenDisplayChange");
    let procs: Vec<String> = port.processos.iter().map(|p| p.to_ascii_lowercase()).collect();
    // Conta so o processo que mais apresentou quadros (o jogo).
    let mut por_app: std::collections::BTreeMap<String, (Vec<f64>, Vec<f64>)> = Default::default();
    for l in linhas {
        let v: Vec<&str> = l.split(',').collect();
        let Some(app) = v.get(ca).map(|s| s.to_ascii_lowercase()) else { continue };
        if !procs.contains(&app) {
            continue;
        }
        let e = por_app.entry(app).or_default();
        if let Some(x) = v.get(cp).and_then(|s| s.parse::<f64>().ok()).filter(|x| *x > 0.0 && *x < 5000.0) {
            e.0.push(x);
        }
        if let Some(x) = cd.and_then(|i| v.get(i)).and_then(|s| s.parse::<f64>().ok()).filter(|x| *x > 0.0 && *x < 5000.0) {
            e.1.push(x);
        }
    }
    let Some((_, (jogo, tela))) = por_app.into_iter().max_by_key(|(_, (j, _))| j.len()) else {
        log("fps: nenhum quadro do jogo");
        return;
    };
    if jogo.len() < 100 {
        log(format!("fps: partida curta demais ({} quadros)", jogo.len()));
        return;
    }
    // Descarta o primeiro minuto (carregamento) quando a partida passa de 3 minutos.
    let total: f64 = jogo.iter().sum();
    let mut corte = 0;
    if total > 180_000.0 {
        let mut acc = 0.0;
        while corte < jogo.len() && acc < 60_000.0 {
            acc += jogo[corte];
            corte += 1;
        }
    }
    let sj = stats(&jogo[corte..]);
    let st = (tela.len() >= 100).then(|| stats(&tela));
    let commit = crate::config::ler_estado(raiz).ports.get(&port.id).map(|e| crate::ports::curto(&e.commit).to_string()).unwrap_or_default();
    let hist = raiz.dados().join(r"fps\historico.csv");
    let novo = !hist.exists();
    let v = |x: f64| format!("{x:.1}").replace('.', ",");
    let linha = format!(
        "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\"",
        m.inicio,
        port.id,
        commit,
        "launcher",
        v(sj.minutos),
        v(sj.media),
        v(sj.mediana),
        v(sj.low1),
        st.as_ref().map(|s| v(s.media)).unwrap_or_default(),
        jogo.len(),
        m.csv.file_name().unwrap().to_string_lossy()
    );
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&hist) {
        if novo {
            let _ = writeln!(f, "\"data\",\"fork\",\"commit\",\"perfil\",\"minutos\",\"fps_medio\",\"fps_mediana\",\"fps_1low\",\"fps_tela\",\"quadros\",\"arquivo\"");
        }
        let _ = writeln!(f, "{linha}");
    }
    log(format!(
        "FPS desta partida ({}): media {:.1} | mediana {:.1} | 1% low {:.1}{} | {:.1} min",
        port.nome,
        sj.media,
        sj.mediana,
        sj.low1,
        st.map(|s| format!(" | na tela {:.1}", s.media)).unwrap_or_default(),
        sj.minutos
    ));
}

struct Stats {
    media: f64,
    mediana: f64,
    low1: f64,
    minutos: f64,
}

fn stats(ms: &[f64]) -> Stats {
    let mut o = ms.to_vec();
    o.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let soma: f64 = ms.iter().sum();
    Stats {
        media: 1000.0 * ms.len() as f64 / soma,
        mediana: 1000.0 / o[o.len() / 2],
        low1: 1000.0 / o[((o.len() as f64 * 0.99).floor() as usize).min(o.len() - 1)],
        minutos: soma / 60_000.0,
    }
}

/// Uma linha do historico para a tela.
#[derive(Clone, Debug)]
pub struct Partida {
    pub data: String,
    pub fork: String,
    pub perfil: String,
    pub minutos: String,
    pub media: String,
    pub low: String,
    pub tela: String,
}

pub fn historico(raiz: &Raiz) -> Vec<Partida> {
    let Ok(txt) = fs::read_to_string(raiz.dados().join(r"fps\historico.csv")) else { return vec![] };
    txt.lines()
        .skip(1)
        .filter_map(|l| {
            let c = campos_csv(l);
            (c.len() >= 9).then(|| Partida {
                data: c[0].clone(),
                fork: c[1].clone(),
                perfil: c[3].trim().to_string(),
                minutos: c[4].clone(),
                media: c[5].clone(),
                low: c[7].clone(),
                tela: c[8].clone(),
            })
        })
        .collect()
}

fn campos_csv(l: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut atual = String::new();
    let mut aspas = false;
    let mut it = l.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(ch) = it.next() {
        match ch {
            '"' if aspas && it.peek() == Some(&'"') => {
                atual.push('"');
                it.next();
            }
            '"' => aspas = !aspas,
            ',' if !aspas => v.push(std::mem::take(&mut atual)),
            _ => atual.push(ch),
        }
    }
    v.push(atual);
    v
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn csv() {
        let c = campos_csv(r#""2026-12-03 07:48","VIctory-NVIDIA","b97efa76"," ","187,4","49,9","73,7","9,5","46,9","567515","x.csv""#);
        assert_eq!(c.len(), 11);
        assert_eq!(c[5], "49,9");
        let s = stats(&[10.0; 200]);
        assert!((s.media - 100.0).abs() < 0.01);
    }
}

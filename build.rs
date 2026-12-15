// Embute o icone (se existir) e o commit do proprio launcher no executavel.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=RXL_ICONE");
    println!("cargo:rerun-if-changed=recursos/icone.ico");
    println!("cargo:rerun-if-changed=.git/HEAD");
    // HEAD so muda de conteudo ao trocar de ramo; o log muda a cada commit/checkout.
    println!("cargo:rerun-if-changed=.git/logs/HEAD");

    let commit = Command::new("git")
        .args(["rev-parse", "--short=9", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "local".into());
    println!("cargo:rustc-env=RXL_COMMIT={commit}");

    // Imagens padrao do repositorio (personalizar\icone e personalizar\fundo): vao embutidas no exe.
    // No PC, raiz\personalizar continua tendo prioridade sobre elas.
    println!("cargo:rerun-if-changed=personalizar");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ic_repo = escolher(&PathBuf::from(r"personalizar\icone"), &["ico", "png"]);
    let fu_repo = escolher(&PathBuf::from(r"personalizar\fundo"), &["png", "jpg", "jpeg", "ico"]);
    for (arq, nome) in [(&ic_repo, "padrao-icone.bin"), (&fu_repo, "padrao-fundo.bin")] {
        let bytes = arq.as_ref().map(|p| std::fs::read(p).expect("ler imagem padrao")).unwrap_or_default();
        std::fs::write(out.join(nome), bytes).expect("gravar imagem padrao");
    }

    // Ordem do icone do exe: personalizar\icone do repositorio, RXL_ICONE, recursos\icone.ico (fora do repo), neutro.
    let icone = match &ic_repo {
        Some(p) if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) => {
            let ico = out.join("icone-repo.ico");
            png_para_ico(p, &ico);
            ico
        }
        Some(p) => p.clone(),
        None => std::env::var_os("RXL_ICONE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("recursos").join("icone.ico")),
    };
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        if icone.is_file() {
            res.set_icon(&icone.to_string_lossy());
        } else {
            // Sem o logo (ex.: build do release no GitHub): icone neutro desenhado aqui, sem arquivo no repositorio.
            let neutro = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("icone-neutro.ico");
            std::fs::write(&neutro, icone_neutro()).expect("gravar icone neutro");
            res.set_icon(&neutro.to_string_lossy());
        }
        res.set("ProductName", "Runtime Xbox");
        res.set("FileDescription", "Runtime Xbox - launcher dos ports de GTA VI");
        if let Err(e) = res.compile() {
            println!("cargo:warning=recurso do Windows nao embutido: {e}");
        }
    }
}

/// Primeiro arquivo (ordem alfabetica) da pasta com uma das extensoes.
fn escolher(pasta: &std::path::Path, exts: &[&str]) -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(pasta)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e))))
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v.into_iter().next()
}

/// PNG -> ICO com 16..256 px, centralizado em fundo transparente (igual ao personalizar.rs).
fn png_para_ico(orig: &std::path::Path, destino: &std::path::Path) {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let img = image::open(orig).expect("abrir icone png do repositorio");
    let quadros: Vec<IcoFrame> = [16u32, 24, 32, 48, 64, 128, 256]
        .iter()
        .map(|&t| {
            let r = img.resize(t, t, image::imageops::FilterType::Lanczos3).to_rgba8();
            let mut q = image::RgbaImage::new(t, t);
            image::imageops::overlay(&mut q, &r, ((t - r.width()) / 2) as i64, ((t - r.height()) / 2) as i64);
            IcoFrame::as_png(q.as_raw(), t, t, image::ExtendedColorType::Rgba8).expect("quadro do ico")
        })
        .collect();
    IcoEncoder::new(std::fs::File::create(destino).expect("criar ico")).encode_images(&quadros).expect("gravar ico");
}

/// ICO com BMP 32 bits (16..256 px): quadrado arredondado em gradiente rosa->laranja com um "play" branco.
fn icone_neutro() -> Vec<u8> {
    let tamanhos = [16u32, 24, 32, 48, 64, 256];
    let imagens: Vec<Vec<u8>> = tamanhos.iter().map(|&n| bmp(n)).collect();
    let mut o = vec![0, 0, 1, 0, tamanhos.len() as u8, 0];
    let mut desloc = 6 + 16 * tamanhos.len() as u32;
    for (n, img) in tamanhos.iter().zip(&imagens) {
        let b = if *n >= 256 { 0 } else { *n as u8 };
        o.extend([b, b, 0, 0, 1, 0, 32, 0]);
        o.extend((img.len() as u32).to_le_bytes());
        o.extend(desloc.to_le_bytes());
        desloc += img.len() as u32;
    }
    for img in imagens {
        o.extend(img);
    }
    o
}

fn bmp(n: u32) -> Vec<u8> {
    let mut o = Vec::new();
    let mascara = n.div_ceil(32) * 4 * n;
    for v in [40u32, n, n * 2] {
        o.extend(v.to_le_bytes());
    }
    o.extend(1u16.to_le_bytes());
    o.extend(32u16.to_le_bytes());
    for v in [0u32, n * n * 4 + mascara, 0, 0, 0, 0] {
        o.extend(v.to_le_bytes());
    }
    let f = n as f32;
    let (raio, borda) = (f * 0.22, f * 0.04);
    // triangulo do play
    let (ax, ay, bx, by, cx, cy) = (f * 0.38, f * 0.28, f * 0.38, f * 0.72, f * 0.74, f * 0.5);
    let ss = 4; // superamostragem para bordas suaves
    for y in (0..n).rev() {
        for x in 0..n {
            let (mut cobre, mut branco) = (0.0f32, 0.0f32);
            for sy in 0..ss {
                for sx in 0..ss {
                    let px = x as f32 + (sx as f32 + 0.5) / ss as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / ss as f32;
                    // distancia ao quadrado arredondado
                    let qx = (px - f / 2.0).abs() - (f / 2.0 - borda - raio);
                    let qy = (py - f / 2.0).abs() - (f / 2.0 - borda - raio);
                    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - raio;
                    if d <= 0.0 {
                        cobre += 1.0;
                        let lado = |x1: f32, y1: f32, x2: f32, y2: f32| (x2 - x1) * (py - y1) - (y2 - y1) * (px - x1);
                        let (s1, s2, s3) = (lado(ax, ay, bx, by), lado(bx, by, cx, cy), lado(cx, cy, ax, ay));
                        if (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0) || (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) {
                            branco += 1.0;
                        }
                    }
                }
            }
            let total = (ss * ss) as f32;
            let t = ((x + y) as f32 / (2.0 * f)).clamp(0.0, 1.0);
            let fundo = [0x6D as f32 * (1.0 - t) + 0x3D as f32 * t, 0x2A as f32 * (1.0 - t) + 0x8F as f32 * t, 255.0]; // B, G, R
            let w = if cobre > 0.0 { branco / cobre } else { 0.0 };
            let a = cobre / total;
            for c in fundo {
                o.push((c * (1.0 - w) + 255.0 * w) as u8);
            }
            o.push((a * 255.0) as u8);
        }
    }
    o.extend(std::iter::repeat_n(0u8, mascara as usize));
    o
}

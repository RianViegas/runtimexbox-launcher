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

    // O icone (logo de terceiros) fica fora do repositorio: recursos\icone.ico ou RXL_ICONE.
    let icone = std::env::var_os("RXL_ICONE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("recursos").join("icone.ico"));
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

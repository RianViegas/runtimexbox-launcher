//! Pastas de personalizacao: personalizar\icone e personalizar\fundo, dentro da raiz.
//! O usuario solta um .png ou .ico (o fundo tambem aceita .jpg) e o launcher usa sozinho:
//! icone na marca da tela, na janela, nos atalhos e no exe recompilado; fundo como padrao da tela inicial.

use crate::config::Raiz;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const LEIA_ICONE: &str = "Coloque aqui um arquivo .png ou .ico (quadrado, 256x256 ou maior).\r\n\
Ele vira o icone do launcher: ao lado do nome Runtime Xbox, na janela, na barra de tarefas e nos atalhos.\r\n\
Se houver mais de um, vale o primeiro em ordem alfabetica. Sem arquivo, volta o selo RX.\r\n";
const LEIA_FUNDO: &str = "Coloque aqui um arquivo .png, .jpg ou .ico (1920x1080 ou maior).\r\n\
Ele vira o fundo padrao da tela inicial. Se houver mais de um, vale o primeiro em ordem alfabetica.\r\n\
Sem arquivo, volta a cena animada.\r\n";

pub fn pasta_icone(raiz: &Raiz) -> PathBuf {
    raiz.0.join(r"personalizar\icone")
}
pub fn pasta_fundo(raiz: &Raiz) -> PathBuf {
    raiz.0.join(r"personalizar\fundo")
}
/// .ico gerado a partir do icone escolhido (usado por janela, atalhos e compilacao).
pub fn ico_gerado(raiz: &Raiz) -> PathBuf {
    raiz.dados().join("icone-personalizado.ico")
}

/// Cria as pastas (com um LEIA-ME) e leva o fundo antigo (dados\fundo.*) para a pasta nova.
pub fn preparar(raiz: &Raiz) {
    for (p, leia) in [(pasta_icone(raiz), LEIA_ICONE), (pasta_fundo(raiz), LEIA_FUNDO)] {
        if std::fs::create_dir_all(&p).is_ok() && !p.join("LEIA-ME.txt").exists() {
            let _ = std::fs::write(p.join("LEIA-ME.txt"), leia);
        }
    }
    if escolher(&pasta_fundo(raiz), &["png", "jpg", "jpeg", "ico"]).is_none() {
        for n in ["fundo.jpg", "fundo.png"] {
            let antigo = raiz.dados().join(n);
            if antigo.is_file() && std::fs::rename(&antigo, pasta_fundo(raiz).join(n)).is_ok() {
                crate::util::log(format!("fundo movido para {}", pasta_fundo(raiz).display()));
            }
        }
    }
}

/// Primeiro arquivo da pasta com uma das extensoes, em ordem alfabetica.
pub fn escolher(pasta: &Path, exts: &[&str]) -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(pasta)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| e.eq_ignore_ascii_case(x))))
        .collect();
    v.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    v.into_iter().next()
}

pub fn icone(raiz: &Raiz) -> Option<PathBuf> {
    escolher(&pasta_icone(raiz), &["ico", "png"])
}
pub fn fundo(raiz: &Raiz) -> Option<PathBuf> {
    escolher(&pasta_fundo(raiz), &["png", "jpg", "jpeg", "ico"])
}

/// Assinatura (caminho + data) para perceber troca de arquivo sem reabrir o launcher.
pub fn assinatura(p: &Option<PathBuf>) -> Option<(PathBuf, SystemTime)> {
    let p = p.as_ref()?;
    Some((p.clone(), std::fs::metadata(p).and_then(|m| m.modified()).ok()?))
}

/// Imagens padrao, embutidas a partir de personalizar\ do repositorio (vazias se nao houver).
pub const PADRAO_ICONE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/padrao-icone.bin"));
pub const PADRAO_FUNDO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/padrao-fundo.bin"));

pub fn padrao(bytes: &[u8]) -> Option<image::DynamicImage> {
    if bytes.is_empty() {
        return None;
    }
    image::load_from_memory(bytes).map_err(|e| crate::util::log(format!("imagem padrao embutida: {e}"))).ok()
}

/// Abre a imagem (png, jpg ou ico; do .ico pega o maior quadro).
pub fn abrir(p: &Path) -> Result<image::DynamicImage, String> {
    image::open(p).map_err(|e| e.to_string())
}

/// Gera (ou copia) o .ico em dados\icone-personalizado.ico. Devolve o caminho, ou None sem icone.
pub fn gerar_ico(raiz: &Raiz) -> Option<PathBuf> {
    let destino = ico_gerado(raiz);
    let Some(orig) = icone(raiz) else {
        let _ = std::fs::remove_file(&destino);
        return None;
    };
    let em_dia = match (std::fs::metadata(&orig).and_then(|m| m.modified()), std::fs::metadata(&destino).and_then(|m| m.modified())) {
        (Ok(a), Ok(b)) => b >= a,
        _ => false,
    };
    if em_dia {
        return Some(destino);
    }
    let _ = std::fs::create_dir_all(raiz.dados());
    let r = if orig.extension().is_some_and(|e| e.eq_ignore_ascii_case("ico")) {
        std::fs::copy(&orig, &destino).map(|_| ()).map_err(|e| e.to_string())
    } else {
        abrir(&orig).and_then(|img| gravar_ico(&img, &destino))
    };
    match r {
        Ok(()) => Some(destino),
        Err(e) => {
            crate::util::log(format!("icone {}: {e}", orig.display()));
            None
        }
    }
}

/// Grava um .ico com 16, 24, 32, 48, 64, 128 e 256 px, centralizado em fundo transparente.
pub fn gravar_ico(img: &image::DynamicImage, destino: &Path) -> Result<(), String> {
    use image::codecs::ico::{IcoEncoder, IcoFrame};
    let quadros: Result<Vec<IcoFrame>, String> = [16u32, 24, 32, 48, 64, 128, 256]
        .iter()
        .map(|&t| {
            let q = quadrado(img, t);
            IcoFrame::as_png(q.as_raw(), t, t, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
        })
        .collect();
    let f = std::fs::File::create(destino).map_err(|e| e.to_string())?;
    IcoEncoder::new(f).encode_images(&quadros?).map_err(|e| e.to_string())
}

/// Encaixa a imagem num quadrado t x t sem distorcer.
pub fn quadrado(img: &image::DynamicImage, t: u32) -> image::RgbaImage {
    let r = img.resize(t, t, image::imageops::FilterType::Lanczos3).to_rgba8();
    let mut q = image::RgbaImage::new(t, t);
    image::imageops::overlay(&mut q, &r, ((t - r.width()) / 2) as i64, ((t - r.height()) / 2) as i64);
    q
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn png_vira_ico_e_escolhe_por_ordem() {
        let dir = std::env::temp_dir().join(format!("rxl-pers-{}", std::process::id()));
        let raiz = Raiz(dir.clone());
        preparar(&raiz);
        assert!(pasta_icone(&raiz).join("LEIA-ME.txt").is_file());
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(300, 200, image::Rgba([255, 0, 0, 255])));
        img.save(pasta_icone(&raiz).join("b.png")).unwrap();
        img.save(pasta_icone(&raiz).join("a.png")).unwrap();
        assert!(icone(&raiz).unwrap().ends_with("a.png"));
        let ico = gerar_ico(&raiz).expect("ico gerado");
        let lido = image::open(&ico).unwrap();
        assert_eq!((lido.width(), lido.height()), (256, 256));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

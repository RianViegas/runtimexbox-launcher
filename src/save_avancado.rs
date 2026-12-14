//! Save avancado (53%) para quem quer testar mais a frente na historia.
//! Fica no release "saves" deste repositorio (so o save, sem arquivo do jogo) e e conferido pelo sha256.
//! Antes de aplicar, os saves atuais vao para dados\backup-saves; so o slot do pacote e substituido.

use crate::config::Raiz;
use crate::util;

const URL: &str = "https://github.com/RianViegas/runtimexbox-launcher/releases/download/saves/save-53.zip";
const SHA256: &str = "8bf1cdce5e772be8e6977e16003253f9b35b487ee7ca6390995272369af3b8bb";

/// Baixa (se preciso), confere e coloca o save em dados\saves, de onde o launcher o leva ao port.
pub fn aplicar(raiz: &Raiz) -> Result<String, String> {
    let zip = raiz.dados().join(r"cache\save-53.zip");
    if crate::ldr::sha256(&zip).ok().as_deref() != Some(SHA256) {
        crate::runtime::baixar(URL, &zip)?;
        let h = crate::ldr::sha256(&zip)?;
        if h != SHA256 {
            let _ = std::fs::remove_file(&zip);
            return Err(format!("save 53%: arquivo baixado nao confere (sha256 {h})"));
        }
    }
    let saves = raiz.dados().join("saves");
    if saves.is_dir() {
        let bk = raiz.dados().join("backup-saves").join(format!("antes-save53-{}", util::carimbo()));
        util::copiar_pasta(&saves, &bk).map_err(|e| format!("backup dos saves falhou, nada mudou: {e}"))?;
        util::log(format!("save 53%: backup dos saves em {}", bk.display()));
    }
    let feitos = crate::runtime::extrair_zip(&zip, &saves, |_| true)?;
    // Mais novo que qualquer outra copia, para o launcher escolher este ao abrir o jogo.
    let agora = std::time::SystemTime::now();
    for f in &feitos {
        if let Ok(a) = std::fs::OpenOptions::new().write(true).open(f) {
            let _ = a.set_modified(agora);
        }
    }
    let msg = format!("save 53%: {} arquivo(s) em {}; no jogo, carregue o save mais recente", feitos.len(), saves.display());
    util::log(msg.clone());
    Ok(msg)
}

#[cfg(test)]
mod testes {
    use std::io::Write;

    #[test]
    fn zip_com_barra_invertida_extrai_em_subpastas() {
        let dir = std::env::temp_dir().join(format!("rxl-save53-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zip = dir.join("s.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        w.start_file(r"7952987A\saves\SARC0005~x\v1\0", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"ok").unwrap();
        w.finish().unwrap();
        let dest = dir.join("saves");
        let feitos = crate::runtime::extrair_zip(&zip, &dest, |_| true).unwrap();
        assert_eq!(feitos.len(), 1);
        assert!(dest.join(r"7952987A\saves\SARC0005~x\v1\0").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

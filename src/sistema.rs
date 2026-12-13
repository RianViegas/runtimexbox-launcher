//! Configuracao deste PC para o painel da tela inicial. Leitura local, somente do registro e da API
//! de memoria do Windows; nada sai do PC.
use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};

#[derive(Clone, Default)]
pub struct InfoPc {
    pub gpu: String,
    pub vram_gb: Option<u64>,
    pub cpu: String,
    pub ram_gb: Option<u64>,
    pub sistema: String,
}

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn texto(chave: &str, valor: &str) -> Option<String> {
    let mut buf = [0u16; 512];
    let mut tam = std::mem::size_of_val(&buf) as u32;
    let ok = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, largo(chave).as_ptr(), largo(valor).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut tam)
    };
    (ok == 0).then(|| String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(buf.len())]).trim().to_string())
}

fn ram_gb() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // Arredonda para cima: 31,9 GB visiveis = 32 GB instalados.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then(|| (m.ullTotalPhys + (1 << 30) - 1) >> 30)
}

/// O ProductName do Windows 11 ainda diz "Windows 10"; o build decide.
fn nome_sistema(produto: &str, build: Option<u32>, versao: Option<&str>) -> String {
    let base = if build.is_some_and(|b| b >= 22000) { produto.replacen("Windows 10", "Windows 11", 1) } else { produto.to_string() };
    match versao {
        Some(v) if !v.is_empty() => format!("{base} {v}"),
        _ => base,
    }
}

pub fn ler() -> InfoPc {
    let gpu = crate::config::gpu_detectada();
    let cv = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = texto(cv, "CurrentBuildNumber").and_then(|b| b.parse().ok());
    InfoPc {
        gpu: gpu.nome,
        vram_gb: gpu.vram_mb.map(|m| (m + 512) >> 10),
        cpu: texto(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default(),
        ram_gb: ram_gb(),
        sistema: texto(cv, "ProductName").map(|p| nome_sistema(&p, build, texto(cv, "DisplayVersion").as_deref())).unwrap_or_default(),
    }
}

#[cfg(test)]
mod testes {
    #[test]
    fn windows_11_pelo_build() {
        assert_eq!(super::nome_sistema("Windows 10 Pro", Some(26100), Some("24H2")), "Windows 11 Pro 24H2");
        assert_eq!(super::nome_sistema("Windows 10 Pro", Some(19045), None), "Windows 10 Pro");
    }
}

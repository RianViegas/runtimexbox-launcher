//! Arquivos de runtime que nao estao no codigo dos ports (vem do fabricante):
//! Agility SDK (Microsoft, NuGet), DLSS (NVIDIA/DLSS), FSR (GPUOpen FidelityFX SDK) e XeSS (intel/xess).
//! Reaproveita o que ja existe em outro bin do launcher; senao baixa da fonte oficial e confere a assinatura.
use crate::config::{Config, Port, Raiz};
use crate::util::{self, log};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const AGENTE: &str = "RuntimeXbox-launcher";

struct Pacote {
    id: &'static str,
    /// subpasta dentro de bin
    pasta: &'static str,
    arquivos: &'static [&'static str],
    assinante: &'static str,
    origem: Origem,
}

enum Origem {
    /// zip (ou nupkg) com os arquivos em algum lugar dentro
    Zip(&'static str),
    /// um arquivo por url (prefixo + nome)
    Arquivos(&'static str),
}

const PACOTES: &[Pacote] = &[
    Pacote {
        id: "agility",
        pasta: "D3D12",
        arquivos: &["D3D12Core.dll", "d3d12SDKLayers.dll"],
        assinante: "Microsoft",
        origem: Origem::Zip("https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg"),
    },
    Pacote {
        id: "dlss",
        pasta: "dlss",
        arquivos: &["nvngx_dlss.dll", "nvngx_dlssg.dll"],
        assinante: "NVIDIA",
        origem: Origem::Arquivos("https://github.com/NVIDIA/DLSS/raw/main/lib/Windows_x86_64/rel/"),
    },
    Pacote {
        id: "fsr",
        pasta: "fsr",
        arquivos: &[
            "amd_fidelityfx_loader_dx12.dll",
            "amd_fidelityfx_upscaler_dx12.dll",
            "amd_fidelityfx_framegeneration_dx12.dll",
        ],
        assinante: "Advanced Micro Devices",
        origem: Origem::Arquivos("https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/main/Kits/FidelityFX/signedbin/"),
    },
    Pacote {
        id: "xess",
        pasta: "xess",
        arquivos: &["libxess_fg.dll", "libxell.dll"],
        assinante: "Intel",
        origem: Origem::Zip("https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip"),
    },
];

pub fn baixar(url: &str, destino: &Path) -> Result<(), String> {
    if let Some(p) = destino.parent() {
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let resp = ureq::get(url).header("User-Agent", AGENTE).call().map_err(|e| format!("{url}: {e}"))?;
    let mut leitor = resp.into_body().into_reader();
    let tmp = destino.with_extension("parcial");
    let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    std::io::copy(&mut leitor, &mut f).map_err(|e| format!("{url}: {e}"))?;
    drop(f);
    fs::rename(&tmp, destino).map_err(|e| e.to_string())
}

pub fn json(url: &str) -> Result<serde_json::Value, String> {
    let resp = ureq::get(url)
        .header("User-Agent", AGENTE)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("{url}: {e}"))?;
    let mut s = String::new();
    resp.into_body().into_reader().read_to_string(&mut s).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

/// Extrai do zip os arquivos aceitos por `filtro(nome_completo)`, mantendo a estrutura.
pub fn extrair_zip(zip: &Path, destino: &Path, filtro: impl Fn(&str) -> bool) -> Result<Vec<PathBuf>, String> {
    let f = fs::File::open(zip).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
    let mut feitos = Vec::new();
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = e.enclosed_name() else { continue };
        if e.is_dir() || !filtro(&rel.to_string_lossy()) {
            continue;
        }
        let alvo = destino.join(&rel);
        fs::create_dir_all(alvo.parent().unwrap()).map_err(|e| e.to_string())?;
        let mut out = fs::File::create(&alvo).map_err(|e| e.to_string())?;
        std::io::copy(&mut e, &mut out).map_err(|e| e.to_string())?;
        feitos.push(alvo);
    }
    Ok(feitos)
}

/// Garante os runtimes que o port pede dentro do bin dele.
pub fn garantir(cfg: &Config, port: &Port, raiz: &Raiz, simular: bool) -> Vec<String> {
    let mut avisos = Vec::new();
    let bin = port.bin(raiz);
    for id in &port.runtimes {
        let Some(pc) = PACOTES.iter().find(|p| p.id == id) else {
            avisos.push(format!("runtime desconhecido: {id}"));
            continue;
        };
        let alvo = bin.join(pc.pasta);
        let faltam: Vec<&str> = pc.arquivos.iter().copied().filter(|a| !alvo.join(a).is_file()).collect();
        if faltam.is_empty() {
            continue;
        }
        // 1) outro bin do launcher (ex.: larp\bin\dlss) ja tem
        let doador = cfg
            .ports
            .iter()
            .map(|p| p.bin(raiz).join(pc.pasta))
            .find(|d| *d != alvo && faltam.iter().all(|a| d.join(a).is_file()));
        if let Some(d) = doador {
            log(format!("{}: copiando {} de {}", port.id, pc.pasta, d.display()));
            if !simular {
                let _ = fs::create_dir_all(&alvo);
                for a in &faltam {
                    if let Err(e) = fs::copy(d.join(a), alvo.join(a)) {
                        avisos.push(format!("{a}: {e}"));
                    }
                }
            }
            continue;
        }
        // 2) fonte oficial
        let url = match pc.origem {
            Origem::Zip(u) => u.to_string(),
            Origem::Arquivos(u) => format!("{u}<arquivo>"),
        };
        log(format!("{}: {} falta -> baixar de {url}", port.id, pc.id));
        if simular {
            continue;
        }
        match buscar_oficial(pc, raiz) {
            Ok(dir) => {
                let _ = fs::create_dir_all(&alvo);
                for a in &faltam {
                    if let Err(e) = fs::copy(dir.join(a), alvo.join(a)) {
                        avisos.push(format!("{a}: {e}"));
                    }
                }
            }
            Err(e) => avisos.push(format!("{}: {e}", pc.id)),
        }
    }
    for a in &avisos {
        log(format!("{}: aviso de runtime: {a}", port.id));
    }
    avisos
}

/// Baixa para dados\runtime\<id> (uma vez) e confere a assinatura de cada dll.
fn buscar_oficial(pc: &Pacote, raiz: &Raiz) -> Result<PathBuf, String> {
    let dir = raiz.dados().join("runtime").join(pc.id);
    if pc.arquivos.iter().all(|a| dir.join(a).is_file()) {
        return Ok(dir);
    }
    let tmp = raiz.dados().join("runtime").join(format!("{}-baixando", pc.id));
    let _ = fs::create_dir_all(&tmp);
    match pc.origem {
        Origem::Zip(url) => {
            let z = tmp.join("pacote.zip");
            baixar(url, &z)?;
            let nomes: Vec<String> = pc.arquivos.iter().map(|a| a.to_ascii_lowercase()).collect();
            // nupkg do Agility: build/native/bin/x64; XeSS: bin/
            let achados = extrair_zip(&z, &tmp.join("x"), |n| {
                let n = n.replace('\\', "/").to_ascii_lowercase();
                let arq = n.rsplit('/').next().unwrap_or("").to_string();
                nomes.contains(&arq) && !n.contains("/arm64") && !n.contains("/win32") && !n.contains("/x86/")
            })?;
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            for a in pc.arquivos {
                let f = achados
                    .iter()
                    .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(a)))
                    .ok_or(format!("{a} nao veio no pacote"))?;
                conferir(f, pc.assinante)?;
                fs::copy(f, dir.join(a)).map_err(|e| e.to_string())?;
            }
        }
        Origem::Arquivos(base) => {
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            for a in pc.arquivos {
                let f = tmp.join(a);
                baixar(&format!("{base}{a}"), &f)?;
                conferir(&f, pc.assinante)?;
                fs::copy(&f, dir.join(a)).map_err(|e| e.to_string())?;
            }
        }
    }
    let _ = fs::remove_dir_all(&tmp);
    log(format!("runtime {} baixado e conferido em {}", pc.id, dir.display()));
    Ok(dir)
}

fn conferir(f: &Path, assinante: &str) -> Result<(), String> {
    match util::assinatura(f) {
        Some(s) if s.contains(assinante) => Ok(()),
        Some(s) => Err(format!("{} assinado por outro: {s}", f.display())),
        None => Err(format!("{} sem assinatura valida", f.display())),
    }
}

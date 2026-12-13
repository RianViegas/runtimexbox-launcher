//! Regras determinísticas de compatibilidade; estimativas de desempenho são avisos.
use crate::config::{Ajustes, Port, Raiz};

#[derive(Clone, Debug)]
pub struct Achado {
    pub impede: bool,
    pub mensagem: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct Gpu {
    pub nome: String,
    pub vram_mb: Option<u64>,
}

pub fn verificar(a: &Ajustes, larp: bool, gpu: &Gpu, streamline: bool) -> Vec<Achado> {
    if !larp {
        return vec![];
    }
    let mut v = Vec::new();
    let mut incluir = |impede, mensagem| v.push(Achado { impede, mensagem });
    if !["series-x", "series-s"].contains(&a.console.as_str())
        || !["1080p", "1440p", "4k"].contains(&a.resolucao.as_str())
        || !["off", "2x", "3x", "4x"].contains(&a.frame_gen.as_str())
        || !["quality", "balanced", "performance"].contains(&a.escala.as_str())
        || !["borderless", "windowed"].contains(&a.tela.as_str())
        || !["playstation", "xbox", "keys"].contains(&a.controle.as_str())
        || !(1..=1000).contains(&a.fps)
    {
        incluir(true, "Há um valor não reconhecido. Escolha as opções oferecidas na tela antes de salvar.");
    }
    if a.frame_gen != "off" && !a.dlss {
        incluir(true, "Geração de quadros precisa de DLSS. Ligue o DLSS ou desligue a geração de quadros.");
    }
    if a.console == "series-s" && a.resolucao != "1080p" {
        incluir(true, "Series S usa saída 1080p. Selecione 1080p ou mude para Series X.");
    }
    let nome = gpu.nome.to_ascii_lowercase();
    if nome.contains("3050") && a.rt {
        incluir(false, "RT na RTX 3050 pode reduzir bastante o desempenho. Sugestão: desligar RT.");
    }
    if a.dlss && !nome.is_empty() && !nome.contains("rtx") {
        incluir(false, "A GPU detectada não foi reconhecida como RTX. Confirme a GPU usada pelo jogo ou desligue o DLSS.");
    }
    if a.frame_gen != "off" {
        if !streamline {
            incluir(false, "Streamline não está instalado neste port. Desligue a geração de quadros ou prepare o runtime antes de jogar.");
        }
        if nome.contains("rtx 20") || nome.contains("rtx 30") {
            incluir(false, "Esta geração RTX não oferece geração de quadros DLSS. Sugestão: desligar a geração de quadros.");
        } else if matches!(a.frame_gen.as_str(), "3x" | "4x") && !nome.contains("rtx 50") {
            incluir(false, "Geração 3x/4x requer suporte Multi Frame Generation. Confirme a compatibilidade ou use 2x/desligada.");
        }
    }
    let minimo = match a.resolucao.as_str() {
        "4k" => 12 * 1024,
        "1440p" => 8 * 1024,
        _ => 6 * 1024,
    };
    if gpu.vram_mb.is_some_and(|mb| mb < minimo) {
        incluir(false, "VRAM abaixo do orçamento estimado para esta resolução. Reduza a saída e considere desligar RT. O consumo varia por port e cena.");
    }
    if gpu.nome.is_empty() || gpu.vram_mb.is_none() {
        incluir(false, "GPU ou VRAM não identificada com segurança. Confira o hardware antes de escolher resolução e RT.");
    }
    v
}

pub fn do_port(a: &Ajustes, port: &Port, raiz: &Raiz, gpu: &Gpu) -> Vec<Achado> {
    verificar(a, port.usa_larp(), gpu, crate::runtime::tem_streamline(port, raiz))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn conflitos_e_limites_de_hardware() {
        let gpu = Gpu { nome: "NVIDIA GeForce RTX 3050".into(), vram_mb: Some(8192) };
        let mut a = Ajustes::padrao_rian();
        a.console = "series-s".into();
        a.resolucao = "4k".into();
        a.dlss = false;
        a.frame_gen = "4x".into();
        a.rt = true;
        let v = verificar(&a, true, &gpu, false);
        assert_eq!(v.iter().filter(|x| x.impede).count(), 2);
        for termo in ["3050", "VRAM", "Streamline", "geração RTX"] {
            assert!(v.iter().any(|x| x.mensagem.contains(termo)), "{termo}");
        }
        assert!(verificar(&a, false, &gpu, false).is_empty());
        a.console = "series-x".into();
        a.dlss = true;
        a.frame_gen = "off".into();
        let gpu = Gpu { nome: "RTX 5060 Ti".into(), vram_mb: Some(16384) };
        assert!(verificar(&a, true, &gpu, true).is_empty());
    }
}

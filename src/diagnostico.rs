//! Diagnóstico sob pedido. O relatório nunca é gravado em disco nem no log do launcher.
use crate::config::{Port, Raiz};
use crate::validacao::Gpu;
use std::io::{Read, Seek, SeekFrom};

pub const REPOSITORIO: &str = "RianViegas/runtimexbox-launcher";
const MAX_LOG: u64 = 12 * 1024;
const MAX_RELATORIO: usize = 24 * 1024;

/// Filtragem conservadora: linhas com credenciais ou caminhos são removidas inteiras.
/// Não se tenta reconhecer todo segredo possível em linguagem natural; a prévia é obrigatória.
pub fn sanitizar(texto: &str) -> String {
    let mut pem = false;
    texto
        .lines()
        .take(250)
        .map(|linha| {
            let baixa = linha.to_lowercase();
            if baixa.contains("-----begin") {
                pem = true;
            }
            let privada = pem;
            if baixa.contains("-----end") {
                pem = false;
            }
            let caminho = linha.as_bytes().windows(3).any(|b| b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/'))
                || linha.contains("\\\\")
                || linha.contains("\\u005c")
                || linha.contains("\\u002f")
                || ["/home/", "/users/", "%userprofile%", "%localappdata%", "file:", "c%3a", "c&#58;"].iter().any(|s| baixa.contains(s));
            let segredo = [
                "token",
                "authorization",
                "bearer",
                "password",
                "passwd",
                "senha",
                "secret",
                "segredo",
                "api_key",
                "apikey",
                "api-key",
                "cookie",
                "credential",
                "credencial",
                "private key",
                "connectionstring",
                "rx1-",
                "github_pat_",
                "ghp_",
                "gho_",
                "ghs_",
                "sk-",
                "access_key",
                "client_secret",
            ]
            .iter()
            .any(|s| baixa.contains(s));
            if privada || caminho || segredo {
                return "[linha privada removida]".to_string();
            }
            linha
                .split_whitespace()
                .map(|palavra| {
                    let p = palavra.trim_matches(|c: char| !(c.is_alphanumeric() || ".:-_/@%".contains(c)));
                    let host = p.split_once(']').map(|(h, _)| h.trim_start_matches('[')).unwrap_or(p);
                    let ip = host.parse::<std::net::IpAddr>().is_ok()
                        || p.parse::<std::net::SocketAddr>().is_ok()
                        || p.split_once(':').is_some_and(|(h, _)| h.parse::<std::net::Ipv4Addr>().is_ok())
                        || p.split('%').next().is_some_and(|h| h.parse::<std::net::IpAddr>().is_ok())
                        || p.matches(':').count() >= 2;
                    let opaco = p.len() >= 32
                        || p.len() >= 24 && p.chars().any(|c| c.is_ascii_digit()) && p.chars().any(|c| c.is_ascii_alphabetic())
                        || p.len() >= 16 && p.chars().all(|c| c.is_ascii_hexdigit());
                    if ip || opaco || p.contains('@') || p.contains("://") || p.contains("%") || p.contains("\\") || p.starts_with('/') {
                        "[removido]".to_string()
                    } else {
                        // Evita menções, imagens remotas, HTML e controles invisíveis na issue pública.
                        palavra.chars().filter(|c| !c.is_control() && !matches!(*c, '<' | '>' | '\u{202e}' | '\u{200b}')).take(160).collect()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(MAX_RELATORIO)
        .collect()
}

/// O log é conteúdo não confiável: só conserva um vocabulário técnico fechado.
/// Valores livres (inclusive segredos sem prefixo conhecido) não entram no relatório.
fn sanitizar_log(texto: &str) -> String {
    const PERMITIDAS: &[&str] = &[
        "error",
        "erro",
        "failed",
        "failure",
        "falha",
        "falhou",
        "warning",
        "warn",
        "aviso",
        "info",
        "panic",
        "panicked",
        "fatal",
        "crash",
        "exception",
        "timeout",
        "device",
        "removed",
        "lost",
        "gpu",
        "cpu",
        "vram",
        "memory",
        "memória",
        "memoria",
        "out",
        "of",
        "allocation",
        "allocating",
        "shader",
        "shaders",
        "pipeline",
        "pipelines",
        "cache",
        "compiling",
        "compiled",
        "compilando",
        "compile",
        "compilar",
        "compilado",
        "compilação",
        "loaded",
        "loading",
        "carregando",
        "carregado",
        "dlss",
        "streamline",
        "d3d12",
        "dxgi",
        "vulkan",
        "present",
        "swapchain",
        "render",
        "rendering",
        "fps",
        "frame",
        "frames",
        "generation",
        "rt",
        "ray",
        "tracing",
        "unsupported",
        "support",
        "not",
        "found",
        "missing",
        "invalid",
        "não",
        "nao",
        "encontrado",
        "invalido",
        "inválido",
        "permission",
        "denied",
        "access",
        "acesso",
        "negado",
        "arquivo",
        "file",
        "open",
        "abrir",
        "starting",
        "started",
        "stopped",
        "finished",
        "iniciando",
        "iniciado",
        "encerrado",
        "ok",
        "linha",
        "privada",
        "removida",
        "removido",
        "the",
        "a",
        "o",
        "de",
        "do",
        "da",
        "ao",
        "em",
    ];
    sanitizar(texto)
        .lines()
        .map(|linha| {
            let mut saida = Vec::new();
            for palavra in linha.split_whitespace() {
                let limpa = palavra.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
                let valor = if PERMITIDAS.contains(&limpa.as_str()) { limpa } else { "[omitido]".into() };
                if valor != "[omitido]" || saida.last() != Some(&valor) {
                    saida.push(valor);
                }
            }
            saida.join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn cauda(caminho: &std::path::Path) -> String {
    let Ok(mut arq) = std::fs::File::open(caminho) else { return "Nenhum último-run.log disponível.".into() };
    let Ok(meta) = arq.metadata() else { return "Log indisponível.".into() };
    let inicio = meta.len().saturating_sub(MAX_LOG);
    if arq.seek(SeekFrom::Start(inicio)).is_err() {
        return "Log indisponível.".into();
    }
    let mut bytes = Vec::new();
    if arq.take(MAX_LOG).read_to_end(&mut bytes).is_err() {
        return "Log indisponível.".into();
    }
    let texto = String::from_utf8_lossy(&bytes);
    // Descarta a primeira linha parcial para não perder o nome de uma credencial.
    let texto = if inicio > 0 { texto.split_once('\n').map(|(_, t)| t).unwrap_or("") } else { &texto };
    let linhas: Vec<_> = texto.lines().collect();
    sanitizar_log(&linhas[linhas.len().saturating_sub(60)..].join("\n"))
}

pub fn montar(port: Option<&Port>, raiz: &Raiz, gpu: &Gpu) -> String {
    let mut texto = format!(
        "## Diagnóstico RuntimeXbox\nVersão: {}\nGPU detectada: {}\nVRAM: {}\n",
        env!("CARGO_PKG_VERSION"),
        if gpu.nome.is_empty() { "não identificada" } else { &gpu.nome },
        gpu.vram_mb.map(|m| format!("{m} MB")).unwrap_or_else(|| "não identificada".into())
    );
    if let Some(p) = port {
        let a = p.ajustes_efetivos();
        texto.push_str(&format!(
            "Modo de tela: {}\nControle no jogo: {}\nThreads de pré-carga: {}\nCache RAM: {} MB\nPainel FPS: {}\nEsconder mouse: {}\nTela acordada: {}\nLDR Menu: {}\n",
            a.tela, a.controle, a.threads_precarga, a.blobs_memoria_mb, a.painel, a.esconder_mouse, a.tela_acordada, a.ldr_menu
        ));
        texto.push_str(&format!("Port: {}\nPerfil: {}\nConsole: {}\nSaída: {}\nFPS: {}\nDLSS: {} ({})\nGeração de quadros: {}\nRT: {}\nPré-carga: {}\n\n## Trecho filtrado do ultimo-run.log (até 60 linhas)\nSomente termos técnicos; valores livres omitidos por privacidade.\n{}\n", p.nome, a.perfil_pc.nome(), a.console, a.resolucao, a.fps, a.dlss, a.escala, a.frame_gen, a.rt, a.precarregar, cauda(&p.pasta_dados(raiz).join("ultimo-run.log"))));
    } else {
        texto.push_str("Nenhum port selecionado.\n");
    }
    sanitizar(&texto)
}

#[derive(Clone)]
pub struct Revisado {
    pub titulo: String,
    pub corpo: String,
}

impl Revisado {
    pub fn novo(titulo: &str, corpo: &str) -> Self {
        Self { titulo: sanitizar(titulo).lines().next().unwrap_or("Diagnóstico RuntimeXbox").chars().take(120).collect(), corpo: sanitizar(corpo) }
    }
}

/// Recebe somente a cópia imutável exibida na segunda tela de consentimento.
pub fn enviar(revisado: &Revisado) -> Result<String, String> {
    if revisado.titulo.trim().is_empty() || revisado.corpo.trim().is_empty() {
        return Err("Preencha título e relatório antes de enviar.".into());
    }
    let token = crate::cofre::ler().ok_or("Guarde no Cofre um token com permissão Issues: escrita neste repositório. Use --token ou Manutenção.")?;
    let corpo = serde_json::json!({"title": revisado.titulo, "body": revisado.corpo}).to_string();
    let agente = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(20))).http_status_as_error(false).max_redirects(0).build().new_agent();
    let mut resposta = agente
        .post(&format!("https://api.github.com/repos/{REPOSITORIO}/issues"))
        .header("User-Agent", "RuntimeXbox-Launcher")
        .header("Accept", "application/vnd.github+json")
        .header("Content-Type", "application/json")
        .header("Authorization", &format!("Bearer {}", token.trim()))
        .send(corpo.as_bytes())
        .map_err(|_| "Não foi possível confirmar o envio. Confira as issues antes de tentar de novo; a requisição pode ter sido recebida.")?;
    match resposta.status().as_u16() {
        201 => {
            let dados: serde_json::Value =
                serde_json::from_str(&resposta.body_mut().read_to_string().map_err(|_| "Issue criada, mas a resposta não pôde ser lida. Confira o repositório.")?)
                    .map_err(|_| "Issue criada. Confira o repositório para obter o número.")?;
            let numero = dados["number"].as_u64().ok_or("Issue criada. Confira o repositório.")?;
            Ok(format!("https://github.com/{REPOSITORIO}/issues/{numero}"))
        }
        401 => Err("Token inválido ou expirado. Atualize-o no Cofre do Windows.".into()),
        403 | 404 => Err("GitHub recusou o envio. Confira o repositório e a permissão Issues: escrita do token.".into()),
        422 => Err("GitHub recusou o relatório. Confira o título e o conteúdo.".into()),
        _ => Err("GitHub não confirmou a criação. Confira as issues antes de tentar novamente.".into()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn remove_caminhos_ips_credenciais_e_conteudo_ativo() {
        let texto = "Falha ao compilar\nC:\\Users\\Maria Silva\\jogo\n/home/maria/jogo\nIP 192.168.0.10:3030 [2001:db8::1]:44 fe80::1%12\nAuthorization: Bearer exemplo\nTOKEN=abc\nghp_abcdefgh\nRX1-segredo\n-----BEGIN PRIVATE KEY-----\nchave muito privada\n-----END PRIVATE KEY-----\n![img](https://exemplo.com/?s=123) @pessoa\nFim";
        let s = sanitizar(texto);
        for segredo in ["Maria", "maria", "192.168", "2001:db8", "fe80", "Bearer", "abc", "RX1-", "chave muito", "https://", "@pessoa"] {
            assert!(!s.contains(segredo), "{segredo}: {s}");
        }
        assert!(s.contains("Falha ao compilar") && s.contains("Fim"));
        assert_eq!(sanitizar(&s), s);
    }
    #[test]
    fn revisao_sanitiza_edicoes_e_congela_o_payload() {
        let mut corpo = "Erro no port\nsenha: segredo-editado".to_string();
        let r = Revisado::novo("Falha\nignorar", &corpo);
        corpo.clear();
        assert_eq!(r.titulo, "Falha");
        assert!(!r.corpo.contains("segredo-editado"));
        assert!(r.corpo.contains("Erro no port"));
        assert!(sanitizar(&"á".repeat(50000)).len() < 1000);
    }

    #[test]
    fn log_nao_conserva_valores_livres_ou_chaves_sem_prefixo() {
        let s = sanitizar_log("error loading shader abacaxiMuitoPrivado\n123456\nsegredoemletras\ncompiling pipeline");
        for segredo in ["abacaxi", "123456", "segredoemletras"] {
            assert!(!s.contains(segredo));
        }
        assert!(s.contains("error loading shader") && s.contains("compiling pipeline"));
    }
}

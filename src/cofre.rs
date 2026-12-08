//! Token do GitHub no Gerenciador de Credenciais do Windows (nunca em arquivo nem em log).
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};

pub const ALVO: &str = "RuntimeXbox-Launcher/github";
/// Alvo usado ate a versao anterior: migrado sozinho para ALVO na primeira leitura.
const ALVO_ANTIGO: &str = "RuntimeXbox/github-token";

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn ler() -> Option<String> {
    if let Some(t) = ler_alvo(ALVO) {
        return Some(t);
    }
    let t = ler_alvo(ALVO_ANTIGO)?;
    if gravar(&t).is_ok() {
        let a = largo(ALVO_ANTIGO);
        unsafe { CredDeleteW(a.as_ptr(), CRED_TYPE_GENERIC, 0) };
    }
    Some(t)
}

fn ler_alvo(nome: &str) -> Option<String> {
    let alvo = largo(nome);
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        if CredReadW(alvo.as_ptr(), CRED_TYPE_GENERIC, 0, &mut p) == 0 || p.is_null() {
            return None;
        }
        let c = &*p;
        let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
        CredFree(p as *const _);
        String::from_utf8(bytes).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

pub fn gravar(token: &str) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("token vazio".into());
    }
    let mut alvo = largo(ALVO);
    let mut usuario = largo("x-access-token");
    let mut blob = token.as_bytes().to_vec();
    let c = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: alvo.as_mut_ptr(),
        Comment: std::ptr::null_mut(),
        LastWritten: FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 },
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: std::ptr::null_mut(),
        TargetAlias: std::ptr::null_mut(),
        UserName: usuario.as_mut_ptr(),
    };
    let ok = unsafe { CredWriteW(&c, 0) } != 0;
    blob.iter_mut().for_each(|b| *b = 0);
    if ok { Ok(()) } else { Err(format!("CredWrite falhou ({})", std::io::Error::last_os_error())) }
}

pub fn apagar() {
    for nome in [ALVO, ALVO_ANTIGO] {
        let alvo = largo(nome);
        unsafe { CredDeleteW(alvo.as_ptr(), CRED_TYPE_GENERIC, 0) };
    }
}

/// "dono/repo" a partir da URL git do launcher (https://github.com/dono/repo.git).
pub fn dono_repo(url: &str) -> Option<String> {
    let r = url.trim().trim_end_matches('/').trim_end_matches(".git");
    let r = r.split("github.com").nth(1)?.trim_start_matches([':', '/']);
    (r.split('/').count() == 2 && !r.contains(' ')).then(|| r.to_string())
}

/// Testa o token com uma chamada simples a API do repositorio. Devolve "ok" ou o erro (sem o token).
pub fn testar(token: &str, repo_url: &str) -> Result<String, String> {
    let repo = dono_repo(repo_url).ok_or_else(|| format!("URL do repositorio nao reconhecida: {repo_url}"))?;
    let agente = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let r = agente
        .get(&format!("https://api.github.com/repos/{repo}"))
        .header("User-Agent", "RuntimeXbox-Launcher")
        .header("Accept", "application/vnd.github+json")
        .header("Authorization", &format!("Bearer {}", token.trim()))
        .call()
        .map_err(|e| format!("sem conexao com o GitHub: {e}"))?;
    match r.status().as_u16() {
        200 => Ok("ok".into()),
        401 => Err("token invalido ou expirado (401)".into()),
        403 => Err("token sem permissao Contents: leitura neste repositorio (403)".into()),
        404 => Err(format!("o token nao enxerga {repo} (404): confira se o repositorio foi escolhido no token")),
        c => Err(format!("GitHub respondeu {c}")),
    }
}

/// Variaveis de ambiente que fazem o git mandar o token so para github.com,
/// sem aparecer na linha de comando nem em arquivo de config.
pub fn env_git(token: &str) -> Vec<(String, String)> {
    let cab = format!("AUTHORIZATION: basic {}", crate::util::base64(format!("x-access-token:{token}").as_bytes()));
    vec![
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        ("GIT_CONFIG_KEY_0".into(), "http.https://github.com/.extraheader".into()),
        ("GIT_CONFIG_VALUE_0".into(), cab),
    ]
}

#[cfg(test)]
mod testes {
    #[test]
    fn dono_repo() {
        assert_eq!(super::dono_repo("https://github.com/RianViegas/runtimexbox-launcher.git").as_deref(), Some("RianViegas/runtimexbox-launcher"));
        assert_eq!(super::dono_repo("git@github.com:a/b").as_deref(), Some("a/b"));
        assert_eq!(super::dono_repo("https://exemplo.com/x"), None);
    }
}

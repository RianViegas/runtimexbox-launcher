//! Token do GitHub no Gerenciador de Credenciais do Windows (nunca em arquivo nem em log).
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW,
};

pub const ALVO: &str = "RuntimeXbox/github-token";

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn ler() -> Option<String> {
    let alvo = largo(ALVO);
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
    let alvo = largo(ALVO);
    unsafe { CredDeleteW(alvo.as_ptr(), CRED_TYPE_GENERIC, 0) };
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

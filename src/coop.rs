//! Co-op opcional (ate 4 jogadores), com o LDR Menu dentro do jogo e SEM servidor no meio.
//!
//! - O mod nao usa a internet: divide 4 KB de memoria com o launcher (bloco "LDC1", estado de 576 bytes por jogador,
//!   protocolo 1; mesmos numeros do coop_proto.rs do LDR Menu e do Coop.cs do Launcher do Rafa, MIT).
//! - A sala roda no PC de quem cria (anfitriao, lugar 0). Os amigos falam so com ele, por UDP direto, e ele repassa
//!   o estado de cada um aos outros. Tudo cifrado com ChaCha20-Poly1305 e a chave que vai no convite.
//! - O convite (RX1-...) leva a chave, a porta e os IPs do anfitriao (os da rede local e da VPN, e o publico se ele
//!   informar). Liga direto por VPN (ZeroTier, Radmin, Tailscale) ou com a porta UDP liberada no roteador dele.
//!   Os PCs veem o IP um do outro.
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const NOME_MEMORIA: &str = "Local\\LauncherDoRafa-coop-1";
pub const ESTADO: usize = 576;
pub const MAX: usize = 4;
pub const PORTA_PADRAO: u16 = 47810;

// ------------------------------------------------------------------------------------------------ memoria dividida

const TAM: usize = 4096;
const MAGIC: u32 = 0x3143_444C; // "LDC1"
const AT_MAGIC: usize = 0;
const AT_BEAT: usize = 4;
const AT_ROOM: usize = 8;
const AT_ME: usize = 12;
const AT_HOST: usize = 16;
const AT_CODE: usize = 24;
const AT_MOD_BEAT: usize = 64;
const AT_MINE_SEQ: usize = 68;
const AT_MINE: usize = 72;
const AT_FRIENDS: usize = 1024;
const STRIDE: usize = 768;
const F_SEQ: usize = 0;
const F_HERE: usize = 4;
const F_COUNT: usize = 8;
const F_NAME: usize = 16;
const F_NAME_LEN: usize = 88;
const F_STATE: usize = 104;

/// A memoria que o LDR Menu abre (OpenFileMappingW): o launcher cria e bate o coracao a cada 500 ms.
pub struct Memoria {
    handle: windows_sys::Win32::Foundation::HANDLE,
    p: *mut u8,
    beat: u32,
    mod_beat: u32,
    mod_visto: Option<Instant>,
    sala: u32,
    nomes: [String; MAX],
}

// so uma thread usa a memoria por vez (a da sala)
unsafe impl Send for Memoria {}

impl Memoria {
    pub fn abrir(nome: &str) -> Result<Memoria, String> {
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_ALL_ACCESS, MapViewOfFile, PAGE_READWRITE};
        let w: Vec<u16> = nome.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let h = CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, TAM as u32, w.as_ptr());
            if h.is_null() {
                return Err(format!("CreateFileMapping falhou ({})", std::io::Error::last_os_error()));
            }
            let v = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, TAM);
            if v.Value.is_null() {
                windows_sys::Win32::Foundation::CloseHandle(h);
                return Err(format!("MapViewOfFile falhou ({})", std::io::Error::last_os_error()));
            }
            let mut m = Memoria {
                handle: h,
                p: v.Value as *mut u8,
                beat: 0,
                mod_beat: 0,
                mod_visto: None,
                sala: aleatorio_u32().max(1),
                nomes: Default::default(),
            };
            m.w32(AT_MAGIC, MAGIC);
            m.mod_beat = m.r32(AT_MOD_BEAT);
            Ok(m)
        }
    }

    fn r32(&self, at: usize) -> u32 {
        debug_assert!(at + 4 <= TAM);
        unsafe { std::ptr::read_volatile(self.p.add(at) as *const u32) }
    }
    fn w32(&self, at: usize, v: u32) {
        debug_assert!(at + 4 <= TAM);
        unsafe { std::ptr::write_volatile(self.p.add(at) as *mut u32, v) }
    }
    fn ler(&self, at: usize, buf: &mut [u8]) {
        assert!(at + buf.len() <= TAM);
        for (i, b) in buf.iter_mut().enumerate() {
            *b = unsafe { std::ptr::read_volatile(self.p.add(at + i)) };
        }
    }
    fn gravar(&self, at: usize, d: &[u8]) {
        assert!(at + d.len() <= TAM);
        for (i, b) in d.iter().enumerate() {
            unsafe { std::ptr::write_volatile(self.p.add(at + i), *b) };
        }
    }

    /// A cada 500 ms: o coracao do launcher e o do mod (jogo aberto com o LDR Menu).
    pub fn batida(&mut self) {
        self.beat = self.beat.wrapping_add(1);
        self.w32(AT_BEAT, self.beat);
        let m = self.r32(AT_MOD_BEAT);
        if m != self.mod_beat {
            self.mod_beat = m;
            self.mod_visto = Some(Instant::now());
        }
    }

    pub fn jogo_vivo(&self) -> bool {
        self.mod_visto.is_some_and(|t| t.elapsed() < Duration::from_secs(5))
    }

    pub fn sair(&mut self) {
        self.w32(AT_ROOM, 0);
        for i in 0..MAX {
            self.gravar_amigo(i, false, "");
        }
        self.sala = self.sala.wrapping_add(1).max(1);
    }

    pub fn gravar_sala(&mut self, codigo: &str, eu: usize, anfitriao: usize, lista: &[(usize, String)]) {
        let mut c = [0u8; 8];
        for (d, s) in c.iter_mut().zip(codigo.bytes().filter(u8::is_ascii)) {
            *d = s;
        }
        self.gravar(AT_CODE, &c);
        self.w32(AT_ME, eu as u32);
        self.w32(AT_HOST, anfitriao as u32);
        for i in 0..MAX {
            let nome = lista.iter().find(|(l, _)| *l == i && i != eu).map(|(_, n)| n.as_str());
            self.gravar_amigo(i, nome.is_some(), nome.unwrap_or(""));
        }
        std::sync::atomic::fence(Ordering::SeqCst);
        self.w32(AT_ROOM, self.sala); // por ultimo: o mod so olha o resto com a sala aberta
    }

    fn gravar_amigo(&mut self, i: usize, aqui: bool, nome: &str) {
        let chave = if aqui { format!("+{nome}") } else { String::new() };
        if self.nomes[i] == chave {
            return;
        }
        self.nomes[i] = chave;
        let mut t = [0u8; F_NAME_LEN];
        let mut n = 0;
        for ch in nome.chars() {
            let l = ch.len_utf8();
            if n + l > F_NAME_LEN - 1 {
                break; // corta em letra inteira
            }
            ch.encode_utf8(&mut t[n..]);
            n += l;
        }
        self.escrever(i, |m, at| {
            m.w32(at + F_HERE, aqui as u32);
            m.gravar(at + F_NAME, &t);
        });
    }

    pub fn gravar_estado(&mut self, i: usize, estado: &[u8]) {
        if i >= MAX || estado.len() != ESTADO {
            return;
        }
        self.escrever(i, |m, at| {
            m.gravar(at + F_STATE, estado);
            m.w32(at + F_COUNT, m.r32(at + F_COUNT).wrapping_add(1));
        });
    }

    /// Bloco de um amigo com o seq impar enquanto escreve (o mod le de novo se mudou).
    fn escrever(&self, i: usize, f: impl FnOnce(&Memoria, usize)) {
        let at = AT_FRIENDS + i * STRIDE;
        let seq = self.r32(at + F_SEQ) & !1;
        self.w32(at + F_SEQ, seq.wrapping_add(1));
        std::sync::atomic::fence(Ordering::SeqCst);
        f(self, at);
        std::sync::atomic::fence(Ordering::SeqCst);
        self.w32(at + F_SEQ, seq.wrapping_add(2));
    }

    /// O estado do jogador, se o mod escreveu um novo desde `ultimo`.
    pub fn ler_meu(&self, buf: &mut [u8; ESTADO], ultimo: &mut u32) -> bool {
        let seq = self.r32(AT_MINE_SEQ);
        if seq & 1 != 0 || seq == *ultimo || !self.jogo_vivo() {
            return false;
        }
        std::sync::atomic::fence(Ordering::SeqCst);
        self.ler(AT_MINE, buf);
        std::sync::atomic::fence(Ordering::SeqCst);
        if self.r32(AT_MINE_SEQ) != seq {
            return false;
        }
        *ultimo = seq;
        true
    }
}

impl Drop for Memoria {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Memory::{MEMORY_MAPPED_VIEW_ADDRESS, UnmapViewOfFile};
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.p as _ });
            windows_sys::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

pub fn aleatorio(buf: &mut [u8]) {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    let r = unsafe { BCryptGenRandom(std::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    assert_eq!(r, 0, "BCryptGenRandom falhou");
}

fn aleatorio_u32() -> u32 {
    let mut b = [0u8; 4];
    aleatorio(&mut b);
    u32::from_le_bytes(b)
}

// ------------------------------------------------------------------------------------------------ convite

const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const VERSAO_CONVITE: u8 = 1;
const MAX_IPS: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Convite {
    pub chave: [u8; 32],
    pub porta: u16,
    pub ips: Vec<Ipv4Addr>,
}

impl Convite {
    pub fn texto(&self) -> String {
        let mut d = vec![VERSAO_CONVITE];
        d.extend_from_slice(&self.chave);
        d.extend_from_slice(&self.porta.to_be_bytes());
        d.push(self.ips.len().min(MAX_IPS) as u8);
        for ip in self.ips.iter().take(MAX_IPS) {
            d.extend_from_slice(&ip.octets());
        }
        let s = base32(&d);
        let grupos: Vec<&str> = s.as_bytes().chunks(6).map(|c| std::str::from_utf8(c).unwrap()).collect();
        format!("RX1-{}", grupos.join("-"))
    }

    pub fn ler(t: &str) -> Result<Convite, String> {
        let t = t.trim().to_ascii_uppercase();
        let t = t.strip_prefix("RX1").ok_or("convite invalido: tem de comecar com RX1-")?;
        let limpo: String = t.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let d = de_base32(&limpo).ok_or("convite invalido: tem letras que nao fazem parte dele")?;
        if d.first() != Some(&VERSAO_CONVITE) || d.len() < 36 {
            return Err("convite invalido ou de outra versao do launcher".into());
        }
        let mut chave = [0u8; 32];
        chave.copy_from_slice(&d[1..33]);
        let porta = u16::from_be_bytes([d[33], d[34]]);
        let n = d[35] as usize;
        if n == 0 || n > MAX_IPS || d.len() != 36 + 4 * n || porta < 1024 {
            return Err("convite incompleto: copie o texto inteiro".into());
        }
        let ips = d[36..].chunks(4).map(|c| Ipv4Addr::new(c[0], c[1], c[2], c[3])).collect();
        Ok(Convite { chave, porta, ips })
    }

    /// Codigo curto da sala (o que o mod mostra no jogo e os dois lados comparam).
    pub fn codigo(&self) -> String {
        base32(&Sha256::digest(self.chave)[..5])[..6].to_string()
    }
}

fn base32(d: &[u8]) -> String {
    let mut s = String::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for &b in d {
        acc = (acc << 8) | b as u32;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            s.push(B32[((acc >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        s.push(B32[((acc << (5 - bits)) & 31) as usize] as char);
    }
    s
}

fn de_base32(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = B32.iter().position(|&x| x == c)? as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Os IPv4 deste PC (rede local e VPN), sem o loopback nem o 169.254.
pub fn meus_ips() -> Vec<Ipv4Addr> {
    let host = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "localhost".into());
    let mut v: Vec<Ipv4Addr> = (host.as_str(), 0)
        .to_socket_addrs()
        .map(|i| i.filter_map(|a| if let SocketAddr::V4(a) = a { Some(*a.ip()) } else { None }).collect())
        .unwrap_or_default();
    v.retain(|ip| !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified());
    v.dedup();
    v
}

// ------------------------------------------------------------------------------------------------ pacotes

const MAGIC_PACOTE: &[u8; 4] = b"RXC1";
const CAB: usize = 16; // magic(4) remetente(4) contador(8)
const OLA: u8 = 1;
const SALA: u8 = 2;
const EST: u8 = 3;
const VIVO: u8 = 4;
const TCHAU: u8 = 5;
const CHEIA: u8 = 6;

struct Cifra {
    aead: ChaCha20Poly1305,
    eu: u32,
    contador: u64,
}

impl Cifra {
    fn nova(chave: &[u8; 32]) -> Cifra {
        Cifra { aead: ChaCha20Poly1305::new(Key::from_slice(chave)), eu: aleatorio_u32(), contador: 0 }
    }

    fn fechar(&mut self, claro: &[u8]) -> Vec<u8> {
        self.contador += 1;
        let mut cab = [0u8; CAB];
        cab[..4].copy_from_slice(MAGIC_PACOTE);
        cab[4..8].copy_from_slice(&self.eu.to_le_bytes());
        cab[8..16].copy_from_slice(&self.contador.to_le_bytes());
        let ct = self.aead.encrypt(Nonce::from_slice(&cab[4..16]), Payload { msg: claro, aad: &cab }).expect("cifrar");
        let mut p = cab.to_vec();
        p.extend_from_slice(&ct);
        p
    }

    /// (remetente, contador, texto claro); None = nao e da sala (chave errada, mexido ou lixo).
    fn abrir(&self, p: &[u8]) -> Option<(u32, u64, Vec<u8>)> {
        if p.len() < CAB + 16 + 1 || &p[..4] != MAGIC_PACOTE {
            return None;
        }
        let rem = u32::from_le_bytes(p[4..8].try_into().ok()?);
        let cont = u64::from_le_bytes(p[8..16].try_into().ok()?);
        let claro = self.aead.decrypt(Nonce::from_slice(&p[4..16]), Payload { msg: &p[CAB..], aad: &p[..CAB] }).ok()?;
        (!claro.is_empty()).then_some((rem, cont, claro))
    }
}

fn nome_limpo(n: &str) -> String {
    let n: String = n.chars().filter(|c| !c.is_control()).take(24).collect();
    let n = n.trim().to_string();
    if n.is_empty() { "Jogador".into() } else { n }
}

// ------------------------------------------------------------------------------------------------ sala

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Fase {
    #[default]
    Fora,
    /// Anfitriao esperando amigos (ou ja com eles).
    Anfitriao,
    /// Convidado mandando OLA ate o anfitriao responder.
    Entrando,
    NaSala,
    /// Convidado sem resposta do anfitriao ha mais de 10 s (continua tentando).
    SemResposta,
}

#[derive(Clone, Debug, Default)]
pub struct Jogador {
    pub lugar: usize,
    pub nome: String,
    pub eu: bool,
    pub jogo: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub fase: Fase,
    pub convite: String,
    pub codigo: String,
    pub jogadores: Vec<Jogador>,
    pub jogo_vivo: bool,
    pub aviso: Option<String>,
}

pub enum Papel {
    Anfitriao { porta: u16, ip_publico: Option<Ipv4Addr> },
    Convidado(Convite),
}

pub struct Sala {
    pub status: Arc<Mutex<Status>>,
    parar: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Sala {
    pub fn iniciar(papel: Papel, nome: &str, memoria: &str) -> Result<Sala, String> {
        let (sock, convite, anfitriao) = match papel {
            Papel::Anfitriao { porta, ip_publico } => {
                let s = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, porta))
                    .map_err(|e| format!("a porta UDP {porta} nao abriu ({e}); outra sala aberta? troque a porta"))?;
                let mut chave = [0u8; 32];
                aleatorio(&mut chave);
                let mut ips: Vec<Ipv4Addr> = ip_publico.into_iter().collect();
                for ip in meus_ips() {
                    if !ips.contains(&ip) {
                        ips.push(ip);
                    }
                }
                if ips.is_empty() {
                    ips.push(Ipv4Addr::LOCALHOST);
                }
                ips.truncate(MAX_IPS);
                (s, Convite { chave, porta, ips }, true)
            }
            Papel::Convidado(c) => {
                let s = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| format!("UDP: {e}"))?;
                (s, c, false)
            }
        };
        sock.set_read_timeout(Some(Duration::from_millis(10))).map_err(|e| e.to_string())?;
        let mem = Memoria::abrir(memoria)?;
        let status = Arc::new(Mutex::new(Status {
            fase: if anfitriao { Fase::Anfitriao } else { Fase::Entrando },
            convite: if anfitriao { convite.texto() } else { String::new() },
            codigo: convite.codigo(),
            ..Default::default()
        }));
        let parar = Arc::new(AtomicBool::new(false));
        let mut m = Motor {
            sock,
            cifra: Cifra::nova(&convite.chave),
            mem,
            codigo: convite.codigo(),
            anfitriao,
            nome: nome_limpo(nome),
            eu: 0,
            jogadores: vec![],
            alvos: convite.ips.iter().map(|ip| SocketAddr::V4(SocketAddrV4::new(*ip, convite.porta))).collect(),
            ouvidos: [(0, 0); MAX],
            ultimo_tempo: [(None, 0); MAX],
            status: status.clone(),
            parar: parar.clone(),
        };
        if anfitriao {
            m.jogadores.push(Par { lugar: 0, nome: m.nome.clone(), addr: None, remetente: 0, contador: 0, visto: Instant::now(), jogo: false });
            m.gravar_sala();
        }
        let thread = std::thread::Builder::new().name("coop".into()).spawn(move || m.rodar()).map_err(|e| e.to_string())?;
        Ok(Sala { status, parar, thread: Some(thread) })
    }

    pub fn ver(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
}

impl Drop for Sala {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Par {
    lugar: usize,
    nome: String,
    /// None = este PC.
    addr: Option<SocketAddr>,
    remetente: u32,
    contador: u64,
    visto: Instant,
    jogo: bool,
}

struct Motor {
    sock: UdpSocket,
    cifra: Cifra,
    mem: Memoria,
    codigo: String,
    anfitriao: bool,
    nome: String,
    eu: usize,
    /// Anfitriao: todos (ele no lugar 0). Convidado: a lista que o anfitriao mandou; o anfitriao tem addr.
    jogadores: Vec<Par>,
    /// Convidado: os enderecos do convite (o que responder primeiro fica).
    alvos: Vec<SocketAddr>,
    /// Convidado: remetente e contador do anfitriao (contra repeticao).
    ouvidos: [(u32, u64); MAX],
    /// Ultimo relogio (offset 8 do estado) entregue de cada lugar, e quando.
    ultimo_tempo: [(Option<Instant>, u32); MAX],
    status: Arc<Mutex<Status>>,
    parar: Arc<AtomicBool>,
}

impl Motor {
    fn rodar(&mut self) {
        let mut buf = [0u8; 2048];
        let mut meu = [0u8; ESTADO];
        let mut ultimo_seq = 0u32;
        let (mut t_meu, mut t_bat, mut t_vivo, mut t_ola) = (Instant::now(), Instant::now() - Duration::from_secs(1), Instant::now(), Instant::now() - Duration::from_secs(2));
        let mut anfitriao_visto = Instant::now();
        while !self.parar.load(Ordering::SeqCst) {
            match self.sock.recv_from(&mut buf) {
                Ok((n, de)) => {
                    if self.receber(&buf[..n], de) && !self.anfitriao {
                        anfitriao_visto = Instant::now();
                    }
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::ConnectionReset) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
            let agora = Instant::now();
            if agora - t_meu >= Duration::from_millis(20) {
                t_meu = agora;
                if self.na_sala() && self.mem.ler_meu(&mut meu, &mut ultimo_seq) {
                    let eu = self.eu;
                    self.passar(None, eu, &meu);
                }
            }
            if agora - t_bat >= Duration::from_millis(500) {
                t_bat = agora;
                self.mem.batida();
                self.atualizar_status();
            }
            if agora - t_vivo >= Duration::from_secs(1) {
                t_vivo = agora;
                let p = [VIVO, self.mem.jogo_vivo() as u8];
                if self.anfitriao {
                    self.jogadores[0].jogo = self.mem.jogo_vivo();
                    let antes = self.jogadores.len();
                    self.jogadores.retain(|j| j.addr.is_none() || j.visto.elapsed() < Duration::from_secs(15));
                    if self.jogadores.len() != antes {
                        self.mudou_sala();
                    }
                    self.para_todos(&p, None);
                } else if let Some(a) = self.addr_anfitriao() {
                    self.mandar(&p, a);
                }
            }
            if !self.anfitriao {
                let fase = self.status.lock().unwrap().fase;
                let sem = anfitriao_visto.elapsed() > Duration::from_secs(10);
                if (fase == Fase::Entrando || sem) && agora - t_ola >= Duration::from_secs(1) {
                    t_ola = agora;
                    let mut p = vec![OLA];
                    p.extend_from_slice(self.nome.as_bytes());
                    for a in self.alvos.clone() {
                        self.mandar(&p, a);
                    }
                }
                if sem && fase == Fase::NaSala {
                    self.status.lock().unwrap().fase = Fase::SemResposta;
                }
            }
        }
        // saindo
        let p = [TCHAU];
        if self.anfitriao {
            self.para_todos(&p, None);
        } else if let Some(a) = self.addr_anfitriao() {
            self.mandar(&p, a);
        }
        self.mem.sair();
        *self.status.lock().unwrap() = Status::default();
    }

    fn na_sala(&self) -> bool {
        self.anfitriao || !self.jogadores.is_empty()
    }

    fn addr_anfitriao(&self) -> Option<SocketAddr> {
        self.jogadores.iter().find(|j| j.lugar == 0).and_then(|j| j.addr)
    }

    fn mandar(&mut self, claro: &[u8], a: SocketAddr) {
        let p = self.cifra.fechar(claro);
        let _ = self.sock.send_to(&p, a);
    }

    fn para_todos(&mut self, claro: &[u8], menos: Option<usize>) {
        let alvos: Vec<SocketAddr> = self.jogadores.iter().filter(|j| Some(j.lugar) != menos).filter_map(|j| j.addr).collect();
        for a in alvos {
            self.mandar(claro, a);
        }
    }

    /// true = pacote valido do anfitriao (convidado).
    fn receber(&mut self, p: &[u8], de: SocketAddr) -> bool {
        let Some((rem, cont, claro)) = self.cifra.abrir(p) else { return false };
        let (tipo, corpo) = (claro[0], &claro[1..]);
        if self.anfitriao {
            self.receber_anfitriao(rem, cont, tipo, corpo, de);
            false
        } else {
            self.receber_convidado(rem, cont, tipo, corpo, de)
        }
    }

    fn receber_anfitriao(&mut self, rem: u32, cont: u64, tipo: u8, corpo: &[u8], de: SocketAddr) {
        let i = self.jogadores.iter().position(|j| j.addr == Some(de) && j.remetente == rem);
        if let Some(i) = i {
            if cont <= self.jogadores[i].contador {
                return; // repetido ou velho
            }
            self.jogadores[i].contador = cont;
            self.jogadores[i].visto = Instant::now();
        }
        match (tipo, i) {
            (OLA, None) => {
                // novo, ou o mesmo PC que voltou (outro remetente): fica no lugar que era dele
                let nome = nome_limpo(&String::from_utf8_lossy(corpo));
                let velho = self.jogadores.iter().position(|j| j.addr == Some(de));
                let lugar = match velho {
                    Some(v) => self.jogadores.remove(v).lugar,
                    None => match (1..MAX).find(|l| !self.jogadores.iter().any(|j| j.lugar == *l)) {
                        Some(l) => l,
                        None => {
                            self.mandar(&[CHEIA], de);
                            return;
                        }
                    },
                };
                self.jogadores.push(Par { lugar, nome, addr: Some(de), remetente: rem, contador: cont, visto: Instant::now(), jogo: false });
                self.jogadores.sort_by_key(|j| j.lugar);
                crate::util::log(format!("co-op: {} entrou (lugar {lugar})", de.ip()));
                self.mudou_sala();
            }
            (OLA, Some(i)) => {
                let lugar = self.jogadores[i].lugar;
                let p = self.pacote_sala(lugar);
                self.mandar(&p, de);
            }
            (EST, Some(i)) if corpo.len() == 1 + ESTADO => {
                let lugar = self.jogadores[i].lugar;
                if corpo[0] as usize == lugar {
                    self.passar(Some(lugar), lugar, &corpo[1..]);
                }
            }
            (VIVO, Some(i)) => {
                self.jogadores[i].jogo = corpo.first() == Some(&1);
            }
            (TCHAU, Some(i)) => {
                self.jogadores.remove(i);
                self.mudou_sala();
            }
            _ => {}
        }
    }

    fn receber_convidado(&mut self, rem: u32, cont: u64, tipo: u8, corpo: &[u8], de: SocketAddr) -> bool {
        if !self.alvos.contains(&de) && self.addr_anfitriao() != Some(de) {
            return false;
        }
        let (r0, c0) = self.ouvidos[0];
        if rem == r0 && cont <= c0 {
            return false;
        }
        if rem != r0 && tipo != SALA && tipo != CHEIA {
            return false; // anfitriao novo so vale a partir da lista da sala
        }
        self.ouvidos[0] = (rem, cont);
        match tipo {
            SALA => {
                let Some((eu, lista)) = ler_sala(corpo) else { return false };
                self.eu = eu;
                let jogo_anf = self.jogadores.iter().find(|j| j.lugar == 0).map(|j| j.jogo).unwrap_or(false);
                self.jogadores = lista
                    .into_iter()
                    .map(|(lugar, nome, jogo)| Par {
                        lugar,
                        nome,
                        addr: (lugar == 0).then_some(de),
                        remetente: 0,
                        contador: 0,
                        visto: Instant::now(),
                        jogo: if lugar == 0 { jogo || jogo_anf } else { jogo },
                    })
                    .collect();
                self.alvos = vec![de];
                self.status.lock().unwrap().fase = Fase::NaSala;
                self.gravar_sala();
            }
            EST if corpo.len() == 1 + ESTADO => {
                let origem = corpo[0] as usize;
                if origem != self.eu {
                    self.passar(Some(0), origem, &corpo[1..]);
                }
            }
            VIVO => {
                if let Some(j) = self.jogadores.iter_mut().find(|j| j.lugar == 0) {
                    j.jogo = corpo.first() == Some(&1);
                }
            }
            TCHAU => {
                self.jogadores.clear();
                self.mem.sair();
                let mut s = self.status.lock().unwrap();
                s.fase = Fase::Entrando;
                s.aviso = Some("O anfitriao fechou a sala.".into());
            }
            CHEIA => {
                self.status.lock().unwrap().aviso = Some("Sala cheia (4 pessoas).".into());
            }
            _ => {}
        }
        if !self.jogadores.is_empty() {
            let mut s = self.status.lock().unwrap();
            if s.fase == Fase::SemResposta {
                s.fase = Fase::NaSala;
            }
        }
        true
    }

    /// Anfitriao: cada amigo manda so para ele, e ele passa a todos. `via` None = deste PC.
    fn passar(&mut self, via: Option<usize>, origem: usize, estado: &[u8]) {
        if origem >= MAX || estado.len() != ESTADO {
            return;
        }
        if via.is_some() && !self.entregar(origem, estado) {
            return;
        }
        let mut p = Vec::with_capacity(2 + ESTADO);
        p.push(EST);
        p.push(origem as u8);
        p.extend_from_slice(estado);
        if self.anfitriao {
            self.para_todos(&p, Some(origem));
        } else if via.is_none() {
            if let Some(a) = self.addr_anfitriao() {
                self.mandar(&p, a);
            }
        }
    }

    /// Entrega ao mod o estado de um amigo; false = velho ou de quem nao esta na sala.
    fn entregar(&mut self, lugar: usize, estado: &[u8]) -> bool {
        if lugar == self.eu || !self.jogadores.iter().any(|j| j.lugar == lugar) {
            return false;
        }
        let tempo = u32::from_le_bytes([estado[8], estado[9], estado[10], estado[11]]);
        let (quando, antes) = self.ultimo_tempo[lugar];
        if quando.is_some_and(|q| q.elapsed() < Duration::from_secs(2)) && (tempo.wrapping_sub(antes) as i32) <= 0 {
            return false;
        }
        self.ultimo_tempo[lugar] = (Some(Instant::now()), tempo);
        self.mem.gravar_estado(lugar, estado);
        true
    }

    fn pacote_sala(&self, para: usize) -> Vec<u8> {
        let mut p = vec![SALA, para as u8, self.jogadores.len() as u8];
        for j in &self.jogadores {
            let n = j.nome.as_bytes();
            let n = &n[..n.len().min(60)];
            p.push(j.lugar as u8);
            p.push(j.jogo as u8);
            p.push(n.len() as u8);
            p.extend_from_slice(n);
        }
        p
    }

    fn mudou_sala(&mut self) {
        self.gravar_sala();
        let lugares: Vec<(usize, SocketAddr)> = self.jogadores.iter().filter_map(|j| j.addr.map(|a| (j.lugar, a))).collect();
        for (l, a) in lugares {
            let p = self.pacote_sala(l);
            self.mandar(&p, a);
        }
    }

    fn gravar_sala(&mut self) {
        let lista: Vec<(usize, String)> = self.jogadores.iter().map(|j| (j.lugar, j.nome.clone())).collect();
        let (codigo, eu) = (self.codigo.clone(), self.eu);
        self.mem.gravar_sala(&codigo, eu, 0, &lista);
        self.atualizar_status();
    }

    fn atualizar_status(&mut self) {
        let vivo = self.mem.jogo_vivo();
        let eu = self.eu;
        let mut s = self.status.lock().unwrap();
        s.jogo_vivo = vivo;
        s.jogadores = self
            .jogadores
            .iter()
            .map(|j| Jogador { lugar: j.lugar, nome: j.nome.clone(), eu: j.lugar == eu, jogo: if j.lugar == eu { vivo } else { j.jogo } })
            .collect();
    }
}

fn ler_sala(c: &[u8]) -> Option<(usize, Vec<(usize, String, bool)>)> {
    let (&eu, &n) = (c.first()?, c.get(1)?);
    let (eu, n) = (eu as usize, n as usize);
    if eu == 0 || eu >= MAX || n == 0 || n > MAX {
        return None;
    }
    let mut v = Vec::new();
    let mut o = 2;
    for _ in 0..n {
        let (l, jogo, tam) = (*c.get(o)? as usize, *c.get(o + 1)? == 1, *c.get(o + 2)? as usize);
        let nome = std::str::from_utf8(c.get(o + 3..o + 3 + tam)?).ok()?;
        if l >= MAX || v.iter().any(|(x, _, _)| *x == l) {
            return None;
        }
        v.push((l, nome_limpo(nome), jogo));
        o += 3 + tam;
    }
    v.iter().any(|(l, _, _)| *l == eu).then_some((eu, v))
}

// ------------------------------------------------------------------------------------------------ preferencias

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Prefs {
    pub nome: String,
    pub porta: u16,
    /// IP publico do anfitriao (opcional, com a porta liberada no roteador): vai no convite.
    pub ip_publico: String,
}

impl Default for Prefs {
    fn default() -> Self {
        Prefs { nome: std::env::var("USERNAME").unwrap_or_else(|_| "Jogador".into()), porta: PORTA_PADRAO, ip_publico: String::new() }
    }
}

pub fn ler_prefs(r: &crate::config::Raiz) -> Prefs {
    std::fs::read_to_string(r.dados().join("coop.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn salvar_prefs(r: &crate::config::Raiz, p: &Prefs) {
    let _ = std::fs::create_dir_all(r.dados());
    if let Ok(t) = serde_json::to_string_pretty(p) {
        let _ = std::fs::write(r.dados().join("coop.json"), t);
    }
}

// ------------------------------------------------------------------------------------------------ testes

#[cfg(test)]
mod testes {
    use super::*;

    /// O lado do mod (o que o coop.rs do LDR Menu faz), para testar sem o jogo.
    struct ModFalso(Memoria);

    impl ModFalso {
        fn abrir(nome: &str) -> ModFalso {
            ModFalso(Memoria::abrir(nome).unwrap())
        }
        fn bater(&self, n: u32) {
            self.0.w32(AT_MOD_BEAT, n);
        }
        fn mandar(&self, estado: &[u8; ESTADO]) {
            let seq = self.0.r32(AT_MINE_SEQ) & !1;
            self.0.w32(AT_MINE_SEQ, seq + 1);
            self.0.gravar(AT_MINE, estado);
            self.0.w32(AT_MINE_SEQ, seq + 2);
        }
        fn sala(&self) -> u32 {
            self.0.r32(AT_ROOM)
        }
        fn eu(&self) -> u32 {
            self.0.r32(AT_ME)
        }
        fn amigo(&self, i: usize) -> (bool, u32, String, Vec<u8>) {
            let at = AT_FRIENDS + i * STRIDE;
            let mut n = [0u8; F_NAME_LEN];
            self.0.ler(at + F_NAME, &mut n);
            let mut e = vec![0u8; ESTADO];
            self.0.ler(at + F_STATE, &mut e);
            let nome = String::from_utf8_lossy(&n).trim_end_matches('\0').to_string();
            (self.0.r32(at + F_HERE) != 0, self.0.r32(at + F_COUNT), nome, e)
        }
    }

    fn estado(marca: u8, tempo: u32) -> [u8; ESTADO] {
        let mut e = [marca; ESTADO];
        e[8..12].copy_from_slice(&tempo.to_le_bytes());
        e
    }

    fn esperar(seg: u64, mut f: impl FnMut() -> bool) -> bool {
        let fim = Instant::now() + Duration::from_secs(seg);
        while Instant::now() < fim {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn convite_ida_e_volta() {
        let c = Convite { chave: [7; 32], porta: 47810, ips: vec![Ipv4Addr::new(192, 168, 1, 248), Ipv4Addr::new(10, 147, 17, 5)] };
        let t = c.texto();
        assert!(t.starts_with("RX1-"));
        assert_eq!(Convite::ler(&t).unwrap(), c);
        // espacos, minusculas e quebras (colado do WhatsApp) passam
        assert_eq!(Convite::ler(&format!("  {}\n", t.to_lowercase().replace('-', " "))).unwrap(), c);
        assert!(Convite::ler(&t[..t.len() - 6]).is_err());
        assert!(Convite::ler("RX1-AAAA").is_err());
        assert!(Convite::ler("oi").is_err());
        assert_eq!(c.codigo().len(), 6);
    }

    #[test]
    fn pacote_cifrado() {
        let mut a = Cifra::nova(&[1; 32]);
        let b = Cifra::nova(&[1; 32]);
        let outra = Cifra::nova(&[2; 32]);
        let p = a.fechar(&[EST, 1, 2, 3]);
        let (rem, cont, claro) = b.abrir(&p).unwrap();
        assert_eq!((rem, cont, claro), (a.eu, 1, vec![EST, 1, 2, 3]));
        assert!(outra.abrir(&p).is_none(), "chave errada");
        let mut mexido = p.clone();
        *mexido.last_mut().unwrap() ^= 1;
        assert!(b.abrir(&mexido).is_none(), "mexido");
        let mut cab = p.clone();
        cab[8] ^= 1; // contador trocado (vai no nonce e no aad)
        assert!(b.abrir(&cab).is_none());
    }

    #[test]
    fn memoria_como_o_mod_le() {
        let nome = format!("Local\\RXL-teste-mem-{}", std::process::id());
        let mut l = Memoria::abrir(&nome).unwrap();
        let m = ModFalso::abrir(&nome);
        assert_eq!(m.0.r32(AT_MAGIC), MAGIC);
        l.gravar_sala("ABC123", 2, 0, &[(0, "Rian".into()), (1, "Joao".into()), (2, "Eu".into())]);
        assert_ne!(m.sala(), 0);
        assert_eq!(m.eu(), 2);
        let (aqui, _, nome0, _) = m.amigo(0);
        assert!(aqui && nome0 == "Rian");
        assert!(!m.amigo(2).0, "o proprio lugar nao aparece como amigo");
        l.gravar_estado(1, &estado(9, 5));
        let (_, n, _, e) = m.amigo(1);
        assert_eq!((n, e[0]), (1, 9));
        assert_eq!(m.0.r32(AT_FRIENDS + STRIDE + F_SEQ) & 1, 0);
        // estado do jogador: so com o jogo vivo (coracao do mod mudando)
        let mut buf = [0u8; ESTADO];
        let mut ult = 0;
        m.mandar(&estado(4, 1));
        assert!(!l.ler_meu(&mut buf, &mut ult));
        m.bater(77);
        l.batida();
        assert!(l.jogo_vivo());
        assert!(l.ler_meu(&mut buf, &mut ult));
        assert_eq!(buf[0], 4);
        assert!(!l.ler_meu(&mut buf, &mut ult), "o mesmo estado nao vai duas vezes");
        l.sair();
        assert_eq!(m.sala(), 0);
        assert!(!m.amigo(0).0);
    }

    #[test]
    fn nome_cortado_em_letra_inteira() {
        let nome = format!("Local\\RXL-teste-nome-{}", std::process::id());
        let mut l = Memoria::abrir(&nome).unwrap();
        let longo = "ç".repeat(60); // 120 bytes
        l.gravar_sala("X", 1, 0, &[(0, longo)]);
        let n = ModFalso::abrir(&nome).amigo(0).2;
        assert!(n.len() <= F_NAME_LEN - 1 && n.chars().all(|c| c == 'ç'));
    }

    /// Anfitriao e dois amigos neste PC (loopback), cada um com o seu "jogo" falso: o estado de cada um chega aos
    /// outros dois, com o nome certo e no lugar certo.
    #[test]
    fn sala_com_tres_no_mesmo_pc() {
        let id = std::process::id();
        let porta = 40000 + (id % 20000) as u16;
        let nomes = [0, 1, 2].map(|i| format!("Local\\RXL-teste-sala-{id}-{i}"));
        let jogos: Vec<ModFalso> = nomes.iter().map(|n| ModFalso::abrir(n)).collect();
        let anf = Sala::iniciar(Papel::Anfitriao { porta, ip_publico: None }, "Rian", &nomes[0]).unwrap();
        let mut convite = Convite::ler(&anf.ver().convite).unwrap();
        convite.ips = vec![Ipv4Addr::LOCALHOST];
        let c1 = Sala::iniciar(Papel::Convidado(convite.clone()), "Joao", &nomes[1]).unwrap();
        let c2 = Sala::iniciar(Papel::Convidado(convite.clone()), "Ana", &nomes[2]).unwrap();
        assert!(esperar(10, || anf.ver().jogadores.len() == 3 && c1.ver().jogadores.len() == 3 && c2.ver().jogadores.len() == 3));
        assert_eq!(c1.ver().fase, Fase::NaSala);
        assert_eq!(c1.ver().codigo, anf.ver().codigo);
        // os lugares saem na ordem de chegada
        let (l1, l2) = (jogos[1].eu() as usize, jogos[2].eu() as usize);
        let mut ls = [l1, l2];
        ls.sort();
        assert_eq!(ls, [1, 2]);
        assert_eq!(jogos[1].amigo(0).2, "Rian");
        assert_eq!(jogos[0].amigo(l2).2, "Ana");
        assert_eq!(jogos[2].amigo(l1).2, "Joao");
        // os tres "jogos" vivos mandando estado
        let mut t = 0u32;
        let ok = esperar(10, || {
            t += 1;
            for (i, j) in jogos.iter().enumerate() {
                j.bater(t);
                j.mandar(&estado(10 + i as u8, t));
            }
            let lugar = [0, l1, l2];
            (0..3).all(|eu| (0..3).filter(|o| *o != eu).all(|o| jogos[eu].amigo(lugar[o]).3[0] == 10 + o as u8))
        });
        assert!(ok, "o estado de cada um chegou aos outros dois");
        assert!(esperar(5, || anf.ver().jogadores.iter().all(|j| j.jogo)));
        // um amigo sai: o anfitriao e o outro amigo ficam sabendo
        drop(c2);
        // saida percebida por tempo sem sinal: folga para o CI lento
        assert!(esperar(15, || anf.ver().jogadores.len() == 2 && c1.ver().jogadores.len() == 2));
        assert!(!jogos[1].amigo(l2).0);
        // o anfitriao fecha: o convidado fica fora da sala no jogo
        drop(anf);
        assert!(esperar(15, || jogos[1].sala() == 0));
        drop(c1);
    }

    #[test]
    fn sala_cheia_e_convite_errado() {
        let id = std::process::id();
        let porta = 40000 + ((id + 7) % 20000) as u16;
        let n = |i: usize| format!("Local\\RXL-teste-cheia-{id}-{i}");
        let anf = Sala::iniciar(Papel::Anfitriao { porta, ip_publico: None }, "A", &n(0)).unwrap();
        let mut c = Convite::ler(&anf.ver().convite).unwrap();
        c.ips = vec![Ipv4Addr::LOCALHOST];
        let amigos: Vec<Sala> = (1..4).map(|i| Sala::iniciar(Papel::Convidado(c.clone()), &format!("B{i}"), &n(i)).unwrap()).collect();
        assert!(esperar(10, || anf.ver().jogadores.len() == 4));
        let quinto = Sala::iniciar(Papel::Convidado(c.clone()), "E", &n(4)).unwrap();
        assert!(esperar(5, || quinto.ver().aviso.is_some()));
        assert_eq!(quinto.ver().fase, Fase::Entrando);
        // chave errada: o anfitriao nem responde
        let mut errado = c.clone();
        errado.chave[0] ^= 1;
        let intruso = Sala::iniciar(Papel::Convidado(errado), "X", &n(5)).unwrap();
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(intruso.ver().fase, Fase::Entrando);
        assert_eq!(anf.ver().jogadores.len(), 4);
        drop(amigos);
    }

    #[test]
    fn porta_ocupada() {
        let id = std::process::id();
        let porta = 40000 + ((id + 13) % 20000) as u16;
        let _a = Sala::iniciar(Papel::Anfitriao { porta, ip_publico: None }, "A", &format!("Local\\RXL-teste-porta-{id}-a")).unwrap();
        let e = Sala::iniciar(Papel::Anfitriao { porta, ip_publico: None }, "B", &format!("Local\\RXL-teste-porta-{id}-b")).err().unwrap();
        assert!(e.contains("porta"));
    }
}

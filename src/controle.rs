//! Entrada XInput somente quando a janela tem foco; sem injeção de teclas no Windows.
use eframe::egui::{self, Event, Key, Modifiers};
use std::collections::VecDeque;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::XboxController::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Cima,
    Baixo,
    Esquerda,
    Direita,
    Confirmar,
    Voltar,
    Anterior,
    Proxima,
    Jogar,
    Editar,
    Teclado,
    RolarCima,
    RolarBaixo,
}

pub struct Controle {
    fila: Arc<Mutex<VecDeque<Acao>>>,
    ativo: Arc<AtomicBool>,
    parar: Arc<AtomicBool>,
    pub conectado: Arc<AtomicBool>,
}

impl Controle {
    pub fn novo(ctx: egui::Context) -> Self {
        let c = Self { fila: Arc::default(), ativo: Arc::default(), parar: Arc::default(), conectado: Arc::default() };
        let (fila, ativo, parar, conectado) = (c.fila.clone(), c.ativo.clone(), c.parar.clone(), c.conectado.clone());
        std::thread::spawn(move || {
            let mut anterior = 0;
            let mut repetidor = Repetidor::default();
            while !parar.load(Ordering::Relaxed) {
                let mut estado = XINPUT_STATE::default();
                // Só o primeiro controle conectado comanda o launcher.
                let presente = (0..4).any(|i| unsafe { XInputGetState(i, &mut estado) } == 0);
                if conectado.swap(presente, Ordering::Relaxed) != presente {
                    ctx.request_repaint();
                }
                let botoes = if presente { estado.Gamepad.wButtons } else { 0 };
                if ativo.load(Ordering::Relaxed) && presente {
                    let mut eventos = Vec::new();
                    for (mascara, acao) in [
                        (XINPUT_GAMEPAD_A, Acao::Confirmar),
                        (XINPUT_GAMEPAD_B, Acao::Voltar),
                        (XINPUT_GAMEPAD_LEFT_SHOULDER, Acao::Anterior),
                        (XINPUT_GAMEPAD_RIGHT_SHOULDER, Acao::Proxima),
                        (XINPUT_GAMEPAD_START, Acao::Jogar),
                        (XINPUT_GAMEPAD_X, Acao::Editar),
                        (XINPUT_GAMEPAD_Y, Acao::Teclado),
                    ] {
                        if botoes & mascara != 0 && anterior & mascara == 0 {
                            eventos.push(acao);
                        }
                    }
                    let direcao = direcao(&estado.Gamepad);
                    if repetidor.passo(direcao, Instant::now()) {
                        eventos.extend(direcao);
                    }
                    if !eventos.is_empty() {
                        let mut f = fila.lock().unwrap();
                        for e in eventos {
                            if f.len() < 16 {
                                f.push_back(e);
                            }
                        }
                        drop(f);
                        ctx.request_repaint();
                    }
                } else {
                    repetidor = Repetidor::default();
                    fila.lock().unwrap().clear();
                }
                anterior = botoes;
                std::thread::sleep(Duration::from_millis(if presente { 16 } else { 500 }));
            }
        });
        c
    }

    pub fn ler(&self, foco: bool) -> Vec<Acao> {
        self.ativo.store(foco, Ordering::Relaxed);
        let a: Vec<_> = self.fila.lock().unwrap().drain(..).collect();
        if foco { a } else { vec![] }
    }
}

impl Drop for Controle {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

fn direcao(g: &XINPUT_GAMEPAD) -> Option<Acao> {
    if g.bLeftTrigger > 180 {
        return Some(Acao::RolarCima);
    }
    if g.bRightTrigger > 180 {
        return Some(Acao::RolarBaixo);
    }
    let x = i32::from(g.sThumbLX);
    let y = i32::from(g.sThumbLY);
    if g.wButtons & XINPUT_GAMEPAD_DPAD_UP != 0 {
        Some(Acao::Cima)
    } else if g.wButtons & XINPUT_GAMEPAD_DPAD_DOWN != 0 {
        Some(Acao::Baixo)
    } else if g.wButtons & XINPUT_GAMEPAD_DPAD_LEFT != 0 {
        Some(Acao::Esquerda)
    } else if g.wButtons & XINPUT_GAMEPAD_DPAD_RIGHT != 0 {
        Some(Acao::Direita)
    } else if x.abs().max(y.abs()) < 16000 {
        None
    } else if x.abs() > y.abs() {
        Some(if x > 0 { Acao::Direita } else { Acao::Esquerda })
    } else {
        Some(if y > 0 { Acao::Cima } else { Acao::Baixo })
    }
}

#[derive(Default)]
struct Repetidor {
    anterior: Option<Acao>,
    proximo: Option<Instant>,
}
impl Repetidor {
    fn passo(&mut self, acao: Option<Acao>, agora: Instant) -> bool {
        if acao != self.anterior {
            self.anterior = acao;
            self.proximo = Some(agora + Duration::from_millis(400));
            return acao.is_some();
        }
        if acao.is_some() && self.proximo.is_some_and(|p| agora >= p) {
            self.proximo = Some(agora + Duration::from_millis(160));
            return true;
        }
        false
    }
}

pub fn tecla(eventos: &mut Vec<Event>, key: Key, shift: bool) {
    for pressed in [true, false] {
        eventos.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers { shift, ..Modifiers::NONE } });
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn zona_morta_extremos_e_repeticao() {
        let mut g = XINPUT_GAMEPAD::default();
        assert_eq!(direcao(&g), None);
        g.sThumbLX = i16::MIN;
        assert_eq!(direcao(&g), Some(Acao::Esquerda));
        g.sThumbLX = 8000;
        assert_eq!(direcao(&g), None);
        let mut r = Repetidor::default();
        let t = Instant::now();
        assert!(r.passo(Some(Acao::Cima), t));
        assert!(!r.passo(Some(Acao::Cima), t + Duration::from_millis(399)));
        assert!(r.passo(Some(Acao::Cima), t + Duration::from_millis(400)));
        assert!(!r.passo(Some(Acao::Cima), t + Duration::from_millis(500)));
        assert!(!r.passo(None, t));
        assert!(r.passo(Some(Acao::Cima), t));
    }
}

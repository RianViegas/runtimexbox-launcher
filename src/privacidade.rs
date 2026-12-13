//! Preferências locais. Nenhuma telemetria ou envio de logs em segundo plano.
use crate::config::Raiz;
use serde::{Deserialize, Serialize};

pub const VERSAO_CONSENTIMENTO: u32 = 1;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Preferencias {
    pub consentimento: u32,
    pub consultas_automaticas: bool,
    pub reduzir_movimento: bool,
    pub permitir_coop: bool,
    pub permitir_remoto: bool,
}

impl Preferencias {
    pub fn aceita(&self) -> bool {
        self.consentimento == VERSAO_CONSENTIMENTO
    }

    pub fn carregar(raiz: &Raiz) -> Self {
        std::fs::read(raiz.dados().join("privacidade.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn salvar(&self, raiz: &Raiz) -> Result<(), String> {
        std::fs::create_dir_all(raiz.dados()).map_err(|_| "Não foi possível criar a pasta de preferências.")?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| "Não foi possível preparar as preferências.")?;
        std::fs::write(raiz.dados().join("privacidade.json"), bytes).map_err(|_| "Não foi possível salvar a privacidade.".into())
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn primeiro_uso_e_campos_ausentes_nao_autorizam_rede() {
        for p in [Preferencias::default(), serde_json::from_str("{}").unwrap()] {
            assert!(!p.aceita());
            assert!(!p.consultas_automaticas && !p.permitir_coop && !p.permitir_remoto);
        }
        assert!(!Preferencias { consentimento: VERSAO_CONSENTIMENTO + 1, ..Default::default() }.aceita());
    }
}

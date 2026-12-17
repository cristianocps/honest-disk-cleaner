use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("falha de E/S em {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("caminho protegido não pode ser removido: {0}")]
    ProtectedPath(PathBuf),

    #[error("falha ao mover para a lixeira: {0}")]
    Trash(String),

    #[error("categoria desconhecida: {0}")]
    UnknownCategory(String),

    #[error("scan cancelado")]
    Cancelled,

    #[error("serialização falhou: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("configuração: {0}")]
    Config(String),

    #[error("{0}")]
    Other(String),
}

impl Error {
    pub fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
        let path = path.into();
        move |source| Error::Io { path, source }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

// Garantia em tempo de compilação de que Error é Serialize-friendly via mensagem.
impl Serialize for Error {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Error {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        let msg = String::deserialize(deserializer)?;
        Ok(Error::Trash(msg))
    }
}

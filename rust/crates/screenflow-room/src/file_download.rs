//! O download de um arquivo do chat, direto do PC de quem mandou. Porta de `Files/FileDownload.cs`. Aqui fica o ponto
//! guardado (cifrado, no mesmo formato da versão em C#), para continuar depois, mesmo com o PC desligado no meio.

use std::path::Path;

use serde_json::Value;

use crate::attachments::ChatFile;
use crate::direct_store::file_json;
use crate::file_shares::full_path;
use crate::json;
use crate::net_time::NetTime;
use crate::stj::{self, Bad};
use crate::text;
use screenflow_security::encrypted_log::EncryptedLog;

/// O pedaço baixado fica ao lado do destino com este fim, até conferir.
pub const PART_SUFFIX: &str = ".sfpart";

/// Onde guardar o ponto do download de `share`.
pub fn state_path(folder: &Path, share: &str) -> std::path::PathBuf {
    folder.join(format!("{share}.state"))
}

/// Onde um download parou.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDownloadCheckpoint {
    pub file: ChatFile,
    pub destination: String,
    pub confirmed: i64,
    pub updated: NetTime,
}

impl FileDownloadCheckpoint {
    /// O JSON gravado (o mesmo da versão em C#).
    pub fn to_json(&self) -> String {
        format!(
            "{{\"File\":{},\"Destination\":{},\"Confirmed\":{},\"Updated\":\"{}\"}}",
            file_json(&self.file),
            json::string(&self.destination),
            self.confirmed,
            self.updated.to_json()
        )
    }

    /// Lê o JSON. `None` se não abre (JSON ruim, tipo errado, sem o arquivo).
    pub fn parse(data: &[u8]) -> Option<Self> {
        let Ok(Value::Object(object)) = serde_json::from_slice::<Value>(data) else { return None };
        let read = || -> Result<Option<Self>, Bad> {
            let file = match stj::object_field(&object, "File")? {
                Some(file) => stj::read_file(file)?,
                None => None,
            };
            let destination = stj::string_field(&object, "Destination")?;
            let confirmed = stj::int_field::<i64>(&object, "Confirmed")?;
            let updated = match object.get("Updated") {
                None => NetTime::MIN,
                Some(Value::String(s)) => NetTime::parse_json(s).ok_or(Bad)?,
                _ => return Err(Bad),
            };
            // Sem o arquivo ou com um texto nulo, não tem o que continuar (no C# isso quebra e vira "não abriu").
            let (Some(file), Some(destination)) = (file, destination) else { return Ok(None) };
            Ok(Some(Self { file, destination, confirmed, updated }))
        };
        read().ok().flatten()
    }

    /// Grava cifrado em `path`.
    pub fn save(&self, path: &Path, key: &[u8]) -> std::io::Result<()> {
        let log = EncryptedLog::new(path, key).map_err(std::io::Error::other)?;
        log.rewrite([self.to_json().as_bytes()])
    }

    /// Lê o ponto guardado em `path` (`None` se não existe ou não abre).
    pub fn read(path: &Path, key: &[u8]) -> Option<Self> {
        if !path.exists() {
            return None;
        }
        let records = EncryptedLog::new(path, key).ok()?.read_all(1).ok()?;
        Self::parse(records.first()?)
    }
}

/// Um download que tinha parado (o ScreenFlow fechou no meio): volta pausado, a partir do que já tinha confirmado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoredDownload {
    pub file: ChatFile,
    /// O destino completo (`Path.GetFullPath`).
    pub destination: String,
    pub received: i64,
}

/// `FileDownload.Restore`: o ponto guardado em `state_path`, se ele vale (arquivo válido, destino, e o nome do arquivo de
/// estado bate com o id do arquivo).
pub fn restore(state_path: &Path, key: &[u8]) -> Option<RestoredDownload> {
    if key.len() != 32 {
        return None;
    }
    let records = EncryptedLog::new(state_path, key).ok()?.read_all(1).ok()?;
    let checkpoint = FileDownloadCheckpoint::parse(records.first()?)?;
    if !checkpoint.file.is_valid() || text::is_null_or_white_space(Some(&checkpoint.destination)) {
        return None;
    }
    if state_path.file_name()?.to_str()? != format!("{}.state", checkpoint.file.share) {
        return None;
    }
    Some(RestoredDownload {
        destination: full_path(&checkpoint.destination),
        received: checkpoint.confirmed.clamp(0, checkpoint.file.size),
        file: checkpoint.file,
    })
}

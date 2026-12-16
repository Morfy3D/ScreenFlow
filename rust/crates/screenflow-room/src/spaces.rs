//! Servidores por rede (1.5.0): os canais do servidor como uma tabela versionada. Porta de `RoomSpaces.cs` (por
//! enquanto só o registro de um canal e a regra do id; a tabela com a junção das versões vem depois).

use uuid::Uuid;

use crate::channels::{RoomChannel, RoomChannelKind};

pub const DEFAULT_CHANNEL_ID: &str = "geral";
pub const CHANNEL_ID_LENGTH: usize = 12;

/// Um canal do servidor: o id fixo, o tipo, o nome, a versão (quem mexeu por último ganha), quem mexeu e se foi apagado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceChannel {
    pub id: String,
    pub kind: RoomChannelKind,
    pub name: String,
    pub version: i64,
    pub author: Uuid,
    pub deleted: bool,
}

impl SpaceChannel {
    pub fn is_default(&self) -> bool {
        self.id == DEFAULT_CHANNEL_ID
    }

    pub fn channel(&self) -> RoomChannel {
        RoomChannel::new(self.kind, self.id.clone())
    }
}

/// "geral" ou 12 letras hexadecimais minúsculas.
pub fn is_valid_channel_id(id: Option<&str>) -> bool {
    id.is_some_and(|id| id == DEFAULT_CHANNEL_ID || (id.len() == CHANNEL_ID_LENGTH && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))))
}

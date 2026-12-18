//! O que as telas mostram (as linhas de `RoomRows.cs`, sem WPF): servidores na coluna da esquerda, conversas diretas e o
//! seu cartão. Quem preenche é o app (com os serviços) ou os dados de demonstração das fotos.

use crate::ui::avatar::{self, Status};

/// Como está a conexão de um servidor (`ServerConnection`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Connection {
    #[default]
    Online,
    Searching,
    NoNetwork,
    Disconnected,
    NeedsKey,
    Failed,
}

impl Connection {
    pub fn is_offline(self) -> bool {
        matches!(self, Connection::Disconnected | Connection::NoNetwork | Connection::NeedsKey | Connection::Failed)
    }
}

/// Um servidor na coluna da esquerda (`ServerRailRow`).
#[derive(Clone, Debug, Default)]
pub struct RailServer {
    pub id: String,
    pub name: String,
    /// A cor escolhida pelo dono (`Space.Color`); a sala da rede não tem.
    pub color: i32,
    /// A sala da rede (Radmin/Tailscale), e não um servidor de verdade.
    pub network_room: bool,
    /// "RADMIN", "TAILSCALE", "REDE LOCAL" ou vazio.
    pub network_label: String,
    pub unread: u32,
    pub selected: bool,
    pub in_voice: bool,
    pub connection: Connection,
    pub hint: String,
}

impl RailServer {
    /// As iniciais: a primeira letra das duas primeiras palavras que começam com letra ou número.
    pub fn initials(&self) -> String {
        let words: Vec<&str> = self.name.split(' ').filter(|w| w.chars().next().is_some_and(char::is_alphanumeric)).collect();
        let Some(first) = words.first() else { return avatar::initial(&self.name) };
        let upper = |w: &str| w.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
        if words.len() > 1 { upper(first) + &upper(words[1]) } else { upper(first) }
    }

    /// A cor da paleta (`SpaceColors`: o mesmo índice da paleta dos avatares).
    pub fn palette(&self) -> usize {
        (self.color.unsigned_abs() as usize) % avatar::PALETTE.len()
    }

    /// O selo da rede no ícone.
    pub fn network_badge(&self) -> &'static str {
        match self.network_label.as_str() {
            "RADMIN" => "RD",
            "TAILSCALE" => "TS",
            "REDE LOCAL" => "LAN",
            _ => "",
        }
    }
}

/// O texto do contador ("99+" acima de 99).
pub fn unread_text(count: u32) -> String {
    if count > 99 { "99+".into() } else { count.to_string() }
}

/// Uma conversa direta na lista do Início.
#[derive(Clone, Debug, Default)]
pub struct DirectRow {
    pub id: String,
    pub name: String,
    pub palette: usize,
    pub online: bool,
    pub status_text: String,
    pub unread: u32,
    pub selected: bool,
    pub key_changed: bool,
}

/// Você: o cartão embaixo da coluna.
#[derive(Clone, Debug)]
pub struct Me {
    pub name: String,
    pub palette: usize,
    pub status: Status,
    pub status_text: String,
    pub muted: bool,
    pub deafened: bool,
}

impl Default for Me {
    fn default() -> Self {
        Me { name: String::new(), palette: 0, status: Status::Online, status_text: "Disponível".into(), muted: false, deafened: false }
    }
}

/// O que está aberto no Início (os botões do topo da coluna).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum HomeSection {
    #[default]
    Friends,
    Streams,
    Stickers,
}

/// Tudo o que a moldura mostra.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub version: String,
    pub me: Me,
    pub servers: Vec<RailServer>,
    pub direct: Vec<DirectRow>,
    pub direct_unread: u32,
    /// O Início (mensagens diretas) está aberto na coluna.
    pub showing_direct: bool,
    pub home_section: HomeSection,
    pub direct_search: String,
    pub notifications_unread: u32,
}

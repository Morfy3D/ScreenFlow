//! Dados de demonstração (como `DemoData.cs`): servidores, conversas e você, para as fotos das telas e os testes.

use crate::model::{Connection, DirectRow, HomeSection, Me, Model, RailServer};
use crate::ui::avatar::Status;

pub fn model() -> Model {
    let server = |id: &str, name: &str, color: i32, label: &str, unread: u32, connection: Connection| RailServer {
        id: id.into(),
        name: name.into(),
        color,
        network_label: label.into(),
        unread,
        connection,
        hint: name.into(),
        ..Default::default()
    };
    let direct = |id: &str, name: &str, palette: usize, online: bool, status: &str, unread: u32| DirectRow {
        id: id.into(),
        name: name.into(),
        palette,
        online,
        status_text: status.into(),
        unread,
        ..Default::default()
    };
    Model {
        version: "v2.0.0".into(),
        me: Me { name: "Gamer do Sofá".into(), palette: 1, status: Status::Online, status_text: "Disponível".into(), ..Default::default() },
        servers: vec![
            server("s1", "Noite de Jogos", 1, "RADMIN", 3, Connection::Online),
            server("s2", "Clube do Filme", 4, "TAILSCALE", 0, Connection::Online),
            server("s3", "Família", 3, "", 0, Connection::Searching),
            server("s4", "Trabalho remoto", 2, "", 0, Connection::Disconnected),
        ],
        direct: vec![
            direct("d1", "Ana", 0, true, "Em voz · Noite de Jogos", 2),
            direct("d2", "Bruno", 2, true, "Jogando Minecraft", 0),
            direct("d3", "Carla", 5, false, "", 0),
        ],
        direct_unread: 2,
        showing_direct: true,
        home_section: HomeSection::Friends,
        direct_search: String::new(),
        notifications_unread: 4,
    }
}

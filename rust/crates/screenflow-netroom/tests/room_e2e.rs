//! Salas da rede em Rust no mesmo PC (127.0.0.1, cada uma na sua porta, ligadas pelo IP como "adicionar pelo IP"): se
//! veem, conversam com confirmação, quem chega recebe o histórico, quem sai avisa, a foto vai em pedaços e a sala
//! privada só deixa entrar quem tem o convite (e continua depois de o dono trocar a chave).

use screenflow_room::blob::{self, RoomBlobRef};
use screenflow_room::private_room::RoomInvite;
use screenflow_netroom::{NetworkRoom, RoomEvent, RoomLocalState, RoomOptions};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

const LOCALHOST: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

struct Room {
    room: NetworkRoom,
    events: Arc<Mutex<Vec<RoomEvent>>>,
}

impl Room {
    fn open(name: &str, configure: impl FnOnce(&mut RoomOptions)) -> Room {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut options = RoomOptions::new(Uuid::new_v4(), 0);
        options.broadcast_targets = Arc::new(Vec::new);
        {
            let events = events.clone();
            options.events = Some(Arc::new(move |event| events.lock().unwrap().push(event)));
        }
        configure(&mut options);
        let room = NetworkRoom::new(options, RoomLocalState::new(name));
        room.start();
        assert!(room.is_running(), "{:?}", room.error());
        Room { room, events }
    }

    fn link(&self, other: &Room) {
        self.room.add_manual_peer(LOCALHOST, Some(other.room.port()));
    }

    fn sees(&self, other: &Room) -> bool {
        self.room.peers().iter().any(|p| p.id == other.room.self_id())
    }

    fn count(&self, pick: impl Fn(&RoomEvent) -> bool) -> usize {
        self.events.lock().unwrap().iter().filter(|e| pick(e)).count()
    }

    fn messages_from(&self, author: Uuid) -> Vec<String> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                RoomEvent::MessageReceived(m) if m.author_id == author => Some(m.text.clone()),
                _ => None,
            })
            .collect()
    }
}

fn wait_until(what: &str, timeout: Duration, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + timeout;
    while !done() {
        assert!(Instant::now() < deadline, "esperando {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn rooms_see_each_other_chat_with_acks_and_say_goodbye() {
    let ana = Room::open("Ana", |_| {});
    let bia = Room::open("Bia", |_| {});
    ana.link(&bia);
    wait_until("as duas se verem", Duration::from_secs(5), || ana.sees(&bia) && bia.sees(&ana));
    let seen = bia.room.peers().into_iter().find(|p| p.id == ana.room.self_id()).unwrap();
    assert_eq!(seen.presence.name, "Ana");
    assert!(seen.presence.supports_channels());

    // Chat no geral e num canal: chega uma vez só, com o nome que a presença diz.
    let sent = ana.room.send_chat("  oi\r\nBia ", None, None, None, None, None, None).unwrap();
    assert_eq!(sent.text, "oi\nBia");
    ana.room.send_chat("no canal", None, Some("jogos"), None, None, None, None).unwrap();
    assert!(ana.room.send_chat("   ", None, None, None, None, None, None).is_none());
    wait_until("as mensagens", Duration::from_secs(5), || bia.messages_from(ana.room.self_id()).len() >= 2);
    let received: Vec<_> = bia.room.messages().into_iter().filter(|m| m.author_id == ana.room.self_id()).collect();
    assert_eq!(received.len(), 2);
    assert_eq!(received[0].author_name, "Ana");
    assert_eq!(received[1].channel.as_deref(), Some("jogos"));
    // A confirmação chegou antes do primeiro reenvio (450 ms): nada fica esperando nem é reenviado.
    wait_until("as confirmações", Duration::from_millis(400), || ana.room.awaiting_ack() == 0);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(bia.messages_from(ana.room.self_id()).len(), 2);

    // O nome muda e a sala fica sabendo.
    let mut local = ana.room.local();
    local.name = "Ana Clara".into();
    ana.room.update_local(local);
    wait_until("o nome novo", Duration::from_secs(5), || {
        bia.room.peers().iter().any(|p| p.id == ana.room.self_id() && p.presence.name == "Ana Clara")
    });

    // Quem fecha avisa: some na hora, sem esperar o tempo sem sinal.
    let ana_id = ana.room.self_id();
    ana.room.stop();
    wait_until("a saída", Duration::from_secs(2), || !bia.room.peers().iter().any(|p| p.id == ana_id));
    assert_eq!(bia.count(|e| matches!(e, RoomEvent::PeerLeft(p) if p.id == ana_id)), 1);
}

#[test]
fn newcomer_gets_the_recent_history() {
    let ana = Room::open("Ana", |_| {});
    let bia = Room::open("Bia", |_| {});
    ana.link(&bia);
    wait_until("as duas se verem", Duration::from_secs(5), || ana.sees(&bia) && bia.sees(&ana));
    for i in 0..3 {
        ana.room.send_chat(&format!("mensagem {i}"), None, None, None, None, None, None);
    }
    wait_until("as mensagens", Duration::from_secs(5), || bia.messages_from(ana.room.self_id()).len() == 3);

    // Carla abre depois: pede o histórico aos primeiros que aparecem e recebe as mensagens antigas (uma vez cada).
    let carla = Room::open("Carla", |_| {});
    carla.link(&bia);
    wait_until("o histórico", Duration::from_secs(5), || carla.messages_from(ana.room.self_id()).len() == 3);
    let history: Vec<_> = carla.room.messages();
    assert!(history.iter().all(|m| m.history), "{history:?}");
    assert_eq!(history.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(), ["mensagem 0", "mensagem 1", "mensagem 2"]);
}

#[test]
fn avatar_travels_in_chunks() {
    let photo: Vec<u8> = (0..5000u32).map(|i| (i * 7 % 251) as u8).collect();
    let id = blob::id_of(&photo);
    let ana = {
        let (photo, id) = (photo.clone(), id.clone());
        Room::open("Ana", move |o| {
            o.blob_source = Some(Arc::new(move |wanted| (wanted == id).then(|| photo.clone())));
        })
    };
    let mut local = ana.room.local();
    local.avatar = Some(RoomBlobRef { id: id.clone(), size: photo.len() as i32 });
    ana.room.update_local(local);
    let bia = Room::open("Bia", |o| o.has_blob = Some(Arc::new(|_| false)));
    bia.link(&ana);
    wait_until("a foto", Duration::from_secs(10), || bia.count(|e| matches!(e, RoomEvent::BlobReceived(..))) > 0);
    let events = bia.events.lock().unwrap();
    let (got_id, got) = events
        .iter()
        .find_map(|e| match e {
            RoomEvent::BlobReceived(i, d) => Some((i.clone(), d.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(got_id, id);
    assert_eq!(got, photo);
}

#[test]
fn private_room_keeps_outsiders_out_and_survives_a_new_key() {
    let ana = Room::open("Ana", |_| {});
    let invite = RoomInvite::create(ana.room.self_id());
    ana.room.use_private_room(Some(&invite), false, None);
    let bia = Room::open("Bia", |_| {});
    bia.room.use_private_room(Some(&invite), false, None);
    let intruso = Room::open("Intruso", |_| {});
    bia.link(&ana);
    intruso.link(&ana);
    intruso.link(&bia);
    wait_until("a sala privada", Duration::from_secs(5), || ana.sees(&bia) && bia.sees(&ana));
    ana.room.send_chat("só nós", None, None, None, None, None, None);
    wait_until("a mensagem lacrada", Duration::from_secs(5), || bia.messages_from(ana.room.self_id()).len() == 1);
    std::thread::sleep(Duration::from_millis(1500));
    assert!(!intruso.sees(&ana) && !intruso.sees(&bia));
    assert!(!ana.sees(&intruso) && !bia.sees(&intruso));
    assert!(intruso.room.messages().is_empty());

    // O dono troca a chave: Bia recebe a nova (cifrada só para ela) e a conversa continua.
    let next = ana.room.rotate_key(&[]).expect("Ana é a dona");
    assert_eq!(next.epoch, 1);
    assert!(bia.room.rotate_key(&[]).is_none());
    wait_until("a chave nova", Duration::from_secs(5), || bia.room.keys().epoch() == 1);
    assert_eq!(bia.count(|e| matches!(e, RoomEvent::KeyChanged(i) if i.secret == next.secret && i.owner == ana.room.self_id())), 1);
    ana.room.send_chat("chave nova", None, None, None, None, None, None);
    wait_until("a mensagem na chave nova", Duration::from_secs(5), || bia.messages_from(ana.room.self_id()).len() == 2);
}

#[test]
fn owner_sees_pending_and_approved_only_room_drops_others() {
    let ana = Room::open("Ana", |_| {});
    let invite = RoomInvite::create(ana.room.self_id());
    ana.room.use_private_room(Some(&invite), true, Some(Vec::new()));
    let bia = Room::open("Bia", |_| {});
    bia.room.use_private_room(Some(&invite), true, None);
    bia.link(&ana);
    // Bia tem o convite, mas não foi aprovada: a dona vê o pedido e não a deixa entrar.
    wait_until("o pedido", Duration::from_secs(5), || ana.room.pending().get(&bia.room.self_id()).is_some_and(|n| n == "Bia"));
    assert!(!ana.sees(&bia));
    ana.room.set_roster(true, vec![bia.room.self_id()]);
    assert!(ana.room.pending().is_empty());
    wait_until("a aprovação", Duration::from_secs(5), || ana.sees(&bia) && bia.sees(&ana));
}

#[test]
fn blocked_person_is_not_heard() {
    let ana = Room::open("Ana", |_| {});
    let bia = Room::open("Bia", |_| {});
    ana.link(&bia);
    wait_until("as duas se verem", Duration::from_secs(5), || ana.sees(&bia) && bia.sees(&ana));
    ana.room.set_blocked(bia.room.self_id(), true);
    assert!(!ana.sees(&bia));
    bia.room.send_chat("me ouve?", None, None, None, None, None, None);
    std::thread::sleep(Duration::from_millis(2500));
    assert!(!ana.sees(&bia));
    assert!(ana.messages_from(bia.room.self_id()).is_empty());
}

#[test]
fn live_message_belongs_to_whoever_sent_it() {
    use screenflow_room::packet::{self, PresenceFlags, RoomChatMessage, RoomPresence};
    let bia = Room::open("Bia", |_| {});
    // Um PC que diz se chamar "Real" na presença e manda uma mensagem assinada como outra pessoa.
    let socket = std::net::UdpSocket::bind((LOCALHOST, 0)).unwrap();
    let target = (LOCALHOST, bia.room.port());
    let real = Uuid::new_v4();
    let someone_else = Uuid::new_v4();
    socket.send_to(&packet::presence(real, &RoomPresence::new("Real", "1.8.5", PresenceFlags::CHANNELS)), target).unwrap();
    wait_until("a presença", Duration::from_secs(5), || bia.room.peers().iter().any(|p| p.id == real));
    let mut forged = RoomChatMessage::new(someone_else, "Falso", 77, 0, "olá");
    forged.time_ms = 1; // relógio muito atrasado: vale a hora de chegada
    socket.send_to(&packet::chat(real, &forged), target).unwrap();
    wait_until("a mensagem", Duration::from_secs(5), || !bia.room.messages().is_empty());
    let message = bia.room.messages().remove(0);
    assert_eq!((message.author_id, message.author_name.as_str()), (real, "Real"));
    assert!(message.time_ms > 1_000_000_000_000);
    // A confirmação volta para quem mandou, com o autor e o id do pacote.
    let mut buffer = [0u8; 1500];
    socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut acked = false;
    while let Ok((length, _)) = socket.recv_from(&mut buffer) {
        if let Some((packet::RoomPacketType::ChatAck, _)) = packet::read_header(&buffer[..length]) {
            assert_eq!(packet::read_chat_ack(packet::body(&buffer[..length])), Some((someone_else, 77)));
            acked = true;
            break;
        }
    }
    assert!(acked);
}

// Chaves públicas P-256 no formato da presença (0x04 + X + Y; a sala não confere a curva, só o formato).
const ANA_KEY: &str = "BBERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERERE=";
const BIA_KEY: &str = "BCIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiIiI=";

#[test]
fn direct_packets_reach_only_their_recipient_from_someone_with_a_key() {
    let ana = Room::open("Ana", |o| o.identity_key = Some(ANA_KEY.into()));
    let bia = Room::open("Bia", |o| o.identity_key = Some(BIA_KEY.into()));
    let caio = Room::open("Caio", |_| {});
    ana.link(&bia);
    caio.link(&bia);
    wait_until("se verem", Duration::from_secs(5), || ana.sees(&bia) && bia.sees(&ana) && bia.sees(&caio) && caio.sees(&bia));
    assert_eq!(bia.room.identity_key_of(ana.room.self_id()).as_deref(), Some(ANA_KEY));
    assert_eq!(bia.room.identity_key_of(caio.room.self_id()), None);
    assert_eq!(bia.room.address_of(ana.room.self_id()).map(|a| a.is_loopback()), Some(true));
    assert!(bia.room.name_at(LOCALHOST).is_some());
    assert!(!ana.room.send_direct(Uuid::new_v4(), b"ninguem"));

    let direct = |to: Uuid, tail: &[u8]| {
        let mut body = to.as_bytes().to_vec();
        body.extend_from_slice(tail);
        body
    };
    let to_bia = direct(bia.room.self_id(), b"para a Bia");
    let to_caio = direct(caio.room.self_id(), b"para o Caio");
    // Para outra pessoa e de quem não anuncia chave: a Bia ignora.
    assert!(ana.room.send_direct(bia.room.self_id(), &screenflow_room::direct::direct_packet(ana.room.self_id(), &to_caio).unwrap()));
    assert!(caio.room.send_direct(bia.room.self_id(), &screenflow_room::direct::direct_packet(caio.room.self_id(), &to_bia).unwrap()));
    assert!(ana.room.send_direct(bia.room.self_id(), &screenflow_room::direct::direct_ack_packet(ana.room.self_id(), &to_bia).unwrap()));
    let received = |room: &Room| -> Vec<screenflow_netroom::RoomDirectPacket> {
        room.events.lock().unwrap().iter().filter_map(|e| if let RoomEvent::DirectReceived(d) = e { Some(d.clone()) } else { None }).collect()
    };
    wait_until("o pacote privado", Duration::from_secs(3), || !received(&bia).is_empty());
    std::thread::sleep(Duration::from_millis(300));
    let got = received(&bia);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].kind, screenflow_room::packet::RoomPacketType::DirectAck);
    assert_eq!(got[0].sender, ana.room.self_id());
    assert_eq!(got[0].sender_name, "Ana");
    assert_eq!(got[0].identity_key, ANA_KEY);
    assert_eq!(got[0].body, to_bia);
    assert!(received(&caio).is_empty());

    // Enxurrada: passa o que cabe no limite (24 de uma vez, 8 por segundo), o resto é descartado.
    let flood = screenflow_room::direct::direct_packet(ana.room.self_id(), &to_bia).unwrap();
    for _ in 0..60 {
        ana.room.send_direct(bia.room.self_id(), &flood);
    }
    wait_until("a enxurrada", Duration::from_secs(3), || received(&bia).len() >= 20);
    std::thread::sleep(Duration::from_millis(300));
    let total = received(&bia).len();
    assert!((20..=30).contains(&total), "{total}");
}

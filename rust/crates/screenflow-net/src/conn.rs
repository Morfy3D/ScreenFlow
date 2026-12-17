//! Uma conexão de controle TCP (do servidor e de quem transmite). As mensagens saem por uma fila e uma thread de escrita (como o `SendAsync`
//! do C#, que nunca trava quem manda): uma pessoa com a rede parada não segura a thread de quem transmite nem as
//! outras pessoas. Quem para de ler por tempo demais (fila cheia ou escrita parada) é desconectado.

use std::io::{self, Read};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use screenflow_protocol::control::{framing, ControlMessage, FramingError, Received};

/// Mensagens esperando para sair. Mais que isso: a pessoa parou de ler e é desconectada.
const QUEUE: usize = 1024;
/// Uma escrita parada por mais que isso derruba a conexão.
const WRITE_TIMEOUT: Duration = Duration::from_secs(20);

enum Outgoing {
    Frame(Vec<u8>),
    Close,
}

pub struct Conn {
    stream: TcpStream,
    queue: Mutex<Option<SyncSender<Outgoing>>>,
    closed: AtomicBool,
}

impl Conn {
    pub fn new(stream: TcpStream) -> io::Result<Arc<Self>> {
        stream.set_nodelay(true)?;
        stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
        let mut writer = stream.try_clone()?;
        let (sender, receiver) = mpsc::sync_channel::<Outgoing>(QUEUE);
        let conn = Arc::new(Self { stream, queue: Mutex::new(Some(sender)), closed: AtomicBool::new(false) });
        let weak = Arc::downgrade(&conn);
        std::thread::Builder::new().name("ScreenFlow controle: envio".into()).spawn(move || {
            use std::io::Write;
            for outgoing in receiver {
                match outgoing {
                    Outgoing::Frame(frame) => {
                        if writer.write_all(&frame).and_then(|_| writer.flush()).is_err() {
                            break;
                        }
                    }
                    Outgoing::Close => break,
                }
            }
            let _ = writer.shutdown(Shutdown::Both);
            if let Some(conn) = weak.upgrade() {
                conn.closed.store(true, Ordering::SeqCst);
            }
        })?;
        Ok(conn)
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Põe a mensagem na fila. Falso se a conexão já fechou (ou acabou de fechar por estar parada).
    pub fn send(&self, message: &ControlMessage) -> bool {
        self.push(Outgoing::Frame(framing::serialize(message)))
    }

    /// Manda a mensagem e fecha depois dela.
    pub fn send_then_close(&self, message: &ControlMessage) {
        self.send(message);
        self.close_after_pending();
    }

    /// Fecha depois de mandar o que já está na fila.
    pub fn close_after_pending(&self) {
        if let Some(queue) = self.queue.lock().unwrap().take() {
            // Fila cheia: fecha na hora (quem não lê não vai receber o resto).
            if queue.try_send(Outgoing::Close).is_err() {
                self.close_now();
            }
        }
    }

    /// Fecha agora, sem despedida (quem assiste reconecta sozinho). A leitura em andamento termina com erro.
    pub fn close_now(&self) {
        self.closed.store(true, Ordering::SeqCst);
        self.queue.lock().unwrap().take();
        let _ = self.stream.shutdown(Shutdown::Both);
    }

    fn push(&self, outgoing: Outgoing) -> bool {
        if self.is_closed() {
            return false;
        }
        let guard = self.queue.lock().unwrap();
        let Some(queue) = guard.as_ref() else { return false };
        match queue.try_send(outgoing) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                drop(guard);
                self.close_now();
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// Uma cópia para ler (uma só thread lê de cada conexão).
    pub fn reader(&self) -> io::Result<Reader> {
        Ok(Reader { stream: self.stream.try_clone()?, deadline: None })
    }
}

/// Lê as mensagens de uma conexão. Com prazo (o handshake inteiro), cada leitura espera só o que falta dele.
pub struct Reader {
    stream: TcpStream,
    deadline: Option<Instant>,
}

impl Reader {
    pub fn set_deadline(&mut self, deadline: Option<Instant>) {
        self.deadline = deadline;
        if deadline.is_none() {
            let _ = self.stream.set_read_timeout(None);
        }
    }

    pub fn read(&mut self, maximum_bytes: usize) -> Result<Received, FramingError> {
        framing::read(self, maximum_bytes)
    }
}

impl Read for Reader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if let Some(deadline) = self.deadline {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.stream.set_read_timeout(Some(left.max(Duration::from_millis(1))))?;
        }
        self.stream.read(buffer)
    }
}

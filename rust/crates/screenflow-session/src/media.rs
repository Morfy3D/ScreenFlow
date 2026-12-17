//! O que a sessão de quem transmite pede ao sistema: a captura da tela (ou da câmera), já convertida e entregue ao
//! encoder, e o som em pacotes Opus. No Windows: DXGI/WGC, o conversor de cor na GPU e o WASAPI (`ScreenFlow.Infrastructure`
//! da versão em C#). Nos testes: imagens sintéticas pelo encoder de software.

use screenflow_control::area::RemoteInputArea;
use screenflow_ffmpeg::video::{EncodedPacket, VideoEncoder};
use screenflow_media::audio::AudioProfile;
use screenflow_media::display::{CaptureTarget, DisplayMonitor};
use screenflow_media::layout::CaptureArea;
use std::any::Any;
use std::time::Duration;

/// A câmera junto com a tela: vai numa segunda faixa de vídeo, num quadrinho por cima da tela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraOverlay {
    pub device_id: String,
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub fps: i32,
}

/// Uma captura aberta (tela, janela ou câmera). Roda numa thread só (a do pipeline).
pub trait CaptureSource: Send {
    /// "DXGI Desktop Duplication", "Windows.Graphics.Capture"…
    fn backend(&self) -> String;
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    /// A origem sumiu (janela fechada, monitor desligado): recriar na hora só repete a falha.
    fn lost(&self) -> bool {
        false
    }
    /// A origem mudou de tamanho: a captura precisa ser refeita.
    fn size_changed(&self) -> bool {
        false
    }
    /// O `ID3D11Device*` em que os quadros estão (para o encoder receber a textura sem cópia), ou nada.
    fn d3d11_device(&self) -> Option<usize> {
        None
    }
    /// Espera um quadro novo. O instante dele (relógio de mídia, µs), ou nada se o prazo acabou sem quadro.
    fn wait_for_frame(&mut self, timeout: Duration) -> Option<i64>;
    /// Prepara a saída no tamanho do vídeo (o conversor de cor e a escala).
    fn configure_output(&mut self, width: i32, height: i32, fps: i32) -> Result<(), String>;
    /// Converte o último quadro e entrega ao encoder (pela textura ou pela CPU, conforme o encoder).
    fn encode(&mut self, encoder: &mut VideoEncoder, timestamp_us: i64) -> Result<Vec<EncodedPacket>, String>;
}

/// Um pacote Opus pronto do som capturado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioPacket {
    pub data: Vec<u8>,
    pub timestamp_us: i64,
}

pub type AudioSink = Box<dyn Fn(AudioPacket) + Send + Sync>;

/// O som que vai junto (o do PC, ou só um app). Começa pausado; os pacotes vão para quem foi dado em `start`.
pub trait AudioSource: Send {
    fn description(&self) -> String;
    fn set_paused(&self, paused: bool);
    fn start(&mut self, sink: AudioSink) -> Result<(), String>;
    /// Avisos para quem transmite ("o som do app X não pôde ser separado…").
    fn take_notices(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// O sistema por trás da transmissão.
pub trait MediaBackend: Send + Sync {
    fn open_capture(&self, target: &CaptureTarget, monitor: Option<&DisplayMonitor>, fps: i32, area: &CaptureArea) -> Result<Box<dyn CaptureSource>, String>;
    fn open_camera(&self, camera: &CameraOverlay, fps: i32) -> Result<Box<dyn CaptureSource>, String>;
    fn open_audio(&self, profile: &AudioProfile) -> Result<Box<dyn AudioSource>, String>;
    /// (1.6.0, segurança) Onde o mouse do controle remoto pode andar: a área transmitida. Nada: o mouse não anda.
    fn input_area(&self, target: &CaptureTarget, monitor: Option<&DisplayMonitor>, area: &CaptureArea) -> Option<RemoteInputArea> {
        let _ = (target, monitor, area);
        None
    }
    /// Liga o modo de desempenho da transmissão (relógio de 1 ms, sem economia de energia, prioridade) enquanto o valor
    /// devolvido existir.
    fn performance(&self) -> Box<dyn Any + Send> {
        Box::new(())
    }
}

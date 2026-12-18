//! A versão em C# (1.8.5) assistindo ao host em Rust no mesmo PC: o `ViewerSession` de verdade da 1.8.5 (sem janela, pelo
//! projeto `tests/ScreenFlow.Interop`) confere a assinatura do host, pede o PIN, decodifica o vídeo e recebe o som. Só roda
//! onde `SCREENFLOW_CSHARP_INTEROP` aponta para o executável (o CI "Rust (Windows)" compila e aponta; lá é obrigatório).

mod support;

use screenflow_media::quality::VideoCodec;
use screenflow_security::signer::{fingerprint, SpaceSigner};
use screenflow_session::host::{HostOptions, HostSession};
use std::net::{IpAddr, Ipv4Addr};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use support::{event_log, screen_target, software_h264, FakeBackend};

fn interop_exe() -> Option<String> {
    match std::env::var("SCREENFLOW_CSHARP_INTEROP") {
        Ok(path) if !path.is_empty() => Some(path),
        _ => {
            assert!(!(cfg!(windows) && std::env::var_os("CI").is_some()), "SCREENFLOW_CSHARP_INTEROP não definido no CI do Windows");
            eprintln!("SCREENFLOW_CSHARP_INTEROP não definido: teste pulado.");
            None
        }
    }
}

#[test]
fn csharp_viewer_watches_rust_host() {
    let Some(exe) = interop_exe() else { return };
    if !support::ffmpeg_ready() {
        return;
    }
    let signer = Arc::new(SpaceSigner::create());
    let localhost = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut options = HostOptions::new("PC Rust", localhost, screen_target(320, 192), vec![software_h264()]);
    options.broadcast_address = localhost;
    options.media_port = 0;
    options.control_port = 0;
    options.discovery_port = 0;
    options.pin = Some("2468".into());
    options.fps = 30;
    options.bitrate_kbps = 2000;
    options.preferred_codec = Some(VideoCodec::H264);
    options.audio_enabled = true;
    let (sink, _) = event_log();
    let host = HostSession::new(options, Arc::new(FakeBackend { audio: true, ..Default::default() }), sink, Some(signer.clone()), None);
    host.start().expect("host iniciado");
    let port = host.listening_addresses()[0].port();

    let mut child = Command::new(&exe)
        .args(["viewer", &port.to_string(), "2468"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("viewer em C# aberto");
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut watched = false;
    while child.try_wait().expect("viewer em C#").is_none() {
        watched |= host.viewers().iter().any(|v| v.name == "Viewer C#");
        if Instant::now() > deadline {
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let result = child.wait_with_output().expect("saída do viewer em C#");
    let stdout = String::from_utf8_lossy(&result.stdout);
    let all = format!("{stdout}\n--- stderr ---\n{}", String::from_utf8_lossy(&result.stderr));
    host.stop();
    assert!(result.status.success(), "o viewer em C# não terminou bem:\n{all}");
    assert!(watched, "o host não viu o viewer em C#:\n{all}");
    let lines: Vec<Vec<&str>> = stdout.lines().map(|l| l.split(' ').collect()).collect();
    let find = |what: &str| lines.iter().filter(|l| l[0] == what).collect::<Vec<_>>();

    // A identidade: primeira vez, a mesma impressão digital da chave que o host em Rust assina.
    let expected = fingerprint(signer.public_key());
    assert_eq!(find("identity").iter().map(|l| l[1..].join(" ")).collect::<Vec<_>>(), [format!("New {expected}")], "{all}");
    assert_eq!(find("fingerprint")[0][1], expected, "{all}");
    // O PIN pedido uma vez, sem dizer que estava errado.
    assert_eq!(find("pin").iter().map(|l| l[1]).collect::<Vec<_>>(), ["0"], "{all}");
    assert!(find("state").iter().any(|l| l[1] == "Connected"), "{all}");
    // O vídeo decodificado na cor do quadro sintético (avermelhado).
    let frame = &find("frame")[0];
    assert_eq!((frame[1], frame[2]), ("320", "192"), "{all}");
    let (r, b): (i32, i32) = (frame[3].parse().unwrap(), frame[5].parse().unwrap());
    assert!(r > b + 40, "cor r={r} b={b}\n{all}");
    assert_eq!(find("stats")[0][1..], ["H.264", "320", "192"], "{all}");
    // O som: o Opus do host em Rust decodificado pelo player da 1.8.5 (o medidor andou).
    let audio = &find("audio")[0];
    assert!(audio[1].parse::<i64>().unwrap() >= 10, "{all}");
    assert!(audio[2].parse::<f32>().unwrap() > 0.0, "{all}");
}

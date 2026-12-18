use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2Environment, ICoreWebView2Controller, ICoreWebView2Environment,
};
use webview2_com::{CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIFactory2, IDXGISwapChain1};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetSystemMetrics, HWND_TOPMOST, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, ShowWindow,
    SW_SHOWNOACTIVATE, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSW, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    WS_POPUP, WS_VISIBLE,
};
use windows::core::{HSTRING, PCWSTR, w};

const BACKGROUND: egui::Color32 = egui::Color32::from_rgb(0x09, 0x0E, 0x1C);
const MINT: egui::Color32 = egui::Color32::from_rgb(0x2E, 0xE6, 0xA6);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x8B, 0x6C, 0xFF);
const CYAN: egui::Color32 = egui::Color32::from_rgb(0x22, 0xD3, 0xEE);

pub fn run() {
    let screenshot = std::env::args().skip_while(|a| a != "--screenshot").nth(1);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 640.0]).with_position([10.0, 10.0]).with_title("ScreenFlow (protótipo)"),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    let result = eframe::run_native("ScreenFlow", options, Box::new(move |cc| Ok(Box::new(Spike::new(cc, screenshot)))));
    if let Err(e) = result {
        eprintln!("eframe falhou: {e}");
        std::process::exit(1);
    }
}

struct Spike {
    started: Instant,
    screenshot: Option<String>,
    report: Vec<String>,
    _webview: Option<ICoreWebView2Controller>,
    stop: Arc<AtomicBool>,
    done: bool,
}

impl Spike {
    fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<String>) -> Self {
        let mut report = Vec::new();
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.window_fill = BACKGROUND;
        cc.egui_ctx.set_global_style(style);
        if let Some(info) = cc.wgpu_render_state.as_ref().map(|s| s.adapter.get_info()) {
            report.push(format!("wgpu: {} ({:?}, {:?})", info.name, info.backend, info.device_type));
        }
        let parent = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => HWND(h.hwnd.get() as *mut _),
            other => {
                report.push(format!("sem HWND: {other:?}"));
                return Spike { started: Instant::now(), screenshot, report, _webview: None, stop: Arc::default(), done: false };
            }
        };
        let stop = Arc::new(AtomicBool::new(false));
        match video_child(parent, stop.clone()) {
            Ok(adapter) => report.push(format!("vídeo D3D11 no HWND filho: ok ({adapter})")),
            Err(e) => report.push(format!("vídeo D3D11 no HWND filho: FALHOU {e}")),
        }
        let webview = match webview(parent) {
            Ok(c) => {
                report.push("WebView2: ok".into());
                Some(c)
            }
            Err(e) => {
                report.push(format!("WebView2: FALHOU {e}"));
                None
            }
        };
        match overlay() {
            Ok(()) => report.push("janela transparente por cima: ok".into()),
            Err(e) => report.push(format!("janela transparente por cima: FALHOU {e}")),
        }
        for line in &report {
            eprintln!("{line}");
        }
        Spike { started: Instant::now(), screenshot, report, _webview: webview, stop, done: false }
    }
}

impl eframe::App for Spike {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::left("nav").exact_size(220.0).frame(egui::Frame::new().fill(egui::Color32::from_rgb(0x0E, 0x15, 0x2A)).inner_margin(16.0)).show(ui, |ui| {
            ui.label(egui::RichText::new("ScreenFlow").size(22.0).strong().color(MINT));
            ui.add_space(16.0);
            for (i, item) in ["Início", "Transmitir", "Assistir", "Chat", "Rede privada", "Configurações"].iter().enumerate() {
                let fill = if i == 1 { egui::Color32::from_rgba_unmultiplied(0x2E, 0xE6, 0xA6, 40) } else { egui::Color32::TRANSPARENT };
                egui::Frame::new().fill(fill).corner_radius(10.0).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(*item).size(15.0).color(if i == 1 { MINT } else { egui::Color32::from_gray(200) }));
                });
            }
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label(egui::RichText::new("Transmitir").size(26.0).strong());
            ui.label(egui::RichText::new("Protótipo da interface em Rust · Olá, ação, ç, ã, é 🎮").color(egui::Color32::from_gray(170)));
            ui.add_space(12.0);
            egui::Frame::new().fill(egui::Color32::from_rgb(0x12, 0x1A, 0x33)).corner_radius(16.0).inner_margin(16.0).stroke(egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(0x8B, 0x6C, 0xFF, 90))).show(ui, |ui| {
                ui.set_width(280.0);
                ui.label(egui::RichText::new("Fonte").color(CYAN));
                ui.label("Monitor · Tela 1");
                ui.add_space(8.0);
                let button = egui::Button::new(egui::RichText::new("Começar a transmitir").color(BACKGROUND).strong()).fill(MINT).corner_radius(12.0).min_size(egui::vec2(240.0, 40.0));
                ui.add(button);
                ui.add_space(8.0);
                ui.add(egui::Button::new(egui::RichText::new("Parar").color(egui::Color32::WHITE)).fill(VIOLET).corner_radius(12.0));
            });
            ui.add_space(12.0);
            for line in &self.report {
                ui.label(egui::RichText::new(line).monospace().size(12.0));
            }
        });
        ctx.request_repaint_after(Duration::from_millis(33));
        if !self.done && self.started.elapsed() > Duration::from_secs(5) {
            self.done = true;
            if let Some(path) = &self.screenshot {
                match capture_screen(path) {
                    Ok(()) => eprintln!("foto: {path}"),
                    Err(e) => eprintln!("foto FALHOU: {e}"),
                }
                self.stop.store(true, Ordering::SeqCst);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

unsafe extern "system" fn plain_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn register(name: PCWSTR) {
    unsafe {
        let class = WNDCLASSW { lpfnWndProc: Some(plain_proc), hInstance: GetModuleHandleW(None).unwrap_or_default().into(), lpszClassName: name, ..Default::default() };
        RegisterClassW(&class);
    }
}

/// Um HWND filho com uma swapchain D3D11 que muda de cor 30 vezes por segundo (o `VideoSurface` da 1.8.5).
fn video_child(parent: HWND, stop: Arc<AtomicBool>) -> Result<String, String> {
    register(w!("SFVideo"));
    let hwnd = unsafe { CreateWindowExW(Default::default(), w!("SFVideo"), w!(""), WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, 560, 70, 400, 225, Some(parent), None, None, None) }.map_err(|e| e.to_string())?;
    let mut device = None;
    let mut context = None;
    let mut used = "placa";
    let mut ok = unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) };
    if ok.is_err() {
        used = "WARP";
        ok = unsafe { D3D11CreateDevice(None, D3D_DRIVER_TYPE_WARP, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context)) };
    }
    ok.map_err(|e| e.to_string())?;
    let (device, context): (ID3D11Device, ID3D11DeviceContext) = (device.unwrap(), context.unwrap());
    let factory: IDXGIFactory2 = unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }.map_err(|e| e.to_string())?;
    let desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: 400,
        Height: 225,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        ..Default::default()
    };
    let swap: IDXGISwapChain1 = unsafe { factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None) }.map_err(|e| e.to_string())?;
    struct Send2(ID3D11Device, ID3D11DeviceContext, IDXGISwapChain1);
    unsafe impl Send for Send2 {}
    let all = Send2(device, context, swap);
    std::thread::spawn(move || {
        let all = all;
        let mut t = 0f32;
        while !stop.load(Ordering::SeqCst) {
            let back: ID3D11Texture2D = unsafe { all.2.GetBuffer(0) }.unwrap();
            let mut view: Option<ID3D11RenderTargetView> = None;
            unsafe { all.0.CreateRenderTargetView(&back, None, Some(&mut view)) }.unwrap();
            let color = [0.5 + 0.5 * t.sin(), 0.3, 0.5 + 0.5 * t.cos(), 1.0];
            unsafe {
                all.1.ClearRenderTargetView(view.as_ref().unwrap(), &color);
                let _ = all.2.Present(1, DXGI_PRESENT(0));
            }
            t += 0.1;
            std::thread::sleep(Duration::from_millis(33));
        }
    });
    Ok(used.into())
}

/// O WebView2 num pedaço da janela (o `EmbedPlayerView` da 1.8.5).
fn webview(parent: HWND) -> Result<ICoreWebView2Controller, String> {
    let environment: ICoreWebView2Environment = {
        let (tx, rx) = std::sync::mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(|handler| unsafe { CreateCoreWebView2Environment(&handler).map_err(webview2_com::Error::WindowsError) }),
            Box::new(move |error, environment| {
                error?;
                tx.send(environment.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_POINTER))).ok();
                Ok(())
            }),
        )
        .map_err(|e| format!("{e:?}"))?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?
    };
    let controller: ICoreWebView2Controller = {
        let (tx, rx) = std::sync::mpsc::channel();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe { environment.CreateCoreWebView2Controller(parent, &handler).map_err(webview2_com::Error::WindowsError) }),
            Box::new(move |error, controller| {
                error?;
                tx.send(controller.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_POINTER))).ok();
                Ok(())
            }),
        )
        .map_err(|e| format!("{e:?}"))?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?
    };
    unsafe {
        controller.SetBounds(RECT { left: 560, top: 320, right: 960, bottom: 520 }).map_err(|e| e.to_string())?;
        controller.SetIsVisible(true).map_err(|e| e.to_string())?;
        let view = controller.CoreWebView2().map_err(|e| e.to_string())?;
        let html = HSTRING::from("<html><body style='margin:0;background:#22D3EE;font:28px Segoe UI;color:#090E1C;display:flex;align-items:center;justify-content:center;height:100vh'>WebView2 ok ✓</body></html>");
        view.NavigateToString(&html).map_err(|e| e.to_string())?;
    }
    Ok(controller)
}

/// Uma janela por cima de tudo, semitransparente, que o clique atravessa (o overlay da 1.8.5).
fn overlay() -> Result<(), String> {
    register(w!("SFOverlay"));
    let (w, h) = (320i32, 90i32);
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("SFOverlay"),
            w!(""),
            WS_POPUP,
            600,
            560,
            w,
            h,
            None,
            None,
            None,
            None,
        )
    }
    .map_err(|e| e.to_string())?;
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).map_err(|e| e.to_string())?;
        let old = SelectObject(dc, bitmap.into());
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                // Violeta com 60% de opacidade (pré-multiplicado), mais forte na esquerda.
                let a = (100 + 100 * (w - x) / w) as u32;
                let i = ((y * w + x) * 4) as usize;
                pixels[i] = (0xFF * a / 255) as u8;
                pixels[i + 1] = (0x6C * a / 255) as u8;
                pixels[i + 2] = (0x8B * a / 255) as u8;
                pixels[i + 3] = a as u8;
            }
        }
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        let origin = POINT { x: 0, y: 0 };
        let size = SIZE { cx: w, cy: h };
        UpdateLayeredWindow(hwnd, Some(screen), None, Some(&size), Some(dc), Some(&origin), COLORREF(0), Some(&blend), ULW_ALPHA).map_err(|e| e.to_string())?;
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    Ok(())
}

/// A tela inteira (com as janelas em camadas) num PNG.
fn capture_screen(path: &str) -> Result<(), String> {
    unsafe {
        let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).map_err(|e| e.to_string())?;
        let old = SelectObject(dc, bitmap.into());
        BitBlt(dc, 0, 0, w, h, Some(screen), 0, 0, SRCCOPY | CAPTUREBLT).map_err(|e| e.to_string())?;
        let pixels = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
        let mut rgba = pixels.to_vec();
        for px in rgba.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
            px[3] = 255;
        }
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        image::save_buffer(path, &rgba, w as u32, h as u32, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
        // O artefato fica num servidor que o ambiente de desenvolvimento não alcança: a foto também vai para o log.
        let rgb: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 85).encode(&rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
        eprintln!("FOTO-INICIO ui-spike");
        eprintln!("{}", base64(&jpeg));
        eprintln!("FOTO-FIM");
        Ok(())
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}


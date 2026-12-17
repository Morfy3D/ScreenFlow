//! Abrir um programa pelo Windows como o `Process.Start` com `UseShellExecute = true` (o instalador pede permissão de
//! administrador pelo próprio manifesto).

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

/// Abre o arquivo com os argumentos. `Err` com o código do Windows (1223: o pedido de permissão foi recusado).
pub fn open(path: &Path, arguments: &str) -> Result<(), u32> {
    let file = wide(path.as_os_str());
    let parameters = wide(std::ffi::OsStr::new(arguments));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(unsafe { GetLastError() });
    }
    if info.hProcess.is_null() {
        // O Windows não abriu o processo (o C# trata como "O Windows não abriu o instalador").
        return Err(0);
    }
    unsafe { CloseHandle(info.hProcess) };
    let _ = null_mut::<()>();
    Ok(())
}

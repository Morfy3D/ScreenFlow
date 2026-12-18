//! O modo de desempenho no Windows de verdade: a prioridade do processo sobe para "acima do normal" e volta.
#![cfg(windows)]

use windows::Win32::System::Threading::{ABOVE_NORMAL_PRIORITY_CLASS, GetCurrentProcess, GetPriorityClass, NORMAL_PRIORITY_CLASS};

fn priority() -> u32 {
    unsafe { GetPriorityClass(GetCurrentProcess()) }
}

#[test]
fn the_performance_mode_raises_the_priority_and_puts_it_back() {
    assert_eq!(priority(), NORMAL_PRIORITY_CLASS.0, "o teste começa com a prioridade normal");
    let first = screenflow_windows::backend::performance();
    assert_eq!(priority(), ABOVE_NORMAL_PRIORITY_CLASS.0);
    let second = screenflow_windows::backend::performance();
    drop(first);
    assert_eq!(priority(), ABOVE_NORMAL_PRIORITY_CLASS.0, "ainda há um pedido");
    drop(second);
    assert_eq!(priority(), NORMAL_PRIORITY_CLASS.0);
}

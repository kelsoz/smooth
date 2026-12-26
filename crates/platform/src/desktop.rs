//! Show the desktop, the way Win+D does.
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_D, VK_LWIN};

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } } }
}

fn send(events: &[INPUT]) -> bool {
    unsafe { SendInput(events, size_of::<INPUT>() as i32) as usize == events.len() }
}

/// Minimise every window, or restore them if they are already minimised.
///
/// Windows' own shell call does nothing while Smooth stands in for the taskbar, so this presses
/// Win+D instead. The Win key is let go whatever happens, so it never stays held.
pub fn toggle() -> bool {
    let down = send(&[key(VK_LWIN, false)]);
    let d = down && send(&[key(VK_D, false), key(VK_D, true)]);
    let up = send(&[key(VK_LWIN, true)]);
    down && d && up
}

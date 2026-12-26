//! Which input language the window in front is using, and how to switch it.
use std::cell::Cell;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, GetKeyboardLayoutList, HKL};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetForegroundWindow, GetGUIThreadInfo, GetWindowThreadProcessId, IsWindow, PostMessageW, GA_ROOT, GUITHREADINFO, WM_INPUTLANGCHANGEREQUEST,
};

const INPUTLANGCHANGE_FORWARD: usize = 0x0002;

thread_local! {
    static LAST: Cell<isize> = const { Cell::new(0) };
}

/// `LANG_CHINESE`. Simplified Chinese is `0x0804`; Weasel under a Chinese layout uses the same primary language.
pub fn chinese_layout(lang_id: u16) -> bool {
    lang_id & 0x3ff == 0x04
}

fn english_layout(lang_id: u16) -> bool {
    lang_id & 0x3ff == 0x09
}

fn lang_of(hkl: isize) -> u16 {
    (hkl as usize & 0xffff) as u16
}

/// Pick the installed layout to switch to. Prefer Simplified Chinese and English (United States).
/// `None` means there is no matching layout, so the caller should cycle forward.
pub fn pick_layout(chinese_now: bool, layouts: &[isize]) -> Option<isize> {
    let want_chinese = !chinese_now;
    let preferred = if want_chinese { 0x0804 } else { 0x0409 };
    let matches = |h: isize| {
        let lang = lang_of(h);
        if want_chinese {
            chinese_layout(lang)
        } else {
            english_layout(lang)
        }
    };
    layouts.iter().copied().find(|h| lang_of(*h) == preferred).or_else(|| layouts.iter().copied().find(|h| matches(*h)))
}

fn external_focus() -> Option<(HWND, HWND, u32)> {
    unsafe {
        let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        let mut hwnd = if GetGUIThreadInfo(0, &mut info).is_ok() {
            if !info.hwndFocus.is_invalid() {
                info.hwndFocus
            } else {
                info.hwndActive
            }
        } else {
            HWND::default()
        };
        if hwnd.is_invalid() {
            hwnd = GetForegroundWindow();
        }
        if hwnd.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        let tid = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == GetCurrentProcessId() || tid == 0 {
            return None;
        }
        let root = GetAncestor(hwnd, GA_ROOT);
        let root = if root.is_invalid() { hwnd } else { root };
        Some((hwnd, root, tid))
    }
}

/// `Some(true)` when the focused window of another program uses a Chinese keyboard layout.
/// `None` when that window is Smooth itself, or when there is no window to ask, so the last answer can stay.
pub fn foreground_chinese() -> Option<bool> {
    let (hwnd, _, tid) = external_focus()?;
    LAST.with(|l| l.set(hwnd.0 as isize));
    let hkl = unsafe { GetKeyboardLayout(tid) };
    Some(chinese_layout(lang_of(hkl.0 as isize)))
}

fn layouts() -> Vec<isize> {
    unsafe {
        let n = GetKeyboardLayoutList(None);
        if n <= 0 {
            return vec![];
        }
        let mut list = vec![HKL::default(); n as usize];
        let got = GetKeyboardLayoutList(Some(&mut list));
        list.truncate(got.max(0) as usize);
        list.into_iter().map(|h| h.0 as isize).collect()
    }
}

/// Switch the last external window between Chinese and English. Does not touch Smooth's own layout.
pub fn toggle() -> bool {
    let target = external_focus().map(|(hwnd, root, _)| (hwnd, root)).or_else(|| {
        let last = LAST.with(|l| l.get());
        if last == 0 {
            return None;
        }
        let hwnd = HWND(last as *mut _);
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return None;
            }
            let root = GetAncestor(hwnd, GA_ROOT);
            Some((hwnd, if root.is_invalid() { hwnd } else { root }))
        }
    });
    let Some((hwnd, root)) = target else { return false };
    let mut pid = 0u32;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if tid == 0 || pid == unsafe { GetCurrentProcessId() } {
        return false;
    }
    let chinese = chinese_layout(lang_of(unsafe { GetKeyboardLayout(tid) }.0 as isize));
    let picked = pick_layout(chinese, &layouts());
    let (wparam, lparam) = match picked {
        Some(hkl) => (WPARAM(0), LPARAM(hkl)),
        None => (WPARAM(INPUTLANGCHANGE_FORWARD), LPARAM(0)),
    };
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_INPUTLANGCHANGEREQUEST, wparam, lparam);
        if root != hwnd {
            let _ = PostMessageW(Some(root), WM_INPUTLANGCHANGEREQUEST, wparam, lparam);
        }
    }
    LAST.with(|l| l.set(hwnd.0 as isize));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_layouts_are_told_from_english() {
        assert!(chinese_layout(0x0804));
        assert!(chinese_layout(0x0404));
        assert!(chinese_layout(0x0004));
        assert!(!chinese_layout(0x0409));
        assert!(!chinese_layout(0x0809));
        assert!(!chinese_layout(0x0415));
    }

    #[test]
    fn toggle_picks_the_other_language() {
        let zh = 0x0804isize;
        let en = 0x0409isize;
        let pl = 0x0415isize;
        let zh_tw = 0x0404isize;
        assert_eq!(pick_layout(true, &[zh, en]), Some(en));
        assert_eq!(pick_layout(false, &[zh, en]), Some(zh));
        assert_eq!(pick_layout(false, &[zh_tw, en, zh]), Some(zh));
        assert_eq!(pick_layout(true, &[zh, pl]), None);
        assert_eq!(pick_layout(false, &[en, pl]), None);
    }
}

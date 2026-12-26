//! Right-click menus.
use crate::islands::{category_name, close_label_of, settings_label_of, settings_page_of, IslandCategory};
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::config::Island;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::KILL, tr("Kill process"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar => bar_menu(st, i, None),
        Menu::Status => status_menu(i),
        Menu::Docker => island_main_menu(i, Island::Apps),
        Menu::Hub => island_main_menu(i, Island::Pill),
        Menu::Island(island) => bar_menu(st, i, Some(*island)),
        Menu::WinX => winx(i),
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        ui.p.icon(i.glyph, q.cut_left(16.0), 14.0, if i.bad { c.bad } else { c.dim });
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

fn bar_menu(st: &State, i: impl Fn(char, &str, Act) -> Option<Item>, island: Option<Island>) -> Vec<Option<Item>> {
    let mut v = vec![];
    if st.update.newer().is_some() {
        v = vec![i(g::DOWNLOAD, tr("Update Smooth"), Act::Open(What::Update)), None];
    }
    if let Some(island) = island {
        let label = settings_label_of(island);
        v.push(i(g::SETTINGS, &label, Act::Open(What::Settings(settings_page_of(island)))));
    } else {
        v.push(i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))));
        v.push(i(g::APPS, category_name(IslandCategory::Plugins), Act::Open(What::Settings(Page::Plugins))));
    }
    v.extend([None, i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())), i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer), None]);
    if let Some(island) = island.filter(|island| !island.fixed()) {
        let close = close_label_of(island);
        v.push(i(g::HIDE, &close, Act::Set(std::rc::Rc::new(move |c| c.bar.order.retain(|x| *x != island)))));
    } else if v.last().is_some_and(|row| row.is_none()) {
        // No bar menu offers Quit: it is easy to hit by accident. Settings → About still has it.
        v.pop();
    }
    v
}

fn terminal() -> String {
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("Microsoft\\WindowsApps\\wt.exe");
    if local.is_file() {
        local.to_string_lossy().into_owned()
    } else {
        "wt.exe".into()
    }
}

fn winx(i: impl Fn(char, &str, Act) -> Option<Item>) -> Vec<Option<Item>> {
    let term = terminal();
    vec![
        i(g::APPS, tr("Installed apps"), Act::Url("ms-settings:appsfeatures".into())),
        i(g::POWER, tr("Power Options"), Act::Url("powercfg.cpl".into())),
        i(g::INFO, tr("Event Viewer"), Act::Url("eventvwr.msc".into())),
        i(g::SCREEN, tr("System"), Act::Url("ms-settings:about".into())),
        i(g::CPU, tr("Device Manager"), Act::Url("devmgmt.msc".into())),
        i(g::NETWORK, tr("Network Connections"), Act::Url("ncpa.cpl".into())),
        i(g::DISK, tr("Disk Management"), Act::Url("diskmgmt.msc".into())),
        i(g::SETTINGS, tr("Computer Management"), Act::Url("compmgmt.msc".into())),
        None,
        i(g::CODE, tr("Terminal"), Act::Url(term.clone())),
        i(g::SHIELD, tr("Terminal (Admin)"), Act::Elevate(term)),
        i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
        None,
        i(g::SETTINGS, tr("Settings"), Act::Url("ms-settings:".into())),
        i(g::FOLDER, tr("File Explorer"), Act::Url("explorer.exe".into())),
        i(g::SEARCH, tr("Run"), Act::Url("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}".into())),
        None,
        i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
        i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
        i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
    ]
}

fn status_menu(i: impl Fn(char, &str, Act) -> Option<Item>) -> Vec<Option<Item>> {
    let label = settings_label_of(Island::Status);
    vec![
        i(g::SPEAKER, tr("Sound settings"), Act::Url("ms-settings:sound".into())),
        i(g::NETWORK, tr("Network settings"), Act::Url("ms-settings:network".into())),
        i(g::CLOCK, tr("Adjust date and time"), Act::Url("ms-settings:dateandtime".into())),
        None,
        i(g::SETTINGS, &label, Act::Open(What::Settings(settings_page_of(Island::Status)))),
    ]
}

fn island_main_menu(i: impl Fn(char, &str, Act) -> Option<Item>, island: Island) -> Vec<Option<Item>> {
    let label = settings_label_of(island);
    let mut rows = vec![
        i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
        i(g::SCREEN, tr("Show desktop"), Act::ShowDesktop),
        None,
        i(g::APPS, category_name(IslandCategory::Plugins), Act::Open(What::Settings(Page::Plugins))),
        i(g::SETTINGS, &label, Act::Open(What::Settings(settings_page_of(island)))),
    ];
    if island == Island::Pill {
        rows.push(None);
        rows.push(i(g::HIDE, &close_label_of(island), Act::Set(std::rc::Rc::new(|c| c.bar.show_hub = false))));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::i18n::{set_locale, Locale};

    fn state(locale: Locale) -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, locale, accent: None };
        State::new(Default::default(), look)
    }

    fn rows(m: &Menu, locale: Locale) -> Vec<Option<Item>> {
        set_locale(locale);
        items(&state(locale), 0, m)
    }

    fn labels(m: &Menu, locale: Locale) -> Vec<String> {
        rows(m, locale).into_iter().map(|row| row.map_or("|".into(), |row| row.label)).collect()
    }

    #[test]
    fn bar_menus_never_offer_quit() {
        let _g = crate::islands::tests::locale_guard();
        set_locale(Locale::En);
        let quit = tr("Quit");
        for m in [Menu::Bar, Menu::Status, Menu::Docker, Menu::Hub, Menu::WinX, Menu::Island(Island::Ime), Menu::Island(Island::Tray), Menu::Island(Island::Status)] {
            let list = labels(&m, Locale::En);
            assert!(!list.iter().any(|l| l == quit), "{m:?} offers Quit: {list:?}");
            assert!(list.last().is_some_and(|l| l != "|"), "{m:?} ends with a separator: {list:?}");
        }
    }

    #[test]
    fn winx_menu_offers_lock_settings_and_power() {
        let _g = crate::islands::tests::locale_guard();
        let list = labels(&Menu::WinX, Locale::En);
        assert!(list.iter().any(|l| l == tr("Lock")));
        assert!(list.iter().any(|l| l == tr("Settings")));
        assert!(list.iter().any(|l| l == tr("Shut down")));
    }

    #[test]
    fn every_island_menu_deep_links_settings_and_names_close_target() {
        let _g = crate::islands::tests::locale_guard();
        assert_eq!(crate::views::bar::menu_of(Island::Apps), Menu::Docker);
        assert_eq!(crate::views::bar::menu_of(Island::Pill), Menu::Hub);
        assert_eq!(crate::views::bar::menu_of(Island::Status), Menu::Status);
        assert_eq!(crate::views::bar::menu_of(Island::Tray), Menu::Island(Island::Tray));
        assert_eq!(crate::views::bar::menu_of(Island::Memory), Menu::Island(Island::Memory));

        let opens_page = |m: &Menu, expected: Page| rows(m, Locale::ZhCn).into_iter().flatten().any(|row| matches!(row.act, Act::Open(What::Settings(p)) if p == expected));
        assert!(opens_page(&Menu::Docker, Page::Docker));
        assert!(opens_page(&Menu::Hub, Page::Hub));
        assert!(opens_page(&Menu::Status, Page::Status));
        assert!(opens_page(&Menu::Island(Island::Tray), Page::Tray));
        assert!(opens_page(&Menu::Island(Island::Memory), Page::Plugins));
        assert!(opens_page(&Menu::Island(Island::Ime), Page::Plugins));

        assert_eq!(labels(&Menu::Docker, Locale::ZhCn).last().map(String::as_str), Some("Docker岛设置"));
        assert_eq!(labels(&Menu::Hub, Locale::ZhCn).last().map(String::as_str), Some("关闭综合岛"));
        assert_eq!(labels(&Menu::Status, Locale::ZhCn).last().map(String::as_str), Some("状态岛设置"));
        assert_eq!(labels(&Menu::Island(Island::Tray), Locale::ZhCn).last().map(String::as_str), Some("关闭托盘岛"));
        assert_eq!(labels(&Menu::Island(Island::Memory), Locale::ZhCn).last().map(String::as_str), Some("关闭内存岛"));
        assert_eq!(labels(&Menu::Island(Island::Ime), Locale::ZhCn).last().map(String::as_str), Some("关闭输入法岛"));
        assert_eq!(labels(&Menu::Island(Island::Desktop), Locale::ZhCn).last().map(String::as_str), Some("关闭显示桌面岛"));
        set_locale(Locale::En);
    }
}

//! Single source of truth for island category names, individual island names,
//! Settings page deep-links, and contextual close labels.
use crate::state::Page;
use smooth_core::config::Island;
use smooth_core::i18n::{locale, tr, Locale};

/// The five logical island categories shown as dedicated Settings pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandCategory {
    Docker,
    Hub,
    Status,
    Tray,
    Plugins,
}

/// Display name for each of the five island categories.
/// All Settings sidebar labels, Settings page titles, and island right-click
/// Settings items read from this function (and its translations in `zh_cn.txt` / `pl.txt`).
pub fn category_name(cat: IslandCategory) -> &'static str {
    match cat {
        IslandCategory::Docker => tr("Docker island"),
        IslandCategory::Hub => tr("Hub island"),
        IslandCategory::Status => tr("Status island"),
        IslandCategory::Tray => tr("Tray island"),
        IslandCategory::Plugins => tr("Plugin islands"),
    }
}

/// Which category an island belongs to.
pub fn category_of(i: Island) -> IslandCategory {
    match i {
        Island::Apps => IslandCategory::Docker,
        Island::Pill => IslandCategory::Hub,
        Island::Status => IslandCategory::Status,
        Island::Tray => IslandCategory::Tray,
        Island::Memory | Island::Cpu | Island::Disk | Island::Network | Island::Ai | Island::Github | Island::ScreenTime | Island::Wallpaper | Island::Ime | Island::Desktop => IslandCategory::Plugins,
    }
}

/// The Settings page corresponding to a given island.
pub fn settings_page_of(i: Island) -> Page {
    match category_of(i) {
        IslandCategory::Docker => Page::Docker,
        IslandCategory::Hub => Page::Hub,
        IslandCategory::Status => Page::Status,
        IslandCategory::Tray => Page::Tray,
        IslandCategory::Plugins => Page::Plugins,
    }
}

/// Unified display name of a specific island.
pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Apps => category_name(IslandCategory::Docker),
        Island::Pill => category_name(IslandCategory::Hub),
        Island::Status => category_name(IslandCategory::Status),
        Island::Tray => category_name(IslandCategory::Tray),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::Ime => tr("Input method"),
        Island::Desktop => tr("Show desktop"),
    }
}

/// Right-click Settings menu label for an island (e.g. "Docker岛设置", "托盘岛设置", "插件岛设置").
pub fn settings_label_of(i: Island) -> String {
    tr("{} settings").replace("{}", category_name(category_of(i)))
}

/// Right-click close label for a removable island (e.g. "关闭托盘岛", "关闭内存岛", "关闭输入法岛").
pub fn close_label_of(i: Island) -> String {
    let name = island_name(i);
    let target = match locale() {
        Locale::ZhCn => {
            if name.ends_with('岛') {
                name.to_string()
            } else {
                format!("{name}岛")
            }
        }
        Locale::En => {
            if name.to_ascii_lowercase().ends_with("island") {
                name.to_string()
            } else {
                format!("{name} island")
            }
        }
        Locale::Pl => name.to_string(),
    };
    tr("Close {}").replace("{}", &target)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use smooth_core::i18n::set_locale;
    use std::sync::{Mutex, MutexGuard};

    static LOCALE_LOCK: Mutex<()> = Mutex::new(());
    pub(crate) fn locale_guard() -> MutexGuard<'static, ()> {
        LOCALE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn unified_names_pages_and_close_labels_zh_cn() {
        let _g = locale_guard();
        set_locale(Locale::ZhCn);
        assert_eq!(category_name(IslandCategory::Docker), "Docker岛");
        assert_eq!(category_name(IslandCategory::Hub), "综合岛");
        assert_eq!(category_name(IslandCategory::Status), "状态岛");
        assert_eq!(category_name(IslandCategory::Tray), "托盘岛");
        assert_eq!(category_name(IslandCategory::Plugins), "插件岛");

        assert_eq!(settings_page_of(Island::Apps), Page::Docker);
        assert_eq!(settings_page_of(Island::Pill), Page::Hub);
        assert_eq!(settings_page_of(Island::Status), Page::Status);
        assert_eq!(settings_page_of(Island::Tray), Page::Tray);
        assert_eq!(settings_page_of(Island::Memory), Page::Plugins);
        assert_eq!(settings_page_of(Island::Ime), Page::Plugins);
        assert_eq!(settings_page_of(Island::Desktop), Page::Plugins);

        assert_eq!(settings_label_of(Island::Apps), "Docker岛设置");
        assert_eq!(settings_label_of(Island::Pill), "综合岛设置");
        assert_eq!(settings_label_of(Island::Status), "状态岛设置");
        assert_eq!(settings_label_of(Island::Tray), "托盘岛设置");
        assert_eq!(settings_label_of(Island::Memory), "插件岛设置");

        assert_eq!(close_label_of(Island::Tray), "关闭托盘岛");
        assert_eq!(close_label_of(Island::Memory), "关闭内存岛");
        assert_eq!(close_label_of(Island::Ime), "关闭输入法岛");
        assert_eq!(close_label_of(Island::Desktop), "关闭显示桌面岛");
        assert_eq!(close_label_of(Island::Cpu), "关闭处理器岛");
        set_locale(Locale::En);
    }
}

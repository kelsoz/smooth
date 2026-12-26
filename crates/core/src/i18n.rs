//! English is the source language; the key is the English text itself.
use crate::config::Lang;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Locale {
    #[default]
    En = 0,
    Pl = 1,
    ZhCn = 2,
}

static LOCALE: AtomicU8 = AtomicU8::new(Locale::En as u8);

pub fn set_locale(l: Locale) {
    LOCALE.store(l as u8, Ordering::Relaxed);
}
pub fn locale() -> Locale {
    match LOCALE.load(Ordering::Relaxed) {
        1 => Locale::Pl,
        2 => Locale::ZhCn,
        _ => Locale::En,
    }
}
pub fn polish() -> bool {
    locale() == Locale::Pl
}
pub fn chinese() -> bool {
    locale() == Locale::ZhCn
}

/// Resolve the configured language against the detected Windows locale.
pub fn resolve(choice: Lang, system: Locale) -> Locale {
    match choice {
        Lang::Auto => system,
        Lang::En => Locale::En,
        Lang::Pl => Locale::Pl,
        Lang::ZhCn => Locale::ZhCn,
    }
}

/// Map Windows `GetUserDefaultUILanguage()` + `GetUserDefaultLocaleName()` to a supported locale.
pub fn from_windows(ui_lang_id: u16, locale_name: &str) -> Locale {
    let primary = ui_lang_id & 0x3ff;
    let sublang = ui_lang_id >> 10;
    let norm = locale_name.trim().to_ascii_lowercase().replace('_', "-");
    if primary == 0x15 || norm == "pl" || norm.starts_with("pl-") {
        return Locale::Pl;
    }
    // LANG_CHINESE (0x04) with Simplified / Singapore / neutral sublang, or zh-CN / zh-SG / zh-Hans locale name.
    let zh_ui = primary == 0x04 && matches!(sublang, 0x00 | 0x02 | 0x04);
    let zh_name = norm == "zh" || norm.starts_with("zh-cn") || norm.starts_with("zh-sg") || norm.starts_with("zh-hans");
    if zh_ui || zh_name {
        return Locale::ZhCn;
    }
    Locale::En
}

fn pl_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("pl.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

fn zh_cn_table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| include_str!("zh_cn.txt").lines().filter_map(|l| l.split_once(" = ")).collect())
}

pub fn tr(en: &'static str) -> &'static str {
    match locale() {
        Locale::En => en,
        Locale::Pl => pl_table().get(en).copied().unwrap_or(en),
        Locale::ZhCn => zh_cn_table().get(en).copied().unwrap_or(en),
    }
}
pub fn known(en: &str) -> bool {
    pl_table().contains_key(en) && zh_cn_table().contains_key(en)
}

/// `n` of something, with Polish plural forms and Simplified Chinese measure-word phrase:
/// `plural(5, "app", "apps", ["aplikacja", "aplikacje", "aplikacji"], "个应用")`.
pub fn plural(n: u64, one: &str, many: &str, pl: [&str; 3], zh: &str) -> String {
    let word = match locale() {
        Locale::Pl => match (n, n % 10, n % 100) {
            (1, ..) => pl[0],
            (_, 2..=4, t) if !(12..=14).contains(&t) => pl[1],
            _ => pl[2],
        },
        Locale::ZhCn => zh,
        Locale::En => {
            if n == 1 {
                one
            } else {
                many
            }
        }
    };
    format!("{n} {word}")
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTHS_PL: [&str; 12] = ["stycznia", "lutego", "marca", "kwietnia", "maja", "czerwca", "lipca", "sierpnia", "września", "października", "listopada", "grudnia"];
const MONTHS_PL_NOM: [&str; 12] = ["Styczeń", "Luty", "Marzec", "Kwiecień", "Maj", "Czerwiec", "Lipiec", "Sierpień", "Wrzesień", "Październik", "Listopad", "Grudzień"];
const MONTHS_ZH: [&str; 12] = ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAYS_PL: [&str; 7] = ["poniedziałek", "wtorek", "środa", "czwartek", "piątek", "sobota", "niedziela"];
const SHORT_PL: [&str; 7] = ["pon.", "wt.", "śr.", "czw.", "pt.", "sob.", "niedz."];
const DAYS_ZH: [&str; 7] = ["星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日"];
const SHORT_ZH: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];

pub fn weekday(w: usize) -> &'static str {
    match locale() {
        Locale::Pl => DAYS_PL[w % 7],
        Locale::ZhCn => DAYS_ZH[w % 7],
        Locale::En => DAYS[w % 7],
    }
}
pub fn weekday_short(w: usize) -> &'static str {
    match locale() {
        Locale::Pl => SHORT_PL[w % 7],
        Locale::ZhCn => SHORT_ZH[w % 7],
        Locale::En => &DAYS[w % 7][..3],
    }
}
pub fn month(m: u8) -> &'static str {
    let i = (m.max(1) as usize - 1) % 12;
    match locale() {
        Locale::Pl => MONTHS_PL_NOM[i],
        Locale::ZhCn => MONTHS_ZH[i],
        Locale::En => MONTHS[i],
    }
}
/// Polish names of days are written small, but not at the beginning of a line.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
/// `Thursday, December 24` / `czwartek, 24 grudnia` / `12月24日 星期四`.
pub fn long_date(d: crate::date::Date) -> String {
    let i = (d.m.max(1) as usize - 1) % 12;
    match locale() {
        Locale::Pl => format!("{}, {} {}", weekday(d.weekday()), d.d, MONTHS_PL[i]),
        Locale::ZhCn => format!("{}月{}日 {}", d.m, d.d, weekday(d.weekday())),
        Locale::En => format!("{}, {} {}", weekday(d.weekday()), MONTHS[i], d.d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plurals_and_dates() {
        let p = ["plik", "pliki", "plików"];
        let f = |n| plural(n, "file", "files", p, "个文件");
        set_locale(Locale::En);
        assert_eq!((f(1), f(2)), ("1 file".into(), "2 files".into()));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "Thursday, December 24");

        set_locale(Locale::Pl);
        assert_eq!((0..7).map(|d| capital(weekday(d))).collect::<String>(), "PoniedziałekWtorekŚrodaCzwartekPiątekSobotaNiedziela");
        assert_eq!([f(1), f(3), f(5), f(12), f(22)], ["1 plik", "3 pliki", "5 plików", "12 plików", "22 pliki"].map(String::from));
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "czwartek, 24 grudnia");

        set_locale(Locale::ZhCn);
        assert_eq!((f(1), f(5)), ("1 个文件".into(), "5 个文件".into()));
        assert_eq!(weekday(3), "星期四");
        assert_eq!(weekday_short(3), "周四");
        assert_eq!(month(12), "12月");
        assert_eq!(long_date(crate::date::Date::new(2026, 12, 24)), "12月24日 星期四");
        assert_eq!(tr("Settings"), "设置");

        set_locale(Locale::En);
    }

    #[test]
    fn windows_locale_detection_and_resolution() {
        assert_eq!(from_windows(0x0804, "zh-CN"), Locale::ZhCn);
        assert_eq!(from_windows(0x1004, "zh-SG"), Locale::ZhCn);
        assert_eq!(from_windows(0x0409, "zh-Hans-CN"), Locale::ZhCn);
        assert_eq!(from_windows(0x0404, "zh-TW"), Locale::En);
        assert_eq!(from_windows(0x0415, "pl-PL"), Locale::Pl);
        assert_eq!(from_windows(0x0409, "en-US"), Locale::En);
        assert_eq!(from_windows(0x0411, "ja-JP"), Locale::En);

        assert_eq!(resolve(Lang::Auto, Locale::ZhCn), Locale::ZhCn);
        assert_eq!(resolve(Lang::Auto, Locale::En), Locale::En);
        assert_eq!(resolve(Lang::En, Locale::ZhCn), Locale::En);
        assert_eq!(resolve(Lang::Pl, Locale::ZhCn), Locale::Pl);
        assert_eq!(resolve(Lang::ZhCn, Locale::En), Locale::ZhCn);
    }
}

//! Interface language. Vietnamese is the default. The table is the v5.5.0
//! string table from `Strings.cs` (vi, en, ja, zh-Hans), embedded so the Rust
//! build does not depend on the C# compiler.

use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;

pub const VI: &str = "vi";
pub const EN: &str = "en";
pub const JA: &str = "ja";
pub const ZH: &str = "zh-Hans";

pub const IDS: [&str; 4] = [VI, EN, JA, ZH];
pub const NATIVES: [(&str, &str); 4] = [
    (VI, "Tiếng Việt"),
    (EN, "English"),
    (JA, "日本語"),
    (ZH, "中文（简体）"),
];

pub const APP_NAME: &str = "Halcyon Taskbar";

thread_local! {
    /// Process language for this thread. A `use_lang` scope does not write here.
    static GLOBAL: RefCell<String> = RefCell::new(VI.to_string());
    /// Innermost `use_lang` wins. `set` inside a scope moves only this stack.
    static SCOPE: RefCell<Vec<String>> = RefCell::new(Vec::new());
}

/// Restores the previous language scope when dropped. Matches `Lang.Use`.
#[must_use = "dropping the guard restores the previous language"]
pub struct LangScope {
    _private: (),
}

impl Drop for LangScope {
    fn drop(&mut self) {
        SCOPE.with(|s| {
            s.borrow_mut().pop();
        });
    }
}

/// Use `id` until the guard drops. `set` inside the guard does not change the
/// language seen after the guard ends.
pub fn use_lang(id: &str) -> LangScope {
    SCOPE.with(|s| s.borrow_mut().push(normalize(id).to_string()));
    LangScope { _private: () }
}

fn table() -> &'static HashMap<String, Vec<String>> {
    static T: OnceLock<HashMap<String, Vec<String>>> = OnceLock::new();
    T.get_or_init(|| {
        let raw: Value = serde_json::from_str(include_str!("../assets/i18n.json"))
            .expect("embedded i18n table");
        let mut map = HashMap::new();
        if let Some(obj) = raw.as_object() {
            for (k, v) in obj {
                let row = v
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                map.insert(k.clone(), row);
            }
        }
        map
    })
}

pub fn key_count() -> usize {
    table().len()
}

/// Every key in the embedded table, sorted.
pub fn keys() -> Vec<String> {
    let mut keys: Vec<String> = table().keys().cloned().collect();
    keys.sort();
    keys
}

pub fn translations(key: &str) -> Option<&'static [String]> {
    table().get(key).map(|v| v.as_slice())
}

pub fn normalize(id: &str) -> &'static str {
    let s = id.trim().replace('_', "-").to_lowercase();
    match s.as_str() {
        "en" | "en-us" | "en-gb" | "english" => EN,
        "ja" | "ja-jp" | "jp" | "japanese" | "日本語" => JA,
        "zh" | "zh-hans" | "zh-cn" | "zh-sg" | "cn" | "chinese" | "中文" => ZH,
        _ => VI,
    }
}

pub fn index(id: &str) -> usize {
    IDS.iter().position(|x| *x == normalize(id)).unwrap_or(0)
}

pub fn current() -> String {
    let scoped = SCOPE.with(|s| s.borrow().last().cloned());
    if let Some(lang) = scoped {
        lang
    } else {
        GLOBAL.with(|g| g.borrow().clone())
    }
}

pub fn set(id: &str) -> bool {
    let n = normalize(id).to_string();
    if current() == n {
        return false;
    }
    let scoped = SCOPE.with(|s| !s.borrow().is_empty());
    if scoped {
        SCOPE.with(|s| {
            if let Some(top) = s.borrow_mut().last_mut() {
                *top = n;
            }
        });
    } else {
        GLOBAL.with(|g| *g.borrow_mut() = n);
    }
    true
}

pub fn with_lang<T>(id: &str, f: impl FnOnce() -> T) -> T {
    let _scope = use_lang(id);
    f()
}

pub fn key_in(lang: &str, key: &str) -> String {
    let Some(row) = table().get(key) else {
        return key.to_string();
    };
    let col = index(lang);
    if col < row.len() && !row[col].is_empty() {
        row[col].clone()
    } else if !row.is_empty() {
        row[0].clone()
    } else {
        key.to_string()
    }
}

pub fn text(key: &str) -> String {
    key_in(&current(), key)
}

pub fn format_key(key: &str, args: &[&str]) -> String {
    let mut s = text(key);
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

/// Family and whether the style gains bold. `installed` is the font set the
/// host already enumerated; this function does not probe GDI.
///
/// Japanese prefers Yu Gothic UI (semibold when the control was designed that
/// way). Simplified Chinese prefers Microsoft YaHei UI and adds bold for a
/// semibold design. Anything that is not Segoe UI is left alone. With none of
/// those families installed, the designed Segoe UI face is kept.
pub fn ui_font(designed: &str, bold: bool, lang: &str, installed: &[&str]) -> (String, bool) {
    let lang = normalize(lang);
    let semi = designed.to_ascii_lowercase().ends_with("semibold");
    let segoe = designed.to_ascii_lowercase().starts_with("segoe ui");
    if !segoe {
        return (designed.to_string(), bold);
    }
    let has = |n: &str| installed.iter().any(|f| f.eq_ignore_ascii_case(n));
    if lang == JA {
        let ja = if semi { "Yu Gothic UI Semibold" } else { "Yu Gothic UI" };
        if has(ja) {
            return (ja.to_string(), bold);
        }
        if semi && has("Yu Gothic UI") {
            return ("Yu Gothic UI".into(), true);
        }
        if has("Meiryo UI") {
            return ("Meiryo UI".into(), bold || semi);
        }
    } else if lang == ZH && has("Microsoft YaHei UI") {
        return ("Microsoft YaHei UI".into(), bold || semi);
    }
    (designed.to_string(), bold)
}

/// Family the portal should ask for. Fonts are not probed here; the Windows
/// host substitutes Yu Gothic UI / Microsoft YaHei UI when they are installed.
pub fn ui_font_family(designed: &str, lang: &str, installed: &[&str]) -> String {
    ui_font(designed, false, lang, installed).0
}

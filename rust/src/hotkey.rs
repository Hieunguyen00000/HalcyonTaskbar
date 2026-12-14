//! Global hotkey text. Default is F8. Modifiers match Win32 MOD_* plus MOD_NOREPEAT.

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

pub struct Hotkey {
    pub modifiers: u32,
    pub vk: u32,
    pub display: String,
}

pub fn try_parse(text: &str) -> Option<Hotkey> {
    if text.trim().is_empty() {
        return Some(Hotkey { modifiers: MOD_NOREPEAT, vk: 0x77, display: "F8".into() });
    }
    let mut mods = MOD_NOREPEAT;
    let mut key = 0u32;
    let mut key_name = String::new();
    for raw in text.split('+') {
        let p = raw.trim();
        if p.is_empty() {
            continue;
        }
        let u = p.to_uppercase();
        match u.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "WINDOWS" | "META" => mods |= MOD_WIN,
            _ => {
                if u.len() >= 2 && u.starts_with('F') {
                    if let Ok(fn_) = u[1..].parse::<i32>() {
                        if (1..=24).contains(&fn_) {
                            key = (0x70 + fn_ - 1) as u32;
                            key_name = format!("F{fn_}");
                            continue;
                        }
                    }
                }
                let chars: Vec<char> = u.chars().collect();
                if chars.len() == 1 && chars[0].is_ascii_uppercase() {
                    key = chars[0] as u32;
                    key_name = u;
                    continue;
                }
                if chars.len() == 1 && chars[0].is_ascii_digit() {
                    key = chars[0] as u32;
                    key_name = u;
                    continue;
                }
                if u == "SPACE" {
                    key = 0x20;
                    key_name = "Space".into();
                    continue;
                }
                return None;
            }
        }
    }
    if key == 0 {
        return None;
    }
    let mut labels = Vec::new();
    if mods & MOD_CONTROL != 0 {
        labels.push("Ctrl");
    }
    if mods & MOD_ALT != 0 {
        labels.push("Alt");
    }
    if mods & MOD_SHIFT != 0 {
        labels.push("Shift");
    }
    if mods & MOD_WIN != 0 {
        labels.push("Win");
    }
    labels.push(&key_name);
    Some(Hotkey { modifiers: mods, vk: key, display: labels.join("+") })
}

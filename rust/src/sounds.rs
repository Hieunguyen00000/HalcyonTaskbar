//! Scene levels and the v5.4.2 automatic mix. No audio device is opened here.

use crate::config::AppConfig;
use crate::effects;
use crate::regions::RegionProfile;
use crate::scene::SceneMood;
use crate::seasons::SeasonId;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundTarget {
    pub level: f32,
    pub aux: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionSoundTraits {
    pub traffic: f32,
    pub horns: f32,
    pub birds: f32,
    pub insects: f32,
    pub waves: f32,
    pub wind: f32,
    pub animals: f32,
    pub train: f32,
}

pub fn traits(region_id: &str) -> RegionSoundTraits {
    match region_id {
        "hcmc" => RegionSoundTraits { traffic: 0.95, horns: 0.95, birds: 0.30, insects: 0.35, waves: 0.12, wind: 0.20, animals: 0.10, train: 0.45 },
        "baria-vungtau" => RegionSoundTraits { traffic: 0.45, horns: 0.30, birds: 0.50, insects: 0.50, waves: 0.90, wind: 0.45, animals: 0.20, train: 0.35 },
        "hanoi" => RegionSoundTraits { traffic: 0.85, horns: 0.85, birds: 0.40, insects: 0.40, waves: 0.10, wind: 0.20, animals: 0.10, train: 0.50 },
        "danang-hoian" => RegionSoundTraits { traffic: 0.50, horns: 0.35, birds: 0.50, insects: 0.50, waves: 0.65, wind: 0.35, animals: 0.25, train: 0.40 },
        "tokyo" => RegionSoundTraits { traffic: 0.60, horns: 0.08, birds: 0.40, insects: 0.60, waves: 0.05, wind: 0.20, animals: 0.20, train: 1.00 },
        "paris" => RegionSoundTraits { traffic: 0.55, horns: 0.50, birds: 0.50, insects: 0.20, waves: 0.08, wind: 0.25, animals: 0.10, train: 0.55 },
        "sydney" => RegionSoundTraits { traffic: 0.50, horns: 0.30, birds: 0.75, insects: 0.40, waves: 0.85, wind: 0.50, animals: 0.20, train: 0.60 },
        "newyork" => RegionSoundTraits { traffic: 1.00, horns: 1.00, birds: 0.20, insects: 0.15, waves: 0.10, wind: 0.30, animals: 0.05, train: 0.80 },
        _ => RegionSoundTraits { traffic: 0.30, horns: 0.15, birds: 0.80, insects: 0.55, waves: 0.05, wind: 0.30, animals: 0.55, train: 0.35 },
    }
}

fn bump(h: f32, center: f32, width: f32) -> f32 {
    let mut d = (h - center).abs();
    if d > 12.0 {
        d = 24.0 - d;
    }
    (-(d * d) / (2.0 * width * width)).exp()
}

pub fn traffic_of_day(hour: f32) -> f32 {
    (0.22 + 0.55 * bump(hour, 8.0, 1.6) + 0.65 * bump(hour, 17.5, 2.0) + 0.35 * bump(hour, 12.5, 2.5)).clamp(0.12, 1.0)
}

pub fn targets(region: &RegionProfile, mood: &SceneMood, season: SeasonId) -> BTreeMap<&'static str, SoundTarget> {
    let t = traits(region.id);
    let hour = mood.hour;
    let day = mood.day_k;
    let night = 1.0 - day;
    let dawn = bump(hour, 6.0, 1.4);
    let dusk = bump(hour, 18.0, 1.2);
    let rain = if mood.is_rainy { mood.rain_amt.clamp(0.3, 1.0) } else { 0.0 };
    let storm = if mood.is_storm { 1.0 } else { 0.0 };
    let snow = if mood.is_snow { mood.snow_amt.clamp(0.3, 1.0) } else { 0.0 };
    let wet = rain.max(snow * 0.4);
    let calm = 1.0 - rain.max(storm) * 0.85 - snow * 0.7;
    let bird_season = match season {
        SeasonId::Spring => 1.25,
        SeasonId::Summer => 1.0,
        SeasonId::Autumn => 0.7,
        SeasonId::Winter => 0.35,
    };
    let bug_season = match season {
        SeasonId::Spring => 0.7,
        SeasonId::Summer => 1.2,
        SeasonId::Autumn => 0.6,
        SeasonId::Winter => 0.05,
    };
    let animal_season = match season {
        SeasonId::Winter => 0.4,
        SeasonId::Autumn => 0.8,
        _ => 1.0,
    };
    let wind_season = match season {
        SeasonId::Autumn => 1.25,
        SeasonId::Winter => 1.1,
        SeasonId::Spring => 1.0,
        SeasonId::Summer => 0.9,
    };
    let traffic = t.traffic * traffic_of_day(hour) * (1.0 - snow * 0.45);
    let horns = t.horns * traffic_of_day(hour) * (1.0 - wet * 0.7);
    let birds = t.birds * bird_season * (0.12 + 0.55 * day + 0.9 * dawn + 0.3 * dusk) * calm;
    let insects = t.insects * bug_season * (0.15 + 0.85 * night + 0.35 * day) * calm * (1.0 - snow);
    let animals = t.animals * animal_season * (0.2 + 0.7 * night + 0.6 * dawn) * calm;
    let waves = t.waves * (0.55 + 0.45 * (0.4 + mood.cloudiness * 0.6 + storm).min(1.0)) * (1.0 + 0.4 * storm);
    let wind = (t.wind * wind_season * (0.35 + 0.5 * mood.cloudiness + 0.65 * storm) + 0.12 * rain).clamp(0.0, 1.0);
    let train = (if mood.is_storm { 0.8 } else { 1.0 }) * t.train * (0.35 + 0.65 * traffic_of_day(hour));
    let mut d = BTreeMap::new();
    d.insert("rain", SoundTarget { level: rain, aux: 0.0 });
    d.insert("thunder", SoundTarget { level: storm, aux: 0.0 });
    d.insert("wind", SoundTarget { level: wind, aux: 0.0 });
    d.insert("traffic", SoundTarget { level: traffic.clamp(0.0, 1.0), aux: wet });
    d.insert("horns", SoundTarget { level: horns.clamp(0.0, 1.0), aux: 0.0 });
    d.insert("train", SoundTarget { level: train.clamp(0.0, 1.0), aux: 0.0 });
    d.insert("airplane", SoundTarget { level: if mood.is_storm { 0.7 } else { 1.0 }, aux: 0.0 });
    d.insert("birds", SoundTarget { level: birds.clamp(0.0, 1.0), aux: 0.0 });
    d.insert("insects", SoundTarget {
        level: insects.clamp(0.0, 1.0),
        aux: if season == SeasonId::Summer { day } else { day * 0.3 },
    });
    d.insert("animals", SoundTarget {
        level: animals.clamp(0.0, 1.0),
        aux: (dawn * 1.5 + day * 0.3).clamp(0.0, 1.0),
    });
    d.insert("waves", SoundTarget { level: waves.clamp(0.0, 1.0), aux: 0.0 });
    d
}

pub fn gain(master: i32, effect: i32) -> f32 {
    master.clamp(0, 100) as f32 / 100.0 * (effect.clamp(0, 100) as f32 / 100.0)
}

pub fn base_volumes() -> BTreeMap<&'static str, i32> {
    BTreeMap::from([
        ("rain", 55), ("thunder", 60), ("wind", 30), ("traffic", 35), ("horns", 15), ("train", 45),
        ("airplane", 40), ("birds", 45), ("insects", 35), ("animals", 30), ("waves", 35),
    ])
}

pub fn preset(region: &RegionProfile, mood: &SceneMood, season: SeasonId) -> BTreeMap<&'static str, i32> {
    let t = traits(region.id);
    let day = mood.day_k.clamp(0.0, 1.0);
    let night = 1.0 - day;
    let storm = mood.is_storm;
    let rainy = mood.is_rainy || storm;
    let coast = ((t.waves - 0.3) / 0.5).clamp(0.0, 1.0);
    let city = ((t.traffic - 0.4) / 0.5).clamp(0.0, 1.0);
    let warm = match season {
        SeasonId::Summer => 1.0,
        SeasonId::Spring => 0.7,
        SeasonId::Autumn => 0.5,
        SeasonId::Winter => 0.1,
    };
    let base = base_volumes();
    let v = |id| base[id] as f32;
    let raw = [
        ("rain", v("rain") + if storm { 20.0 } else if rainy { 10.0 } else { 0.0 }),
        ("thunder", v("thunder") + if storm { 20.0 } else { 0.0 }),
        ("wind", v("wind") + if storm { 15.0 } else { 0.0 } + if season == SeasonId::Winter { 10.0 } else if season == SeasonId::Autumn { 5.0 } else { 0.0 }),
        ("traffic", v("traffic") + 20.0 * city - 10.0 * night - if rainy { 5.0 } else { 0.0 }),
        ("horns", v("horns") + 15.0 * city - 10.0 * night - if rainy { 5.0 } else { 0.0 }),
        ("train", v("train") + 5.0 * city),
        ("airplane", v("airplane") - if storm { 10.0 } else { 0.0 }),
        ("birds", v("birds") + 15.0 * day * (1.0 - city * 0.5) - 20.0 * night - if rainy { 15.0 } else { 0.0 }),
        ("insects", v("insects") + 25.0 * night * warm + 10.0 * day * warm - if rainy { 10.0 } else { 0.0 } - if season == SeasonId::Winter { 15.0 } else { 0.0 }),
        ("animals", v("animals") + 15.0 * night * (1.0 - city * 0.6) - if rainy { 5.0 } else { 0.0 }),
        ("waves", v("waves") + 30.0 * coast + if storm { 10.0 * coast } else { 0.0 }),
    ];
    raw.into_iter().map(|(k, val)| (k, val.round().clamp(0.0, 100.0) as i32)).collect()
}

pub fn effective(cfg: &AppConfig, preset: Option<&BTreeMap<&'static str, i32>>) -> BTreeMap<&'static str, i32> {
    let mut d = BTreeMap::new();
    for id in effects::IDS {
        let manual = !cfg.sound_auto_mix || preset.is_none() || cfg.sound_manual.iter().any(|s| s == id);
        let own = cfg.sound_volumes.get(id).copied().unwrap_or(0);
        let value = if manual {
            own
        } else {
            preset.and_then(|p| p.get(id).copied()).unwrap_or(own)
        };
        d.insert(id, value);
    }
    d
}

pub fn set_manual(cfg: &mut AppConfig, id: &str, value: i32) {
    if !effects::is_known(id) {
        return;
    }
    let value = value.clamp(0, 100);
    cfg.sound_volumes.insert(id.to_string(), value);
    if cfg.sound_auto_mix && !cfg.sound_manual.iter().any(|s| s == id) {
        cfg.sound_manual.push(id.to_string());
    }
}

pub fn set_auto_mix(cfg: &mut AppConfig, on: bool, preset: Option<&BTreeMap<&'static str, i32>>) {
    if cfg.sound_auto_mix == on {
        return;
    }
    if !on {
        for (id, v) in effective(cfg, preset) {
            if let Some(slot) = cfg.sound_volumes.get_mut(id) {
                *slot = v;
            }
        }
        cfg.sound_manual.clear();
    }
    cfg.sound_auto_mix = on;
}

pub fn reset_to_scene(cfg: &mut AppConfig) {
    cfg.sound_auto_mix = true;
    cfg.sound_manual.clear();
}

/// Bell-shaped loudness: quiet at the edges, loudest in front.
pub fn vehicle_proximity(progress: f32) -> f32 {
    if !(0.0..=1.0).contains(&progress) {
        return 0.0;
    }
    let s = (std::f32::consts::PI * progress).sin();
    s * s * s
}

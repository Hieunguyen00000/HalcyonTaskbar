//! Nine regional looks from v5.5.0. Rome, Giza, and Santorini stay removed.

use crate::i18n;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    Motorbike,
    CityBus,
    Cyclo,
    Taxi,
    Bicycle,
    FlowerBike,
    FishingBoat,
    Sailboat,
    LanternBoat,
    Mamachari,
    ClassicTaxi,
    KeiTruck,
    VintageCar,
    TourBus,
    Car,
    YellowCab,
    Ferry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaterKind {
    None,
    Sea,
    River,
    Lake,
}

#[derive(Clone, Debug)]
pub struct RegionProfile {
    pub id: &'static str,
    pub name_vi: &'static str,
    pub weather_city: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub landmarks: &'static [&'static str],
    pub filler: &'static str,
    pub road: &'static [(VehicleKind, f32)],
    pub water: &'static [(VehicleKind, f32)],
    pub water2: WaterKind,
    pub petals: bool,
    pub lanterns: bool,
    pub palms: bool,
}

impl RegionProfile {
    pub fn name(&self) -> String {
        i18n::text(&format!("Region.{}", self.id))
    }
}

pub const HCMC: RegionProfile = RegionProfile {
    id: "hcmc",
    name_vi: "TP. Hồ Chí Minh",
    weather_city: "Ho Chi Minh City",
    lat: 10.7769,
    lon: 106.7009,
    landmarks: &["landmark81", "bitexco", "notredame-sg", "baSonBridge"],
    filler: "metro",
    road: &[
        (VehicleKind::Motorbike, 6.0),
        (VehicleKind::CityBus, 1.4),
        (VehicleKind::Cyclo, 0.9),
        (VehicleKind::Taxi, 1.6),
    ],
    water: &[(VehicleKind::FishingBoat, 1.0)],
    water2: WaterKind::River,
    petals: false,
    lanterns: false,
    palms: false,
};

pub const BARIA: RegionProfile = RegionProfile {
    id: "baria-vungtau",
    name_vi: "Bà Rịa – Vũng Tàu",
    weather_city: "Vung Tau",
    lat: 10.3460,
    lon: 107.0843,
    landmarks: &["christ-vt", "lighthouse-vt", "palms-baisau"],
    filler: "coast",
    road: &[
        (VehicleKind::Motorbike, 5.0),
        (VehicleKind::Bicycle, 2.0),
        (VehicleKind::Car, 1.0),
    ],
    water: &[(VehicleKind::FishingBoat, 2.0), (VehicleKind::Sailboat, 1.4)],
    water2: WaterKind::Sea,
    petals: false,
    lanterns: false,
    palms: true,
};

pub const HANOI: RegionProfile = RegionProfile {
    id: "hanoi",
    name_vi: "Hà Nội",
    weather_city: "Hanoi",
    lat: 21.0285,
    lon: 105.8542,
    landmarks: &["turtle-tower", "longbien", "one-pillar", "thehuc"],
    filler: "oldquarter",
    road: &[
        (VehicleKind::Motorbike, 6.0),
        (VehicleKind::Cyclo, 1.4),
        (VehicleKind::FlowerBike, 1.4),
        (VehicleKind::Taxi, 0.8),
    ],
    water: &[],
    water2: WaterKind::Lake,
    petals: false,
    lanterns: false,
    palms: false,
};

pub const DANANG: RegionProfile = RegionProfile {
    id: "danang-hoian",
    name_vi: "Đà Nẵng – Hội An",
    weather_city: "Da Nang",
    lat: 16.0544,
    lon: 108.2022,
    landmarks: &["dragon-bridge", "golden-bridge", "hoian-lanterns"],
    filler: "hoian",
    road: &[
        (VehicleKind::Motorbike, 5.0),
        (VehicleKind::Bicycle, 2.0),
        (VehicleKind::Car, 0.8),
    ],
    water: &[(VehicleKind::LanternBoat, 2.0), (VehicleKind::FishingBoat, 0.6)],
    water2: WaterKind::River,
    petals: false,
    lanterns: true,
    palms: false,
};

pub const TOKYO: RegionProfile = RegionProfile {
    id: "tokyo",
    name_vi: "Tokyo / Nhật Bản",
    weather_city: "Tokyo",
    lat: 35.6762,
    lon: 139.6503,
    landmarks: &["fuji", "tokyo-tower", "torii", "sakura"],
    filler: "tokyo",
    road: &[
        (VehicleKind::Mamachari, 2.4),
        (VehicleKind::ClassicTaxi, 2.0),
        (VehicleKind::KeiTruck, 1.6),
        (VehicleKind::Car, 0.8),
    ],
    water: &[],
    water2: WaterKind::None,
    petals: true,
    lanterns: false,
    palms: false,
};

pub const PARIS: RegionProfile = RegionProfile {
    id: "paris",
    name_vi: "Paris / Pháp",
    weather_city: "Paris",
    lat: 48.8566,
    lon: 2.3522,
    landmarks: &["eiffel", "arc-triomphe", "dome"],
    filler: "haussmann",
    road: &[
        (VehicleKind::Bicycle, 2.4),
        (VehicleKind::VintageCar, 1.8),
        (VehicleKind::TourBus, 1.0),
        (VehicleKind::Car, 1.2),
    ],
    water: &[(VehicleKind::Sailboat, 0.5)],
    water2: WaterKind::River,
    petals: false,
    lanterns: false,
    palms: false,
};

pub const SYDNEY: RegionProfile = RegionProfile {
    id: "sydney",
    name_vi: "Sydney / Úc",
    weather_city: "Sydney",
    lat: -33.8688,
    lon: 151.2093,
    landmarks: &["opera-house", "harbour-bridge", "sydney-tower"],
    filler: "harbour",
    road: &[
        (VehicleKind::Car, 2.0),
        (VehicleKind::Taxi, 1.2),
        (VehicleKind::Bicycle, 1.6),
        (VehicleKind::CityBus, 0.8),
    ],
    water: &[(VehicleKind::Ferry, 1.6), (VehicleKind::Sailboat, 1.8)],
    water2: WaterKind::Sea,
    petals: false,
    lanterns: false,
    palms: false,
};

pub const NEWYORK: RegionProfile = RegionProfile {
    id: "newyork",
    name_vi: "New York / Mỹ",
    weather_city: "New York",
    lat: 40.7128,
    lon: -74.0060,
    landmarks: &["statue-liberty", "empire-state", "brooklyn-bridge"],
    filler: "manhattan",
    road: &[
        (VehicleKind::YellowCab, 4.5),
        (VehicleKind::CityBus, 1.0),
        (VehicleKind::Bicycle, 1.2),
        (VehicleKind::Car, 1.0),
    ],
    water: &[(VehicleKind::Ferry, 1.2), (VehicleKind::Sailboat, 0.5)],
    water2: WaterKind::River,
    petals: false,
    lanterns: false,
    palms: false,
};

pub const DEFAULT: RegionProfile = RegionProfile {
    id: "default",
    name_vi: "Mặc định – Quê hương & Đô thị",
    weather_city: "",
    lat: 0.0,
    lon: 0.0,
    landmarks: &["hills-bridge", "cozy-skyline"],
    filler: "village",
    road: &[
        (VehicleKind::Bicycle, 2.0),
        (VehicleKind::Car, 2.0),
        (VehicleKind::Motorbike, 1.5),
    ],
    water: &[],
    water2: WaterKind::None,
    petals: false,
    lanterns: false,
    palms: false,
};

pub const ALL: [&RegionProfile; 9] = [
    &HCMC, &BARIA, &HANOI, &DANANG, &TOKYO, &PARIS, &SYDNEY, &NEWYORK, &DEFAULT,
];

pub fn get(id: &str) -> &'static RegionProfile {
    ALL.into_iter()
        .find(|r| r.id.eq_ignore_ascii_case(id))
        .unwrap_or(&DEFAULT)
}

pub fn normalize_mode(mode: &str) -> String {
    let mut m = mode.trim().to_lowercase();
    if m.is_empty() || m == "auto" || m == "tu-dong" || m == "tự động" {
        return "auto".into();
    }
    m = match m.as_str() {
        "hochiminh" | "ho-chi-minh" | "saigon" | "sai-gon" | "tphcm" => "hcmc".into(),
        "vungtau" | "vung-tau" | "baria" | "ba-ria" | "brvt" => "baria-vungtau".into(),
        "ha-noi" => "hanoi".into(),
        "danang" | "da-nang" | "hoian" | "hoi-an" => "danang-hoian".into(),
        "japan" | "nhat-ban" => "tokyo".into(),
        "france" | "phap" => "paris".into(),
        "australia" | "uc" | "opera-house" => "sydney".into(),
        "new-york" | "nyc" | "usa" | "my" => "newyork".into(),
        _ => m,
    };
    if ALL.iter().any(|r| r.id == m) {
        m
    } else {
        "auto".into()
    }
}

pub fn match_name(name: &str) -> Option<&'static RegionProfile> {
    if name.trim().is_empty() {
        return None;
    }
    let n = fold(name);
    if n.contains("ho chi minh") || n.contains("saigon") || n.contains("sai gon") || n.contains("thu duc") {
        return Some(&HCMC);
    }
    if n.contains("vung tau") || n.contains("ba ria") || n.contains("phu my") || n.contains("long hai") {
        return Some(&BARIA);
    }
    if n.contains("ha noi") || n.contains("hanoi") {
        return Some(&HANOI);
    }
    if n.contains("da nang") || n.contains("danang") || n.contains("hoi an") || n.contains("hoian") {
        return Some(&DANANG);
    }
    if n.contains("tokyo") || n.contains("japan") || n.contains("nhat ban") {
        return Some(&TOKYO);
    }
    if n.contains("paris") || n.contains("france") {
        return Some(&PARIS);
    }
    if n.contains("sydney") || n.contains("australia") {
        return Some(&SYDNEY);
    }
    if n.contains("new york") || n.contains("manhattan") || n.contains("brooklyn") {
        return Some(&NEWYORK);
    }
    None
}

pub fn match_coords(lat: f64, lon: f64) -> Option<&'static RegionProfile> {
    if lat == 0.0 && lon == 0.0 {
        return None;
    }
    if (10.25..=10.75).contains(&lat) && (107.0..=107.6).contains(&lon) {
        return Some(&BARIA);
    }
    if (10.55..=11.2).contains(&lat) && (106.35..=107.0).contains(&lon) {
        return Some(&HCMC);
    }
    if (20.75..=21.35).contains(&lat) && (105.45..=106.1).contains(&lon) {
        return Some(&HANOI);
    }
    if (15.75..=16.25).contains(&lat) && (107.85..=108.45).contains(&lon) {
        return Some(&DANANG);
    }
    if (35.3..=36.0).contains(&lat) && (139.2..=140.1).contains(&lon) {
        return Some(&TOKYO);
    }
    if (48.6..=49.1).contains(&lat) && (2.0..=2.7).contains(&lon) {
        return Some(&PARIS);
    }
    if (-34.2..=-33.6).contains(&lat) && (150.7..=151.4).contains(&lon) {
        return Some(&SYDNEY);
    }
    if (40.5..=40.95).contains(&lat) && (-74.3..=-73.7).contains(&lon) {
        return Some(&NEWYORK);
    }
    None
}

/// Resolve a profile from the saved mode and an optional detected place.
pub fn resolve(mode: &str, weather_city: &str, place_name: Option<&str>, lat: f64, lon: f64, weather_ok: bool) -> &'static RegionProfile {
    let mode = normalize_mode(mode);
    if mode != "auto" {
        return get(&mode);
    }
    if !weather_city.trim().is_empty() {
        if let Some(r) = match_name(weather_city) {
            return r;
        }
    }
    if weather_ok {
        if let Some(name) = place_name {
            if let Some(r) = match_name(name) {
                return r;
            }
        }
        if let Some(r) = match_coords(lat, lon) {
            return r;
        }
    }
    &DEFAULT
}

const FOLD_PAIRS: &str = "àaáaảaãaạaăaằaắaẳaẵaặaâaầaấaẩaẫaậaäaåaÀaÁaẢaÃaẠaĂaẰaẮaẲaẴaẶaÂaẦaẤaẨaẪaẬaÄaÅaèeéeẻeẽeẹeêeềeếeểeễeệeëeÈeÉeẺeẼeẸeÊeỀeẾeỂeỄeỆeËeìiíiỉiĩiịiîiïiÌiÍiỈiĨiỊiÎiÏiòoóoỏoõoọoôoồoốoổoỗoộoơoờoớoởoỡoợoöoøoÒoÓoỎoÕoỌoÔoỒoỐoỔoỖoỘoƠoỜoỚoỞoỠoỢoÖoØoùuúuủuũuụuưuừuứuửuữuựuûuüuÙuÚuỦuŨuỤuƯuỪuỨuỬuỮuỰuÛuÜuỳyýyỷyỹyỵyÿyỲyÝyỶyỸyỴyŸyđdðdĐdÐdçcÇcñnÑn";

pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let mapped = fold_char(ch);
        if mapped > '\u{7f}' {
            let d = mapped.to_string().chars().next().unwrap_or(mapped);
            // Invariant-friendly path: the explicit table covers Vietnamese.
            // Remaining characters are lowercased ASCII-style when possible.
            if d.is_ascii() {
                out.push(d.to_ascii_lowercase());
            } else {
                for c in mapped.to_lowercase() {
                    out.push(c);
                }
            }
            continue;
        }
        out.push(if mapped.is_ascii_uppercase() {
            mapped.to_ascii_lowercase()
        } else {
            mapped
        });
    }
    out.replace(['-', ','], " ")
}

fn fold_char(ch: char) -> char {
    let chars: Vec<char> = FOLD_PAIRS.chars().collect();
    let mut i = 0;
    while i + 1 < chars.len() {
        if chars[i] == ch {
            return chars[i + 1];
        }
        i += 2;
    }
    ch
}

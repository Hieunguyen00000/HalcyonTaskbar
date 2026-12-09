//! Ambient effect ids. Shared by config and the mixer so neither module owns the other.

pub const IDS: [&str; 11] = [
    "rain", "thunder", "wind", "traffic", "horns", "train", "airplane", "birds", "insects", "animals", "waves",
];

pub fn is_known(id: &str) -> bool {
    IDS.contains(&id)
}

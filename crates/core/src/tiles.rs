//! The tiles of the Control Center: which there are, and which the user wants to see.
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tile { Wifi, Bluetooth, Dark, Desktop, Awake, Microphone, Screenshot, Lock, Quiet, Night, Hotspot, Airplane, Cast, Saver, Project }
use Tile::*;

/// How many the panel takes. Four of them are in sight, and the rest is a scroll away.
pub const MOST: usize = 10;
/// Beside each other, and rows in sight.
pub const ACROSS: usize = 2;
pub const ROWS: usize = 2;

impl Tile {
    pub const ALL: [Tile; 15] = [Wifi, Bluetooth, Dark, Desktop, Awake, Microphone, Screenshot, Lock, Quiet, Night, Hotspot, Airplane, Cast, Saver, Project];
    /// What a new user sees.
    pub fn usual() -> Vec<Tile> { Self::ALL[..MOST].to_vec() }
    pub fn name(self) -> &'static str {
        match self {
            Wifi => "Wi-Fi", Bluetooth => "Bluetooth", Dark => "Dark look", Desktop => "Desktop", Awake => "Keep awake", Microphone => "Microphone", Screenshot => "Screenshot", Lock => "Lock",
            Quiet => "Do not disturb", Night => "Night light", Hotspot => "Mobile hotspot", Airplane => "Airplane mode", Cast => "Cast", Saver => "Energy saver", Project => "Project",
        }
    }
    fn word(self) -> String { format!("{self:?}").to_lowercase() }
}

/// Adds a tile at the end if there is room, or takes it away.
pub fn toggled(all: &[Tile], t: Tile) -> Vec<Tile> {
    if all.contains(&t) { return all.iter().copied().filter(|x| *x != t).collect() }
    all.iter().copied().chain((all.len() < MOST).then_some(t)).collect()
}
/// Each only once, and not too many.
pub fn tidy(all: &[Tile]) -> Vec<Tile> {
    let mut out: Vec<Tile> = vec![];
    for t in all { if !out.contains(t) && out.len() < MOST { out.push(*t) } }
    out
}
/// How many rows such a list can be scrolled.
pub fn most_top(tiles: usize) -> usize { tiles.div_ceil(ACROSS).saturating_sub(ROWS) }

/// Skips words that this version doesn't know, so they can't spoil all other settings.
pub(crate) fn read<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Tile>, D::Error> {
    Ok(Vec::<String>::deserialize(d)?.iter().filter_map(|w| Tile::ALL.into_iter().find(|t| t.word() == *w)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn choosing_adds_at_the_end_and_takes_away() {
        assert_eq!(toggled(&[Wifi, Dark], Lock), [Wifi, Dark, Lock]);
        assert_eq!(toggled(&[Wifi, Dark, Lock], Dark), [Wifi, Lock]);
        // There is room for ten.
        assert_eq!(toggled(&Tile::usual(), Cast), Tile::usual());
        assert_eq!(tidy(&[Wifi, Wifi, Dark]), [Wifi, Dark]);
        assert_eq!(tidy(&Tile::ALL).len(), MOST);
    }
    #[test]
    fn four_in_sight_and_six_below() {
        assert_eq!([0, 3, 4, 5, 6, 10].map(most_top), [0, 0, 0, 1, 1, 3]);
    }
}

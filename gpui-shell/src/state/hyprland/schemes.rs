use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct HyprlandMonitor {
    // pub id: u16,
    // pub name: String,
    // pub description: String,
    // pub width: u16,
    // pub height: u16,
    pub x: i16,
    pub y: i16,
    // pub scale: f32,
    /// normal (no transforms) -> 0
    /// 90 degrees -> 1
    /// 180 degrees -> 2
    /// 270 degrees -> 3
    /// flipped -> 4
    /// flipped + 90 degrees -> 5
    /// flipped + 180 degrees -> 6
    /// flipped + 270 degrees -> 7
    pub transform: u8,
    // pub vrr: bool,
}


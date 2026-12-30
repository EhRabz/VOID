// Ported from the author's own panels for VIctory and Darner (their `hud.rs`): the palette.
//! What a painted panel is drawn from: the figures of the moment ([`Snapshot`]) and the palette.

/// The figures a painted panel is drawn from, taken every half second.
#[derive(Clone)]
pub(super) struct Snapshot {
    /// The title's frame rate.
    pub(super) fps: f64,
    /// Frame generation: frames shown for each of the title's (0: off).
    pub(super) generation: u32,
    /// The frames a second the screen shows (generated ones included).
    pub(super) screen_fps: f64,
    /// How busy the processor is, once that is known.
    pub(super) cpu: Option<crate::overlay::cpu::Load>,
    pub(super) height: u32,
}

// Palette (sRGB 0..255), the settings menu's.
pub(super) const O_WHITE: [u8; 3] = [255, 255, 255];
pub(super) const O_LABEL: [u8; 3] = [213, 162, 212];
pub(super) const O_CYAN: [u8; 3] = [190, 155, 240];

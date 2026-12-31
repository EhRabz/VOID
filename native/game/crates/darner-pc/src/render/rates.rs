//! Coarser shading (variable-rate shading) where the engine asks for it: some passes work out one colour for two or four pixels at once.
//!
//! The engine writes the rate it wants into the context, and its own list would take it from there. It counts only while the player has chosen it: the
//! picture loses sharpness, so that nobody gets it by a default. (The engine's other way, a picture that says it for every part of the screen, is not
//! done here.)
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;

static WANTED: AtomicBool = AtomicBool::new(false);
/// The card can shade a whole draw at such a rate.
static THERE: AtomicBool = AtomicBool::new(false);

pub(crate) fn ask(on: bool) {
    WANTED.store(on, Relaxed);
}

pub(super) fn set_there(tier: i32) {
    let there = tier >= D3D12_VARIABLE_SHADING_RATE_TIER_1.0;
    THERE.store(there, Relaxed);
    if !there {
        tracing::info!("PC renderer: the card has no variable-rate shading: everything is drawn in full");
    }
}

/// The player wants it, and the card can.
pub(crate) fn wanted() -> bool {
    WANTED.load(Relaxed) && THERE.load(Relaxed)
}

/// The rate for a draw, from what the engine wrote (its low byte is the rate, in the numbers of the card's own list).
pub(super) fn rate(asked: u32) -> D3D12_SHADING_RATE {
    if wanted() { known(asked) } else { D3D12_SHADING_RATE_1X1 }
}

/// Only what every such card can: 1x1, 1x2, 2x1 and 2x2.
fn known(asked: u32) -> D3D12_SHADING_RATE {
    let rate = D3D12_SHADING_RATE((asked & 0xff) as i32);
    match rate {
        D3D12_SHADING_RATE_1X2 | D3D12_SHADING_RATE_2X1 | D3D12_SHADING_RATE_2X2 => rate,
        _ => D3D12_SHADING_RATE_1X1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rates_every_card_has_are_taken() {
        assert_eq!([0, 4, 5, 0x0105, 9, 0xff].map(|asked| known(asked).0), [0, 4, 5, 5, 0, 0]);
    }
}

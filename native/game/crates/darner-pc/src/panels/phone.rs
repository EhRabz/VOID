//! A sheet of words on the game's phone (`crate::phone`), in the letters of the other panels.
use super::page::{CHOSEN, How, Page, QUIET, Side, TEXT};
use crate::phone::surface::{PHONE_H, PHONE_W, Sheet, Texels};

/// What lies behind it.
const BEHIND: u8 = 8;
/// Its first row: the phone's status bar lies above.
const TOP: usize = 30;
const ICON: usize = 128;
/// Its texels at both sides, and the height of its text.
const MARGIN: usize = 16;
const EM: f32 = 24.0;
/// So many rows are shown at once.
const ROWS: usize = 10;

/// The rows that are shown of `all`: from which on.
fn from(all: usize, chosen: usize) -> usize {
    chosen.saturating_sub(4).min(all.saturating_sub(ROWS))
}

pub(crate) fn paint(sheet: &Sheet) -> Result<Texels, String> {
    let (width, height) = if sheet.sideways { (PHONE_H as usize, PHONE_W as usize) } else { (PHONE_W as usize, PHONE_H as usize) };
    let mut texels = vec![[BEHIND, BEHIND, BEHIND, 255]; width * height];
    let over = |to: &mut [u8; 4], colours: [u8; 3], covers: u8, multiplied: bool| {
        for (to, from) in to.iter_mut().zip(colours) {
            let (from, covers) = (u32::from(from), u32::from(covers));
            let from = if multiplied { from * 255 } else { from * covers };
            *to = ((from + u32::from(*to) * (255 - covers)) / 255).min(255) as u8;
        }
    };
    let mut top = TOP;
    if let Some(icon) = sheet.icon.as_ref().filter(|icon| icon.len() == ICON * ICON * 4) {
        for (i, t) in icon.chunks_exact(4).enumerate() {
            let at = (top + i / ICON) * width + (width - ICON) / 2 + i % ICON;
            over(&mut texels[at], [t[0], t[1], t[2]], t[3], false);
        }
        top += ICON + 20;
    }
    let (size, painted) = super::paint::paint(&page(sheet, (width - 2 * MARGIN) as f32 / EM), EM)?;
    let across = size[0] as usize;
    if sheet.sideways {
        // (Words alone, in the middle.)
        top = height.saturating_sub(size[1] as usize) / 2;
    }
    for (row, line) in painted.chunks_exact(across).take(height - top).enumerate() {
        for (x, t) in line.iter().take(width - MARGIN).enumerate() {
            let [b, g, r, a] = t.to_le_bytes();
            over(&mut texels[(top + row) * width + MARGIN + x], [r, g, b], a, true);
        }
    }
    Ok(texels)
}

fn page(sheet: &Sheet, width: f32) -> Page {
    const SIDE: f32 = 0.7;
    let mut page = Page::wide(width);
    page.covers = 1.0;
    let room = width - 2.0 * SIDE;
    page.more(0.4);
    let y = page.more(1.9);
    page.words([SIDE, y], [room, 1.9], sheet.title, How::of(TEXT).em(1.35).bold().at(Side::Middle));
    if !sheet.under.is_empty() {
        let y = page.more(1.4);
        page.words([SIDE, y], [room, 1.4], sheet.under, How::of(QUIET).at(Side::Middle));
    }
    page.more(0.3);
    page.rule(SIDE);
    page.more(0.4);
    let first = from(sheet.rows.len(), sheet.rows.iter().position(|(_, chosen)| *chosen).unwrap_or(0));
    // (Without a chosen one they are lines of text, however long.)
    let menu = sheet.rows.iter().any(|(_, chosen)| *chosen);
    let high = if menu { 1.9 } else { 3.0 };
    for (text, chosen) in sheet.rows.iter().skip(first).take(ROWS) {
        let y = page.more(high);
        if *chosen {
            page.fill([SIDE / 2.0, y], [width - SIDE, high], CHOSEN);
        }
        let how = if sheet.sideways { How::of(TEXT).at(Side::Middle) } else { How::of(TEXT) };
        page.words([SIDE, y], [room, high], text, if menu { how } else { how.wrap() });
    }
    page.more(0.4);
    page.rule(SIDE);
    let y = page.more(3.0);
    let foot = How::of(QUIET).em(0.9).wrap();
    page.words([SIDE, y + 0.3], [room, 2.6], sheet.foot, if sheet.sideways { foot.at(Side::Middle) } else { foot });
    page
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_chosen_row_is_among_those_that_are_shown() {
        assert_eq!([(3, 2), (10, 9), (30, 0), (30, 12), (30, 29)].map(|(all, chosen)| super::from(all, chosen)), [0, 0, 0, 8, 20]);
    }
}

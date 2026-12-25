//! What a panel says and where: words and boxes, measured in the height of its text. Nothing of texels or of Windows.

/// Red, green, blue.
pub(super) type Colour = [u8; 3];

// VOID's own: white on black, as in F10 and the launcher.
pub(super) const GROUND: Colour = [0x08, 0x08, 0x08];
pub(super) const CHOSEN: Colour = [0x1e, 0x1e, 0x23];
pub(super) const LINE: Colour = [0x2a, 0x2a, 0x2e];
pub(super) const EDGE: Colour = [0x5c, 0x5c, 0x60];
pub(super) const TEXT: Colour = [0xf4, 0xf4, 0xf4];
pub(super) const QUIET: Colour = [0x9c, 0x9c, 0xa2];
pub(super) const ACCENT: Colour = [0xff, 0xff, 0xff];
pub(super) const VALUE: Colour = [0xb4, 0xb4, 0xba];
/// Words on [`ACCENT`].
pub(super) const INK: Colour = [0x08, 0x08, 0x08];

/// Where words stand in the room they have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    Left,
    Middle,
    Right,
}

/// How words look.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct How {
    pub(super) colour: Colour,
    /// How much larger than the panel's text.
    pub(super) em: f32,
    pub(super) bold: bool,
    pub(super) side: Side,
    /// They go on in the next line. (Otherwise they are one line in the middle of their room, cut off where it ends.)
    pub(super) wrap: bool,
    /// VOID's name, in the heavy slanted letters it has in the launcher.
    pub(super) name: bool,
}

impl How {
    pub(super) const fn of(colour: Colour) -> How {
        How { colour, em: 1.0, bold: false, side: Side::Left, wrap: false, name: false }
    }

    pub(super) const fn em(self, em: f32) -> How {
        How { em, ..self }
    }

    pub(super) const fn bold(self) -> How {
        How { bold: true, ..self }
    }

    pub(super) const fn at(self, side: Side) -> How {
        How { side, ..self }
    }

    pub(super) const fn wrap(self) -> How {
        How { wrap: true, ..self }
    }

    pub(super) const fn name(self) -> How {
        How { name: true, ..self }
    }
}

#[derive(Clone, Debug)]
pub(super) enum Mark {
    Box { at: [f32; 2], size: [f32; 2], colour: Colour },
    Words { at: [f32; 2], size: [f32; 2], text: String, how: How },
}

/// How much a panel covers of the picture under it.
const COVERS: f32 = 0.94;

/// A panel. (Boxes lie in the order they were put there; words lie over all of them.)
#[derive(Clone, Debug, Default)]
pub(super) struct Page {
    pub(super) size: [f32; 2],
    pub(super) covers: f32,
    /// F10's stars lie on its ground.
    pub(super) stars: bool,
    pub(super) marks: Vec<Mark>,
}

impl Page {
    pub(super) fn wide(width: f32) -> Page {
        Page { size: [width, 0.0], covers: COVERS, stars: false, marks: Vec::new() }
    }

    /// Room as high as this below what there is: where it begins.
    pub(super) fn more(&mut self, height: f32) -> f32 {
        let y = self.size[1];
        self.size[1] += height;
        y
    }

    pub(super) fn fill(&mut self, at: [f32; 2], size: [f32; 2], colour: Colour) {
        self.marks.push(Mark::Box { at, size, colour });
    }

    pub(super) fn words(&mut self, at: [f32; 2], size: [f32; 2], text: impl Into<String>, how: How) {
        self.marks.push(Mark::Words { at, size, text: text.into(), how });
    }

    /// A thin line across, `margin` from both sides.
    pub(super) fn rule(&mut self, margin: f32) {
        let y = self.more(0.06);
        self.fill([margin, y], [self.size[0] - 2.0 * margin, 0.06], LINE);
    }

    /// All words on it, for tests.
    #[cfg(test)]
    pub(super) fn text(&self) -> Vec<&str> {
        let words = |m| if let &Mark::Words { ref text, .. } = m { Some(text.as_str()) } else { None };
        self.marks.iter().filter_map(words).collect()
    }
}

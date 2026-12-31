//! Programs of ours that take the place of the pack's.
//!
//! A pack is made once on the player's PC, which takes minutes. A program that was put right since then runs in the place of the pack's without a new
//! pack: it binds nothing the pack's own does not ([`declared`]), so the pack's binding data holds for it. Where it does, the pack's runs.
//!
//! What was put right:
//! * the sorting of tiles for projected decals (blood, dirt, stains, markings): with waves of 32 a tile of two objects, one in its upper and one in its
//!   lower half, was taken for one, and whole squares of 8 by 8 pixels lost their blood;
//! * the search for the decals of a tile of one key: where pieces of clothing meet, the two halves of a tile got out of step in a loop with barriers that
//!   each pixel left by itself, read a piece's vertices by another's layout, and the square lost its blood too. VOID's; from Darner's program for it.
//!
//! The sources are beside them in `shaders/programs`.
//!
//! The first and this way of doing it: from Darner (cd1ef4b, 637c992) by way of Tequila v1.0.0 (`tequila-pc`, `render/renewed.rs`); GPL-3.0-or-later.
//!
//! Made with `dxc -T cs_6_6 -E main -HV 2021 -O3 -Qstrip_reflect -Qstrip_debug shaders/programs/<hash>.compute.hlsl`.
use super::compiled::{NAMELESS, Name, name};
use super::desc::Stage;

/// Compute programs by hash.
static RENEWED: [(u64, &[u8]); 2] = [
    (0x0e90_505e_ff27_4aa4, include_bytes!("../../shaders/programs/0e90505eff274aa4.dxil")),
    (0x1f1f_bd86_759b_3da2, include_bytes!("../../shaders/programs/1f1fbd86759b3da2.dxil")),
];

/// Another name when others of these run: then what was compiled before is looked through again, so that they are compiled before play and not in it.
pub(super) fn named() -> Name {
    RENEWED.iter().fold(NAMELESS, |of, (hash, code)| name(name(of, &hash.to_le_bytes()), code))
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// A part of a program's container.
fn part<'a>(code: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let parts = word(code, 28)?.min(64) as usize;
    let part = (0..parts).filter_map(|i| word(code, 32 + 4 * i)).map(|at| at as usize).find(|&at| code.get(at..at + 4) == Some(name))?;
    code.get(part + 8..part + 8 + word(code, part + 4)? as usize)
}

/// Everything a program declares to bind (the `PSV0` part of its container), in order: type, space, first and last register, and where it says so the
/// kind of the resource and its flags.
fn declared(code: &[u8]) -> Option<Vec<[u32; 6]>> {
    let data = part(code, b"PSV0")?;
    let list = 4 + word(data, 0)? as usize;
    let count = word(data, list)? as usize;
    if count == 0 {
        return Some(Vec::new());
    }
    let size = word(data, list + 4)? as usize;
    if size < 16 || count > data.len().saturating_sub(list + 8) / size {
        return None;
    }
    let mut all = (0..count)
        .map(|n| {
            let at = list + 8 + n * size;
            let kind = if size >= 20 { word(data, at + 16)? } else { 0 };
            let flags = if size >= 24 { word(data, at + 20)? } else { 0 };
            Some([word(data, at)?, word(data, at + 4)?, word(data, at + 8)?, word(data, at + 12)?, kind, flags])
        })
        .collect::<Option<Vec<_>>>()?;
    all.sort_unstable();
    Some(all)
}

/// The newer code for program `hash`, of which a pack has `code`.
pub(super) fn of(hash: u64, stage: Stage, code: &[u8]) -> Option<&'static [u8]> {
    if stage != Stage::Compute {
        return None;
    }
    let new = RENEWED.iter().find(|r| r.0 == hash)?.1;
    let there = declared(code)?;
    if !declared(new)?.iter().all(|bound| there.contains(bound)) {
        tracing::warn!("PC renderer: program {hash:016x} of the pack binds something else than our newer one: the pack's runs");
        return None;
    }
    tracing::info!("PC renderer: a newer program {hash:016x} runs in the place of the pack's");
    Some(new)
}

#[cfg(test)]
mod seams;
#[cfg(test)]
mod tiles;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_program_takes_the_place_of_one_that_binds_all_it_needs() {
        for (hash, code) in RENEWED {
            assert!(code.starts_with(b"DXBC") && word(code, 24).unwrap() as usize == code.len(), "{hash:016x}");
            assert!(code[4..20].iter().any(|&b| b != 0), "{hash:016x} has no sum, and the driver takes none without");
            assert!(!declared(code).unwrap().is_empty());
            assert_eq!(of(hash, Stage::Compute, code).unwrap().as_ptr(), code.as_ptr());
            assert!(of(hash, Stage::Pixel, code).is_none() && of(hash ^ 1, Stage::Compute, code).is_none());
        }
        assert_ne!(named(), NAMELESS);
    }

    #[test]
    fn one_that_binds_anything_else_stays() {
        let (hash, code) = RENEWED[0];
        let psv = code.windows(4).position(|w| w == b"PSV0").unwrap() + 8;
        let list = psv + 4 + word(code, psv).unwrap() as usize;
        // Another register, and another kind of resource.
        for at in [list + 8 + 8, list + 8 + 16] {
            let mut other = code.to_vec();
            other[at] ^= 1;
            assert!(of(hash, Stage::Compute, &other).is_none());
        }
        // One that lacks something ours needs: the other program does.
        assert!(of(hash, Stage::Compute, RENEWED[1].1).is_none());
        assert!(of(hash, Stage::Compute, b"no container").is_none());
        for n in 0..code.len() {
            let _ = declared(&code[..n]);
        }
    }

    /// The pack of this PC (`HUSTLER_TEST_PACK=<file>`) has every one of them in the form there is a newer one for, and gives that.
    #[test]
    #[ignore = "needs the pack of the game's programs"]
    fn every_one_has_its_place_in_the_real_pack() {
        let pack = super::super::pack::Pack::open(&super::super::pack::tests::real()).unwrap();
        for (hash, code) in RENEWED {
            assert!(pack.program(hash, Stage::Compute).unwrap().code[..] == *code, "{hash:016x}");
        }
    }
}

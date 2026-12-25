use super::super::generate::tests::{SAID_SMALL, view_at};
use super::*;

fn times(a: &M4, b: &M4) -> M4 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
}

#[test]
fn dlss_sees_down_the_third_axis_where_the_engine_sees_against_it() {
    let view = view_at(3.0);
    let [to, from] = left_handed(&view);
    let one = times(&to, &from);
    for (i, j) in (0..4).flat_map(|i| (0..4).map(move |j| (i, j))) {
        assert!((one[i][j] - f64::from(i32::from(i == j))).abs() < 1e-9, "{i} {j}: {one:?}");
    }
    // What is before the camera has a positive depth there, and lies at the same place of the screen.
    assert!(to[2][3] == 1.0 && view.to_clip[2][3] == -1.0);
    let at = |m: &M4, z: f64| std::array::from_fn::<f64, 4, _>(|j| 2.0 * m[0][j] + 3.0 * m[1][j] + z * m[2][j] + m[3][j]);
    let (theirs, engines) = (at(&to, 10.0), at(&view.to_clip, -10.0));
    assert!(theirs.iter().zip(engines).all(|(a, b)| (a - b).abs() < 1e-9), "{theirs:?} {engines:?}");
}

#[test]
fn a_frame_after_none_or_after_another_size_begins_anew() {
    let (view, said) = (view_at(3.0), Said { reset: false, ..SAID_SMALL });
    assert_eq!(constants(&view, &said, None).reset, abi::TRUE);
    let next = constants(&view, &said, Some(&view));
    assert_eq!(next.reset, abi::FALSE);
    for (i, j) in (0..4).flat_map(|i| (0..4).map(move |j| (i, j))) {
        assert!((next.clip_to_prev_clip[i][j] - f32::from(u8::from(i == j))).abs() < 1e-3, "{:?}", next.clip_to_prev_clip);
    }
    let [w, h] = said.vectors_size.map(|n| n as f32);
    assert_eq!(next.mvec_scale, [said.vectors_scale[0] / w, said.vectors_scale[1] / h]);
}

#[test]
fn without_the_unlocker_nothing_of_it_is_in() {
    assert!(!live() || ready());
    assert_eq!(problems(0), "all is well again");
    assert_eq!(problems(2), "it sees no Reflex (0x2)");
    assert_eq!(problems(0x100), "something is wrong (0x100)");
}

#[test]
fn a_short_pause_is_counted_but_does_not_flicker() {
    let mut count = Count::NEW;
    assert_eq!(count.answer(0), (1, 1));
    assert_eq!(count.answer(6), (6, 6));
    assert!((0..9).all(|_| count.answer(1) == (1, 6)));
    assert_eq!(count.answer(6), (6, 6));
    assert!((0..16).all(|_| count.answer(1).0 == 1));
    assert_eq!(count.answer(1), (1, 1));
}

use super::*;

#[test]
fn the_menus_file_is_read() {
    let values = values_in("\u{FEFF}console = series-s ; mine\n\n[x]\nquick_f10=1\nempty =\n");
    assert_eq!(values.into_iter().collect::<Vec<_>>(), [("console".to_owned(), "series-s".to_owned()), ("quick_f10".to_owned(), "1".to_owned())]);
}

/// The one test that has the menu itself: it is the process's.
#[test]
fn f10_opens_pages_and_closes_the_menu() {
    let settings = std::env::temp_dir().join(format!("void-f10-{}", std::process::id())).join("settings-native.ini");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    load(&settings);
    let press = |what: u32| {
        assert!(input_with_keys(what, true, &[]));
        input_with_keys(0, false, &[])
    };
    assert!(!input_with_keys(0, true, b"W") && painted([1280, 720]).is_none());
    assert!(press(TOGGLE));
    let first = painted([1280, 720]).unwrap();
    assert_eq!((first.at, first.size), ([0, 0], [1280, 720]));
    let before = changes();
    assert!(press(NEXT_PAGE) && changes() > before);
    assert_ne!(painted([1280, 720]).unwrap().texels, first.texels);
    // The narrow one leaves the game free around it.
    menu::set_value(state().as_mut().unwrap(), "quick_f10", "1");
    assert!(press(DOWN));
    let narrow = painted([1280, 720]).unwrap();
    assert!(narrow.at[0] > 1000 && narrow.size[0] < 300 && narrow.at[1] > 100, "{:?} {:?}", narrow.at, narrow.size);
    assert!(std::fs::read_to_string(settings.with_file_name("menu-native.ini")).unwrap().contains("quick_f10 = 1"));
    assert!(!press(BACK) && painted([1280, 720]).is_none());
    std::fs::remove_dir_all(settings.parent().unwrap()).unwrap();
}

/// The pages of the menu in the folder `VOID_F10_SHOTS`, to compare with 1.0.5's.
#[test]
#[ignore = "writes pictures; run alone with VOID_F10_SHOTS"]
fn pictures() {
    let Some(folder) = std::env::var_os("VOID_F10_SHOTS").map(std::path::PathBuf::from) else { return };
    crate::settings::load(folder.join("settings-native.ini"));
    load(&folder.join("settings-native.ini"));
    let write = |name: &str| {
        let pane = painted([1920, 1080]).unwrap();
        let mut ppm = b"P6 1920 1080 255\n".to_vec();
        for y in 0..1080 {
            for x in 0..1920 {
                let (px, py) = (u32::wrapping_sub(x, pane.at[0]), u32::wrapping_sub(y, pane.at[1]));
                let there = px < pane.size[0] && py < pane.size[1];
                let [_, r, g, b] = if there { pane.texels[(py * pane.size[0] + px) as usize] } else { 0 }.to_be_bytes();
                ppm.extend([r, g, b]);
            }
        }
        std::fs::write(folder.join(name), ppm).unwrap();
    };
    let press = |what: u32| {
        input_with_keys(what, true, &[]);
        input_with_keys(0, false, &[]);
    };
    press(TOGGLE);
    for page in 0..6 {
        write(&format!("page{page}.ppm"));
        press(NEXT_PAGE);
    }
    // The mouse on Exposure's slider, then another upscaler.
    painted([1920, 1080]).unwrap();
    look::void_mouse_click(730.0 / 1920.0, 643.0 / 1080.0);
    input_with_keys(0, false, &[]);
    write("clicked.ppm");
    press(NEXT_PAGE);
    press(NEXT_PAGE);
    press(RIGHT);
    write("fsr.ppm");
    press(RIGHT);
    write("own.ppm");
    menu::set_value(state().as_mut().unwrap(), "quick_f10", "1");
    press(0);
    look::show(state().as_mut().unwrap());
    write("own-narrow.ppm");
    menu::set_value(state().as_mut().unwrap(), "quick_f10", "0");
    for _ in 0..2 {
        press(LEFT);
    }
    for _ in 0..4 {
        press(NEXT_PAGE);
    }
    for _ in 0..4 {
        press(NEXT_PAGE);
    }
    look::VOID_PAD_VIEW.store(false, std::sync::atomic::Ordering::Relaxed);
    press(DOWN);
    write("keys.ppm");
    for _ in 0..3 {
        press(NEXT_PAGE);
    }
    for (name, down) in [("lower1.ppm", 13), ("lower2.ppm", 0), ("lower3.ppm", 60)] {
        for _ in 0..down {
            press(DOWN);
        }
        write(name);
        press(NEXT_PAGE);
        if name == "lower2.ppm" {
            for _ in 0..3 {
                press(NEXT_PAGE);
            }
        }
    }
    menu::set_value(state().as_mut().unwrap(), "quick_f10", "1");
    press(DOWN);
    write("narrow.ppm");
}

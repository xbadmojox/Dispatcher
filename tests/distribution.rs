use std::{fs, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};

#[test]
fn executable_embeds_three_ascending_mint_bars_without_a_desktop() {
    let icons = ico::IconDir::read(std::io::Cursor::new(include_bytes!(concat!(
        env!("OUT_DIR"),
        "/dispecher.ico"
    ))))
    .unwrap();
    let small = icons
        .entries()
        .iter()
        .find(|icon| icon.width() == 16 && icon.height() == 16)
        .expect("16px application icon");
    let exe = fs::read(env!("CARGO_BIN_EXE_dispecher")).unwrap();
    assert!(
        exe.windows(small.data().len())
            .any(|data| data == small.data()),
        "16px icon missing from the built application"
    );
    let image = small.decode().unwrap();
    for (row, expected) in [(4, 1), (7, 2), (12, 3)] {
        let pixels = &image.rgba_data()[row * 64..(row + 1) * 64];
        let bars = pixels
            .as_chunks::<4>()
            .0
            .split(|pixel| *pixel != [116, 236, 190, 255])
            .filter(|bar| !bar.is_empty())
            .count();
        assert_eq!(bars, expected, "row {row}");
    }
}

#[test]
fn executable_has_its_own_icon_and_an_editable_dictionary_beside_it() {
    let exe = Path::new(env!("CARGO_BIN_EXE_dispecher"));
    let wide: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    // Asking for the icon group count does not allocate icon handles.
    let count = unsafe {
        windows_sys::Win32::UI::Shell::ExtractIconExW(wide.as_ptr(), -1, null_mut(), null_mut(), 0)
    };
    assert!((1..u32::MAX).contains(&count), "Missing EXE icon");
    let path = exe.with_file_name("localization.json");
    assert!(path.is_file(), "Missing {}", path.display());
    assert!(
        fs::read(path).unwrap() == fs::read("localization.json").unwrap(),
        "Stale translations"
    );
}

use std::{fs, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};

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

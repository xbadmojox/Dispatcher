//! Run explicitly on an interactive Windows desktop (the test opens and minimizes a window).
#![cfg(not(feature = "screenshots"))]

use std::{
    fs,
    path::PathBuf,
    process::{Child, Command},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::*,
};

struct Desktop {
    dir: PathBuf,
    children: Vec<Child>,
}

impl Desktop {
    fn launch(&mut self) {
        let child = Command::new(self.dir.join("dispecher.exe"))
            .env("LOCALAPPDATA", &self.dir)
            .arg(r"C:\Windows\System32\Taskmgr.exe")
            .spawn()
            .unwrap();
        self.children.push(child);
    }

    fn running(&mut self) -> Vec<u32> {
        self.children
            .iter_mut()
            .filter_map(|child| match child.try_wait().unwrap() {
                None => Some(child.id()),
                Some(status) => {
                    assert!(status.success(), "instance exited with {status}");
                    None
                }
            })
            .collect()
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        for child in &mut self.children {
            if let Ok(None) = child.try_wait() {
                let _ = child.kill();
            }
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn window(pid: u32) -> Option<HWND> {
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> i32 {
        unsafe {
            let (pid, found) = &mut *(param as *mut (u32, Option<HWND>));
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, &mut owner);
            // winit also owns a visible 16×16 event target. Only inspect the app window.
            if *pid == owner
                && IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER).is_null()
                && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_APPWINDOW != 0
            {
                *found = Some(hwnd);
                return 0;
            }
        }
        1
    }
    let mut state: (u32, Option<HWND>) = (pid, None);
    unsafe {
        EnumWindows(Some(visit), std::ptr::from_mut(&mut state) as LPARAM);
    }
    state.1
}

fn until(message: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while !condition() {
        assert!(Instant::now() < deadline, "{message}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
#[ignore = "opens a real window on the interactive Windows desktop"]
fn launches_share_one_window_and_restore_it_after_minimize() {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_dispecher"));
    let dir = std::env::temp_dir().join(format!("Dispecher UI {}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut app = Desktop {
        dir,
        children: vec![],
    };
    fs::copy(&exe, app.dir.join("dispecher.exe")).unwrap();
    fs::copy(
        exe.with_file_name("localization.json"),
        app.dir.join("localization.json"),
    )
    .unwrap();
    fs::create_dir(app.dir.join("Dispecher")).unwrap();
    fs::write(app.dir.join("Dispecher/language.txt"), "en").unwrap();

    app.launch();
    app.launch();
    until("neither launch opened a window", || {
        app.running().iter().any(|&pid| window(pid).is_some())
    });
    until("both launches stayed running", || app.running().len() == 1);
    let hwnd = check_restore(&mut app);
    unsafe {
        PostMessageW(hwnd, WM_CLOSE, 0, 0);
    }
    until("the original window did not close", || {
        app.running().is_empty()
    });

    // A user-editable dictionary may even omit any visible window caption.
    let dictionary = app.dir.join("localization.json");
    let mut json: serde_json::Value =
        serde_json::from_slice(&fs::read(&dictionary).unwrap()).unwrap();
    for lang in json["languages"].as_array_mut().unwrap() {
        lang["strings"]["title"] = "".into();
    }
    fs::write(dictionary, serde_json::to_vec(&json).unwrap()).unwrap();
    app.launch();
    until("could not reopen after closing", || {
        app.running().iter().any(|&pid| window(pid).is_some())
    });
    let hwnd = check_restore(&mut app);
    assert_eq!(unsafe { GetWindowTextLengthW(hwnd) }, 0);
}

fn check_restore(app: &mut Desktop) -> HWND {
    let primary = app.running()[0];
    let hwnd = window(primary).unwrap();
    unsafe {
        ShowWindowAsync(hwnd, SW_MINIMIZE);
    }
    until("window did not minimize", || unsafe { IsIconic(hwnd) != 0 });
    app.launch();
    until("the repeated launch did not exit", || {
        app.running() == [primary]
    });
    until("the original window was not restored", || {
        window(primary) == Some(hwnd) && unsafe { IsIconic(hwnd) == 0 }
    });
    hwnd
}

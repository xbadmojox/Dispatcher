use super::{ProcessHandle, top_level_windows, wide};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::*,
    UI::WindowsAndMessaging::*,
};

pub struct Instance(OwnedHandle);

impl Drop for Instance {
    fn drop(&mut self) {
        // The main thread owns the mutex until the native event loop has exited.
        unsafe {
            ReleaseMutex(self.0.as_raw_handle());
        }
    }
}

fn notify_existing_window(image: &str) -> bool {
    for (pid, hwnd) in top_level_windows(false) {
        let Ok(process) = ProcessHandle::open(pid, 0) else {
            continue;
        };
        let Ok(path) = process.image_path() else {
            continue;
        };
        if path.to_string_lossy().to_lowercase() != image {
            continue;
        }
        unsafe {
            let mut owner = 0;
            GetWindowThreadProcessId(hwnd, &mut owner);
            if owner != pid || IsWindowVisible(hwnd) == 0 {
                continue;
            }
            if IsIconic(hwnd) != 0 && ShowWindowAsync(hwnd, SW_RESTORE) == 0 {
                continue;
            }
            let popup = GetLastActivePopup(hwnd);
            let target = if IsWindowVisible(popup) != 0 {
                popup
            } else {
                hwnd
            };
            // Windows can deny foreground focus if the user is working in another app.
            if SetForegroundWindow(target) == 0 {
                FlashWindowEx(&FLASHWINFO {
                    cbSize: size_of::<FLASHWINFO>() as u32,
                    hwnd,
                    dwFlags: FLASHW_TRAY,
                    uCount: 3,
                    dwTimeout: 0,
                });
            }
        }
        return true;
    }
    false
}

pub fn single_instance() -> io::Result<Option<Instance>> {
    // A portable copy (or a test build) must not prevent the installed app from starting.
    let path = ProcessHandle::open(std::process::id(), 0)?.image_path()?;
    let image = path.to_string_lossy().to_lowercase();
    let mut hash = DefaultHasher::new();
    image.hash(&mut hash);
    let name = wide(format!(r"Local\Dispecher-{:016x}", hash.finish()));
    let raw = unsafe { CreateMutexExW(null(), name.as_ptr(), 0, SYNCHRONIZATION_SYNCHRONIZE) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mutex = unsafe { OwnedHandle::from_raw_handle(raw) };
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut wait_ms = 0;
    loop {
        match unsafe { WaitForSingleObject(mutex.as_raw_handle(), wait_ms) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => return Ok(Some(Instance(mutex))),
            WAIT_TIMEOUT => {
                // The first launch may still be loading the dictionary or creating its window.
                if notify_existing_window(&image) || Instant::now() >= deadline {
                    return Ok(None);
                }
                wait_ms = 50;
            }
            _ => return Err(io::Error::last_os_error()),
        }
    }
}

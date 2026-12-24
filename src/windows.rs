use crate::language::{Problem, Text};
use crate::model::Instance;
use crate::monitor::Service;
use std::{
    collections::HashMap,
    ffi::OsStr,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{FILETIME, HWND, LPARAM, WAIT_OBJECT_0},
    Storage::FileSystem::*,
    System::{Performance::*, Services::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

pub fn ui_language() -> String {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut name = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH, including the terminator.
    let len = unsafe {
        LCIDToLocaleName(
            u32::from(GetUserDefaultUILanguage()),
            name.as_mut_ptr(),
            name.len() as i32,
            0,
        )
    };
    String::from_utf16_lossy(&name[..(len as usize).saturating_sub(1)])
}

pub fn windows() -> HashMap<u32, HWND> {
    top_level_windows(true)
}

fn top_level_windows(require_title: bool) -> HashMap<u32, HWND> {
    struct Search {
        require_title: bool,
        ids: HashMap<u32, HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        // EnumWindows calls synchronously with the pointer supplied below.
        unsafe {
            let search = &mut *(data as *mut Search);
            if IsWindowVisible(hwnd) != 0
                && (!search.require_title || GetWindowTextLengthW(hwnd) > 0)
                && GetWindow(hwnd, GW_OWNER).is_null()
                && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW == 0
            {
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                search.ids.entry(pid).or_insert(hwnd);
            }
        }
        1
    }
    let mut search = Search {
        require_title,
        ids: HashMap::new(),
    };
    unsafe {
        EnumWindows(Some(visit), std::ptr::from_mut(&mut search) as LPARAM);
    }
    search.ids
}

struct ProcessHandle(OwnedHandle);

#[cfg(not(feature = "screenshots"))]
mod instance;
#[cfg(not(feature = "screenshots"))]
pub use instance::single_instance;

fn end_allowed(pid: u32, critical: Option<bool>) -> bool {
    pid > 4 && pid != std::process::id() && critical == Some(false)
}

impl ProcessHandle {
    fn network_bytes(&self) -> Option<u64> {
        use windows_sys::Wdk::System::Threading::NtQueryInformationProcess;
        // ProcessEnergyValues on Windows 11. The base PROCESS_ENERGY_VALUES
        // starts with 4 × 2 cycle counters, then three energy values and
        // NetworkTxRxBytes. Allow room for the extended structure as well.
        const PROCESS_ENERGY_VALUES: i32 = 76;
        const NETWORK: usize = 4 * 2 + 3;
        let mut values = [0u64; 64];
        let mut used = 0;
        let status = unsafe {
            NtQueryInformationProcess(
                self.0.as_raw_handle(),
                PROCESS_ENERGY_VALUES,
                values.as_mut_ptr().cast(),
                size_of_val(&values) as u32,
                &mut used,
            )
        };
        (status == 0 && used as usize >= (NETWORK + 1) * size_of::<u64>())
            .then_some(values[NETWORK])
    }

    fn open(pid: u32, extra: PROCESS_ACCESS_RIGHTS) -> std::io::Result<Self> {
        // OpenProcess returns a new, owned handle or NULL on failure.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | extra, 0, pid);
            if handle.is_null() {
                Err(std::io::Error::last_os_error())
            } else {
                Ok(Self(OwnedHandle::from_raw_handle(handle)))
            }
        }
    }

    fn started(&self) -> Option<u64> {
        self.times().map(|(start, _)| start)
    }
    fn times(&self) -> Option<(u64, u64)> {
        let [mut start, mut exit, mut kernel, mut user] = [FILETIME::default(); 4];
        let ok = unsafe {
            GetProcessTimes(
                self.0.as_raw_handle(),
                &mut start,
                &mut exit,
                &mut kernel,
                &mut user,
            )
        };
        let ticks =
            |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        (ok != 0 && ticks(start) != 0)
            .then(|| (ticks(start), ticks(kernel).saturating_add(ticks(user))))
    }

    fn image_path(&self) -> std::io::Result<std::path::PathBuf> {
        use std::{ffi::OsString, os::windows::ffi::OsStringExt};
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        if unsafe {
            QueryFullProcessImageNameW(self.0.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut len)
        } == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        Ok(OsString::from_wide(&buffer[..len as usize]).into())
    }

    fn safe_to_end(&self, pid: u32) -> bool {
        let mut critical = 1;
        let known = unsafe { IsProcessCritical(self.0.as_raw_handle(), &mut critical) } != 0;
        end_allowed(pid, known.then_some(critical != 0))
    }

    fn exited(&self, timeout_ms: u32) -> bool {
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), timeout_ms) == WAIT_OBJECT_0 }
    }
}

pub struct ProcessCounters {
    pub started: u64,
    pub cpu: u64,
    pub disk: Option<u64>,
    pub network: Option<u64>,
}
pub fn process_counters(pid: u32, unix_start: u64) -> Option<ProcessCounters> {
    let handle = ProcessHandle::open(pid, 0).ok()?;
    let (started, cpu) = handle.times()?;
    if started / 10_000_000 != unix_start + 11_644_473_600 {
        return None;
    }
    let mut io = IO_COUNTERS::default();
    let disk = (unsafe { GetProcessIoCounters(handle.0.as_raw_handle(), &mut io) } != 0)
        .then(|| io.ReadTransferCount.saturating_add(io.WriteTransferCount));
    Some(ProcessCounters {
        started,
        cpu,
        disk,
        network: handle.network_bytes(),
    })
}

#[derive(Default)]
pub struct ProcessInfo {
    pub network_bytes: Option<u64>,
    pub started: u64,
    pub can_end: bool,
    pub efficient: bool,
}

pub fn process_info(pid: u32, path: &mut std::path::PathBuf) -> ProcessInfo {
    let Ok(process) = ProcessHandle::open(pid, 0) else {
        return ProcessInfo::default();
    };
    let handle = process.0.as_raw_handle();
    let started = process.started().unwrap_or_default();
    unsafe {
        // Prefer the image name from the very handle that supplied the creation time.
        let image = process.image_path();
        let known_path = image.is_ok();
        if let Ok(image) = image {
            *path = image;
        }
        let mut state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: 0,
            StateMask: 0,
        };
        let ok = GetProcessInformation(
            handle,
            ProcessPowerThrottling,
            std::ptr::from_mut(&mut state).cast(),
            size_of_val(&state) as u32,
        );
        ProcessInfo {
            started,
            network_bytes: if started != 0 {
                process.network_bytes()
            } else {
                None
            },
            can_end: known_path && started != 0 && process.safe_to_end(pid),
            efficient: ok != 0 && state.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0,
        }
    }
}

pub fn terminate(targets: &[Instance]) -> Result<(), Problem> {
    let mut handles = Vec::with_capacity(targets.len());
    // Pin and validate the entire selection before touching any group member.
    for &Instance { pid, started } in targets {
        let process = ProcessHandle::open(pid, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE)
            .map_err(|e| Problem::Open(pid, e.raw_os_error()))?;
        if process.started() != Some(started) || process.exited(0) {
            return Err(Problem::Changed(pid));
        }
        if !process.safe_to_end(pid) {
            return Err(Problem::Protected(pid));
        }
        handles.push((pid, process));
    }
    for (index, (pid, process)) in handles.iter().enumerate() {
        // Another group member may have caused this process to exit.
        if process.exited(0) {
            continue;
        }
        if !process.safe_to_end(*pid)
            || unsafe { TerminateProcess(process.0.as_raw_handle(), 1) } == 0
        {
            if process.exited(0) {
                continue;
            }
            return Err(Problem::Denied(*pid, index > 0));
        }
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    for (pid, process) in handles {
        if !process.exited(
            deadline
                .saturating_duration_since(std::time::Instant::now())
                .as_millis() as u32,
        ) {
            return Err(Problem::Timeout(pid));
        }
    }
    Ok(())
}

pub fn switch_to(target: Instance) -> Result<(), Problem> {
    let unavailable = Problem::NoWindow;
    let process = ProcessHandle::open(target.pid, PROCESS_SYNCHRONIZE).map_err(|_| unavailable)?;
    let hwnd = *windows().get(&target.pid).ok_or(unavailable)?;
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid != target.pid || process.started() != Some(target.started) || process.exited(0) {
            return Err(unavailable);
        }
        if IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        if SetForegroundWindow(hwnd) == 0 {
            return Err(Problem::Switch);
        }
    }
    Ok(())
}

pub fn show_file(path: &Path, properties: bool) -> Result<(), Problem> {
    use windows_sys::Win32::UI::{Input::KeyboardAndMouse::GetActiveWindow, Shell::*};
    if !path.is_absolute() || !path.is_file() {
        return Err(Problem::NoFile);
    }
    let file = wide(path);
    // Run on the window thread, where winit has initialized OLE.
    unsafe {
        if properties {
            if SHObjectProperties(
                GetActiveWindow(),
                SHOP_FILEPATH as u32,
                file.as_ptr(),
                null(),
            ) != 0
            {
                return Ok(());
            }
            return Err(Problem::Properties);
        }
        let item = ILCreateFromPathW(file.as_ptr());
        if !item.is_null() {
            let result = SHOpenFolderAndSelectItems(item, 0, null(), 0);
            ILFree(item);
            if result >= 0 {
                return Ok(());
            }
        }
        Err(Problem::Location)
    }
}

fn version_string(value: &[u16]) -> String {
    // Some version resources count bytes instead of UTF-16 units.
    let end = value.iter().position(|v| *v == 0).unwrap_or(value.len());
    String::from_utf16_lossy(&value[..end]).trim().to_owned()
}

fn program_name(file: &Path, description: &str, product: &str) -> String {
    let informative = |s: &str| {
        !s.is_empty()
            && !s.chars().any(char::is_control)
            && !file.file_name().is_some_and(|f| f.eq_ignore_ascii_case(s))
            && !["Electron", "Update", "Updater"]
                .iter()
                .any(|generic| s.eq_ignore_ascii_case(generic))
    };
    let product = product.trim();
    let description = description.trim();
    let platform = product.replace(['®', '™'], "").to_lowercase();
    let use_product = informative(product)
        && !platform.contains("microsoft windows")
        && !product.contains(['\\', '/']);
    if use_product
        && (!informative(description) || product.replace(' ', "").eq_ignore_ascii_case(description))
    {
        product.to_owned()
    } else if informative(description) {
        description.to_owned()
    } else {
        String::new()
    }
}

pub fn version(path: &Path) -> (String, String) {
    if path.as_os_str().is_empty() {
        return Default::default();
    }
    let file = wide(path);
    // VerQueryValueW returns pointers inside this version resource.
    unsafe {
        let len = GetFileVersionInfoSizeW(file.as_ptr(), null_mut());
        if len == 0 || len > 4_194_304 {
            return Default::default();
        }
        let mut data = vec![0u32; (len as usize).div_ceil(4)];
        if GetFileVersionInfoW(file.as_ptr(), 0, len, data.as_mut_ptr().cast()) == 0 {
            return Default::default();
        }
        let query = |key: &str| {
            let mut value = null_mut();
            let mut size = 0;
            let ok = VerQueryValueW(
                data.as_ptr().cast(),
                wide(key).as_ptr(),
                &mut value,
                &mut size,
            );
            let offset = (value as usize).wrapping_sub(data.as_ptr() as usize);
            if ok == 0 || offset >= len as usize || !offset.is_multiple_of(2) {
                return (null_mut(), 0);
            }
            // Translation returns bytes, string fields return characters.
            let available = (len as usize - offset) / 2;
            let units = if key == r"\VarFileInfo\Translation" {
                size / 2
            } else {
                size
            };
            (value.cast::<u16>(), (units as usize).min(available))
        };
        let (lang, size) = query(r"\VarFileInfo\Translation");
        let languages = if !lang.is_null() && size >= 2 {
            std::slice::from_raw_parts(lang, size)
        } else {
            &[]
        };
        // A neutral translation can point to an absent table even when en-US
        // strings exist (e.g. packaged Windows applications). Bound malformed tables.
        let tables = languages
            .as_chunks::<2>()
            .0
            .iter()
            .take(16)
            .map(|p| (p[0], p[1]))
            .chain([(0x409, 1200), (0x409, 1252), (0, 1200), (0x409, 0)]);
        let mut name = String::new();
        let mut company = String::new();
        for (locale, page) in tables {
            let string = |field: &str| {
                let (s, n) = query(&format!(r"\StringFileInfo\{locale:04x}{page:04x}\{field}"));
                if s.is_null() || n == 0 {
                    return String::new();
                }
                version_string(std::slice::from_raw_parts(s, n))
            };
            if name.is_empty() {
                name = program_name(path, &string("FileDescription"), &string("ProductName"));
            }
            if company.is_empty() {
                company = string("CompanyName");
            }
            if !name.is_empty() && !company.is_empty() {
                break;
            }
        }
        (name, company)
    }
}

pub mod app;
pub mod service;

pub fn services() -> Vec<Service> {
    // All strings returned by SCM reside in the same aligned buffer as the records.
    unsafe {
        let scm = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
        if scm.is_null() {
            return vec![];
        }
        let mut buf = vec![0usize; 262144 / size_of::<usize>()];
        let (mut needed, mut count, mut resume) = (0, 0, 0);
        let mut rows = vec![];
        loop {
            let ok = EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr().cast(),
                262144,
                &mut needed,
                &mut count,
                &mut resume,
                null(),
            );
            if ok == 0
                && windows_sys::Win32::Foundation::GetLastError()
                    != windows_sys::Win32::Foundation::ERROR_MORE_DATA
            {
                break;
            }
            let entries = std::slice::from_raw_parts(
                buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count as usize,
            );
            let text = |p: *const u16| {
                let mut len = 0;
                while *p.add(len) != 0 {
                    len += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
            };
            for entry in entries {
                let status = entry.ServiceStatusProcess;
                rows.push(Service {
                    config: service::config(&text(entry.lpServiceName), &status),
                    name: text(entry.lpServiceName),
                    display: text(entry.lpDisplayName),
                    pid: status.dwProcessId,
                    state: service::state(status.dwCurrentState),
                });
            }
            if ok != 0 || count == 0 {
                break;
            }
        }
        CloseServiceHandle(scm);
        rows
    }
}

pub struct Disk {
    query: PDH_HQUERY,
    idle: PDH_HCOUNTER,
}

impl Disk {
    pub fn open() -> Option<Self> {
        unsafe {
            let mut query = null_mut();
            if PdhOpenQueryW(null(), 0, &mut query) != 0 {
                return None;
            }
            let mut disk = Self {
                query,
                idle: null_mut(),
            };
            let path = wide(r"\PhysicalDisk(_Total)\% Idle Time");
            (PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut disk.idle) == 0).then_some(disk)
        }
    }

    pub fn activity(&self) -> Option<f32> {
        unsafe {
            let mut value = PDH_FMT_COUNTERVALUE::default();
            if PdhCollectQueryData(self.query) != 0
                || PdhGetFormattedCounterValue(self.idle, PDH_FMT_DOUBLE, null_mut(), &mut value)
                    != 0
                || value.CStatus > 1
            {
                return None;
            }
            Some((100. - value.Anonymous.doubleValue as f32).clamp(0., 100.))
        }
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
pub fn icon(path: &Path) -> Option<eframe::egui::ColorImage> {
    use windows_sys::Win32::{Graphics::Gdi::*, UI::Shell::*};
    const SIDE: i32 = 32;
    // Render the large shell icon into a top-down BGRA bitmap. Copy before releasing GDI objects.
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(
            wide(path).as_ptr(),
            0,
            &mut info,
            size_of_val(&info) as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        ) == 0
        {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let mut pixels = null_mut();
        let bitmap = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIDE,
                biHeight: -SIDE,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let dib = CreateDIBSection(dc, &bitmap, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
        let mut result = None;
        if !dc.is_null() && !dib.is_null() && !pixels.is_null() {
            let old = SelectObject(dc, dib);
            let dst =
                std::slice::from_raw_parts_mut(pixels.cast::<u8>(), (SIDE * SIDE * 4) as usize);
            dst.fill(0);
            if DrawIconEx(dc, 0, 0, info.hIcon, SIDE, SIDE, 0, null_mut(), DI_NORMAL) != 0 {
                GdiFlush();
                for px in dst.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                }
                if dst.as_chunks::<4>().0.iter().any(|p| p[3] != 0) {
                    result = Some(eframe::egui::ColorImage::from_rgba_premultiplied(
                        [SIDE as usize; 2],
                        dst,
                    ));
                }
            }
            SelectObject(dc, old);
        }
        if !dib.is_null() {
            DeleteObject(dib);
        }
        if !dc.is_null() {
            DeleteDC(dc);
        }
        DestroyIcon(info.hIcon);
        result
    }
}

fn is_program(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

pub fn choose_program(text: &Text) -> Option<std::path::PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buffer = vec![0u16; 32768];
    let filter = wide(format!("{}\0*.exe\0", text.file_filter));
    let title = wide(&text.run_title);
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() },
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrTitle: title.as_ptr(),
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return None;
    }
    let end = buffer.iter().position(|c| *c == 0)?;
    let path = std::path::PathBuf::from(OsString::from_wide(&buffer[..end]));
    is_program(&path).then_some(path)
}
#[cfg(test)]
pub fn test_child() -> std::process::Child {
    use std::{
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    // findstr exits on EOF if a failed assertion drops the write end of the pipe.
    Command::new(Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\findstr.exe"))
        .arg("dispecher")
        .stdin(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_shell_shows_three_ascending_mint_bars() {
        let image = icon(&std::env::current_exe().unwrap()).expect("Windows shell icon");
        assert!(
            image.width() >= 20 && image.height() >= 20,
            "avoid enlarging a 16px icon in a 20px row slot"
        );
        let mint = eframe::egui::Color32::from_rgb(116, 236, 190);
        let bars = |y| {
            let row = &image.pixels[y * image.width()..(y + 1) * image.width()];
            row.split(|&pixel| pixel != mint)
                .filter(|bar| !bar.is_empty())
                .count()
        };
        assert_eq!(bars(image.height() / 4), 1);
        assert_eq!(bars(image.height() * 7 / 16), 2);
        assert_eq!(bars(image.height() * 3 / 4), 3);
    }

    #[test]
    fn critical_or_unknown_status_blocks_even_an_ordinary_pid() {
        let pid = std::process::id() + 1;
        assert!(end_allowed(pid, Some(false)));
        assert!(!end_allowed(pid, Some(true)));
        assert!(!end_allowed(pid, None));
    }
    #[test]
    fn terminate_checks_whole_group_before_stopping_only_confirmed_instances() {
        let mut first = test_child();
        let mut second = test_child();
        let data = crate::monitor::Monitor::default().read();
        let process = |pid| data.processes.iter().find(|p| p.pid == pid).unwrap();
        let a = process(first.id()).instance();
        let b = process(second.id()).instance();
        let stale = Instance {
            started: b.started + 1,
            ..b
        };
        assert!(terminate(&[a, stale]).is_err());
        assert!(first.try_wait().unwrap().is_none());
        assert!(second.try_wait().unwrap().is_none());
        terminate(&[a, b]).unwrap();
        assert!(first.try_wait().unwrap().is_some());
        assert!(second.try_wait().unwrap().is_some());
    }

    #[test]
    fn snapshot_offers_end_only_for_identifiable_noncritical_targets() {
        let mut child = test_child();
        let data = crate::monitor::Monitor::default().read();
        let process = |pid| data.processes.iter().find(|p| p.pid == pid).unwrap();
        assert!(!process(std::process::id()).can_end);
        assert!(!process(4).can_end);
        assert!(process(child.id()).can_end);
        child.wait().unwrap();
    }
    #[test]
    fn program_name_uses_product_for_placeholders_but_keeps_component_descriptions() {
        for (file, desc, product, expected) in [
            (
                "kpm.exe",
                "Kaspersky Password Manager",
                "",
                "Kaspersky Password Manager",
            ),
            (
                "SnippingTool.exe",
                "SnippingTool.exe",
                "Snipping Tool",
                "Snipping Tool",
            ),
            (
                "GitHubDesktop.exe",
                "Electron",
                "GitHub Desktop",
                "GitHub Desktop",
            ),
            ("app.exe", "", "Example Studio", "Example Studio"),
            (
                "EpicGamesLauncher.exe",
                "EpicGamesLauncher",
                "Unreal Engine",
                "EpicGamesLauncher",
            ),
            ("TestSuite.exe", "TestSuite", "Test Suite", "Test Suite"),
            (
                "steamwebhelper.exe",
                "Steam Client WebHelper",
                "Steam",
                "Steam Client WebHelper",
            ),
            (
                "svchost.exe",
                "Host Process",
                "Microsoft® Windows® Operating System",
                "Host Process",
            ),
            (
                "Shell.exe",
                "",
                "Операционная система Microsoft® Windows®",
                "",
            ),
            ("Update.exe", "Update", "Update", ""),
            ("tool.exe", "tool.exe", "", ""),
        ] {
            assert_eq!(
                program_name(Path::new(file), desc, product),
                expected,
                "{file}"
            );
        }
    }

    #[test]
    fn file_description_stops_before_next_version_field() {
        let value: Vec<_> = "NVIDIA App\0\0\u{38}\u{1}FileVersion"
            .encode_utf16()
            .collect();
        assert_eq!(version_string(&value), "NVIDIA App");
    }

    #[test]
    fn missing_process_path_is_recovered_from_windows() {
        let mut path = std::path::PathBuf::new();
        process_info(std::process::id(), &mut path);
        assert_eq!(path, std::env::current_exe().unwrap());
    }
    #[test]
    fn file_dialog_rejects_non_programs_even_if_typed() {
        for (file, allowed) in [
            (r"C:\Apps\sample.EXE", true),
            (r"C:\downloads\test.exe.cmd", false),
            ("note.txt", false),
        ] {
            assert_eq!(is_program(Path::new(file)), allowed, "{file}");
        }
    }
}

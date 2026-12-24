//! Resolve display data only. Never invoke a Run command or resolve a link interactively.
use std::path::{Component, Path, PathBuf, Prefix};
use windows_sys::Win32::{
    Storage::FileSystem::GetDriveTypeW,
    System::{Environment::ExpandEnvironmentStringsW, WindowsProgramming::DRIVE_FIXED},
};

fn expand(text: &str) -> Option<String> {
    if !text.contains('%') {
        return Some(text.to_owned());
    }
    let mut buffer = vec![0u16; 32768];
    let len = unsafe {
        ExpandEnvironmentStringsW(
            super::wide(text).as_ptr(),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
        )
    } as usize;
    String::from_utf16(buffer.get(..len.checked_sub(1)?)?).ok()
}

fn local_file(path: &Path) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return false;
    };
    if parts.next() != Some(Component::RootDir)
        || !parts
            .all(|p| matches!(p, Component::Normal(s) if !s.to_string_lossy().contains([':', '"'])))
    {
        return false;
    }
    let root = [letter as u16, b':' as u16, b'\\' as u16, 0];
    if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
        return false;
    }
    // A drive path can still leave the machine via a symlink or junction.
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    let mut current = PathBuf::new();
    for part in path.components() {
        current.push(part);
        if matches!(part, Component::Normal(_))
            && !current
                .symlink_metadata()
                .is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
        {
            return false;
        }
    }
    path.is_file()
}

pub fn from_command(command: &str) -> Option<PathBuf> {
    let expanded = expand(command)?;
    let command = expanded.trim_start();
    let (program, args) = if command.starts_with('"') {
        quoted_arg(command)?
    } else {
        let end = command
            .to_ascii_lowercase()
            .match_indices(".exe")
            .map(|(i, _)| i + 4)
            .find(|&i| command[i..].chars().next().is_none_or(char::is_whitespace))?;
        command.split_at(end)
    };
    program_file(PathBuf::from(program), args)
}

fn quoted_arg(text: &str) -> Option<(&str, &str)> {
    let (value, rest) = text.strip_prefix('"')?.split_once('"')?;
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then_some((value, rest))
}

fn program_file(path: PathBuf, args: &str) -> Option<PathBuf> {
    if !super::is_program(&path) || !local_file(&path) {
        return None;
    }
    Some(launched_app(&path, args).unwrap_or(path))
}

// Squirrel-based apps register the shared updater in Run. Only look for a
// bare executable name within a versioned subdirectory of this installation.
fn launched_app(updater: &Path, args: &str) -> Option<PathBuf> {
    if !updater.file_name()?.eq_ignore_ascii_case("Update.exe") {
        return None;
    }
    let arg = args
        .trim_start()
        .strip_prefix("--processStart")?
        .strip_prefix(char::is_whitespace)?
        .trim_start();
    let name = if arg.starts_with('"') {
        quoted_arg(arg)?.0
    } else {
        arg.split_whitespace().next()?
    };
    if name.contains(['/', '\\', ':']) || !super::is_program(Path::new(name)) {
        return None;
    }
    updater
        .parent()?
        .read_dir()
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let version =
                semver::Version::parse(entry.file_name().to_str()?.strip_prefix("app-")?).ok()?;
            let path = entry.path().join(name);
            local_file(&path).then_some((version, path))
        })
        .max()
        .map(|(_, path)| path)
}

pub fn from_folder(path: &Path) -> Option<PathBuf> {
    if !local_file(path) {
        return None;
    }
    if super::is_program(path) {
        return Some(path.to_owned());
    }
    if !path.extension()?.eq_ignore_ascii_case("lnk") {
        return None;
    }
    use ::windows::{
        Win32::{
            System::Com::*,
            UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink},
        },
        core::{Interface, PCWSTR},
    };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    // Read the stored path without invoking Resolve, running the shortcut or saving it.
    let mut buffer = vec![0u16; 32768];
    let mut args = vec![0u16; 32768];
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
        let _apartment = Apartment;
        let shortcut: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        shortcut
            .cast::<IPersistFile>()
            .ok()?
            .Load(PCWSTR(super::wide(path).as_ptr()), STGM_READ)
            .ok()?;
        shortcut
            .GetPath(&mut buffer, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        if shortcut.GetArguments(&mut args).is_err() {
            args[0] = 0;
        }
    }
    let end = buffer.iter().position(|ch| *ch == 0)?;
    let target = PathBuf::from(expand(&String::from_utf16(&buffer[..end]).ok()?)?);
    let end = args.iter().position(|ch| *ch == 0)?;
    program_file(target, &String::from_utf16_lossy(&args[..end]))
}

// SystemProcessIdInformation can provide the image name for display when
// QueryFullProcessImageNameW is unavailable. It is not a process handle and
// must never be used to authorize an action or to identify group members.
pub struct Drives(Vec<(String, String)>);

impl Default for Drives {
    fn default() -> Self {
        use windows_sys::Win32::Storage::FileSystem::{GetLogicalDrives, QueryDosDeviceW};
        let mask = unsafe { GetLogicalDrives() };
        let mut drives = Vec::new();
        for index in 0..26 {
            if mask & (1 << index) == 0 {
                continue;
            }
            let drive = format!("{}:", (b'A' + index) as char);
            let mut buffer = [0u16; 512];
            if unsafe {
                QueryDosDeviceW(
                    super::wide(&drive).as_ptr(),
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                )
            } == 0
            {
                continue;
            }
            if let Some(end) = buffer.iter().position(|v| *v == 0)
                && let Ok(device) = String::from_utf16(&buffer[..end])
                && device.starts_with(r"\Device\HarddiskVolume")
            {
                drives.push((format!(r"{device}\"), drive));
            }
        }
        Self(drives)
    }
}

impl Drives {
    pub fn process_file(&self, pid: u32, exe: &str) -> Option<PathBuf> {
        use windows_sys::{
            Wdk::System::SystemInformation::NtQuerySystemInformation,
            Win32::Foundation::UNICODE_STRING,
        };
        #[repr(C)]
        struct ProcessIdInformation {
            pid: usize,
            image: UNICODE_STRING,
        }
        const PROCESS_ID_INFORMATION: i32 = 88;
        let mut buf = [0u16; 2048];
        let mut query = ProcessIdInformation {
            pid: pid as usize,
            image: UNICODE_STRING {
                Length: 0,
                MaximumLength: size_of_val(&buf) as u16,
                Buffer: buf.as_mut_ptr(),
            },
        };
        let status = unsafe {
            NtQuerySystemInformation(
                PROCESS_ID_INFORMATION,
                (&raw mut query).cast(),
                size_of_val(&query) as u32,
                std::ptr::null_mut(),
            )
        };
        if status != 0 || !query.image.Length.is_multiple_of(2) {
            return None;
        }
        let image = String::from_utf16(buf.get(..usize::from(query.image.Length) / 2)?).ok()?;
        let path = self.0.iter().find_map(|(prefix, drive)| {
            image
                .strip_prefix(prefix)
                .map(|name| PathBuf::from(format!(r"{drive}\{name}")))
        })?;
        (path.file_name()?.eq_ignore_ascii_case(exe) && super::is_program(&path)).then_some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_path_from_pid_must_match_the_sampled_executable() {
        let drives = Drives::default();
        let pid = std::process::id();
        let exe = std::env::current_exe().unwrap();
        assert_eq!(
            drives
                .process_file(pid, exe.file_name().unwrap().to_str().unwrap())
                .as_ref(),
            Some(&exe)
        );
        assert_eq!(drives.process_file(pid, "another-process.exe"), None);
    }

    fn create_link(link: &Path, exe: &Path, args: &str) {
        use ::windows::{
            Win32::{
                System::Com::*,
                UI::Shell::{IShellLinkW, ShellLink},
            },
            core::{Interface, PCWSTR},
        };
        assert!(!link.exists());
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
            let shortcut: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            shortcut
                .SetPath(PCWSTR(super::super::wide(exe).as_ptr()))
                .unwrap();
            shortcut
                .SetArguments(PCWSTR(super::super::wide(args).as_ptr()))
                .unwrap();
            shortcut
                .cast::<IPersistFile>()
                .unwrap()
                .Save(PCWSTR(super::super::wide(link).as_ptr()), true)
                .unwrap();
            drop(shortcut);
            CoUninitialize();
        }
    }

    #[test]
    fn folder_executable_and_real_shortcut_use_the_target_file() {
        let exe = std::env::current_exe().unwrap();
        let link = std::env::temp_dir().join(format!("Test link {}.LnK", std::process::id()));
        create_link(&link, &exe, "");
        let target = from_folder(&link);
        std::fs::remove_file(link).unwrap();
        assert_eq!(target.as_deref(), Some(exe.as_path()));
        assert_eq!(from_folder(&exe), Some(exe));
    }

    #[test]
    fn squirrel_launcher_uses_the_installed_app_in_the_latest_version_folder() {
        let root = std::env::temp_dir().join(format!("Test Launcher {}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let update = root.join("Update.exe");
        std::fs::write(&update, []).unwrap();
        let old = root.join("app-1.0.9");
        let new = root.join("app-1.0.12");
        for dir in [&old, &new] {
            std::fs::create_dir(dir).unwrap();
            std::fs::write(dir.join("Example.exe"), []).unwrap();
        }
        let link = root.join("Example.lnk");
        create_link(&link, &update, r#"--processStart "Example.exe""#);
        // Shell may expand the 8.3 components of TEMP when it resolves a shortcut.
        // Compare both paths while the fixture files still exist.
        let linked = from_folder(&link)
            .map(|path| path.canonicalize())
            .transpose();
        let expected_target = new.join("Example.exe").canonicalize();
        std::fs::remove_file(link).unwrap();
        let malformed = from_command(&format!(
            r#""{}" --processStart "Example.exe".cmd"#,
            update.display()
        ));
        let app = from_command(&format!(
            r#""{}" --processStart "Example.exe""#,
            update.display()
        ));
        let other = from_command(&format!(
            r#""{}" --processStart ..\Other.exe"#,
            update.display()
        ));
        for dir in [&old, &new] {
            std::fs::remove_file(dir.join("Example.exe")).unwrap();
            std::fs::remove_dir(dir).unwrap();
        }
        std::fs::remove_file(&update).unwrap();
        std::fs::remove_dir(root).unwrap();
        assert_eq!(app, Some(new.join("Example.exe")));
        assert_eq!(other, Some(update.clone()));
        assert_eq!(linked.unwrap(), Some(expected_target.unwrap()));
        assert_eq!(malformed, Some(update));
    }

    #[test]
    fn only_a_local_program_at_the_start_of_the_command_supplies_an_icon() {
        let root = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        for command in [
            r#"  "%SystemRoot%\explorer.exe" /n"#,
            r#"%SystemRoot%\explorer.exe /select,"Z:\Data\another.exe""#,
        ] {
            assert_eq!(
                from_command(command).as_deref(),
                Some(root.join("explorer.exe").as_path())
            );
        }
        let shell = PathBuf::from(std::env::var_os("ComSpec").unwrap());
        for command in [r#""%ComSpec%" /d"#, "%ComSpec% /d"] {
            assert_eq!(from_command(command).as_ref(), Some(&shell), "{command}");
        }
        let sample = std::env::temp_dir().join(format!("Test app {}.exe", std::process::id()));
        std::fs::File::create_new(&sample).unwrap();
        let parsed = from_command(&format!("{} -silent", sample.display()));
        std::fs::remove_file(&sample).unwrap();
        assert_eq!(parsed, Some(sample));
        for other in [
            r#"cmd /c "%SystemRoot%\explorer.exe""#,
            r#""%SystemRoot%\explorer.exe"#,
            r#""%SystemRoot%\explorer.exe".cmd"#,
            r"\\server\share\tool.exe",
            r"\\?\UNC\test\tool.exe",
            r"%SystemRoot%\explorer.exe.cmd",
            r"tool.exe",
            r"C:\not-a-real-dispecher-binary.exe",
        ] {
            assert_eq!(from_command(other), None, "{other}");
        }
    }
}

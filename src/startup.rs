use crate::{
    control::{Failure, fingerprint},
    monitor::Startup,
};
use std::{
    io::{self, Read},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::SystemTime,
};
use winreg::{RegKey, RegValue, enums::*};

const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

pub(crate) fn startup_state(value: Result<winreg::RegValue, std::io::ErrorKind>) -> Option<bool> {
    // Missing override means the Run entry applies. A failed read is inconclusive.
    match value {
        Err(std::io::ErrorKind::NotFound) => Some(true),
        Ok(v) if v.vtype == winreg::enums::REG_BINARY && v.bytes.len() == 12 => {
            match v.bytes[..4] {
                [3 | 7, 0, 0, 0] => Some(false),
                [2 | 6, 0, 0, 0] => Some(true),
                _ => None,
            }
        }
        _ => None,
    }
}

fn scope(personal: bool) -> (RegKey, Option<PathBuf>) {
    let (hive, dir) = if personal {
        (HKEY_CURRENT_USER, "APPDATA")
    } else {
        (HKEY_LOCAL_MACHINE, "PROGRAMDATA")
    };
    let folder = std::env::var_os(dir)
        .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs\Startup"));
    (RegKey::predef(hive), folder)
}

#[derive(Clone)]
pub struct StartupApp {
    pub item: Startup,
    pub title: String,
    /// Only EXE metadata describes the application independently of its startup entry.
    pub has_file_title: bool,
    pub path: PathBuf,
}

impl StartupApp {
    pub fn caption(&self) -> String {
        if self.title == self.item.name {
            self.title.clone()
        } else {
            format!("{} ({})", self.title, self.item.name)
        }
    }

    pub fn details(&self) -> String {
        let mut text = self.caption();
        if let Some(file) = self.path.file_name() {
            text.push('\n');
            text.push_str(&file.to_string_lossy());
        }
        text
    }
}

impl From<Startup> for StartupApp {
    fn from(item: Startup) -> Self {
        let title = if item.source == "StartupFolder"
            && item.name.to_ascii_lowercase().ends_with(".lnk")
            && item.name.len() > 4
        {
            item.name[..item.name.len() - 4].to_owned()
        } else {
            item.name.clone()
        };
        Self {
            item,
            title,
            has_file_title: false,
            path: PathBuf::new(),
        }
    }
}

enum Source {
    Run(String),
    File(PathBuf),
}

#[derive(Default)]
pub struct Catalog {
    known: std::collections::HashMap<Startup, StartupApp>,
    refreshed: Option<std::time::Instant>,
}

impl Catalog {
    fn applications(
        &mut self,
        root: &RegKey,
        folder: Option<&Path>,
        personal: bool,
    ) -> Vec<StartupApp> {
        scan(root, folder, personal, |item, source| {
            if let Some(app) = self.known.get(&item) {
                return app.clone();
            }
            let mut app = StartupApp::from(item);
            let path = source.and_then(|s| match s {
                Source::Run(command) => crate::windows::app::from_command(&command),
                Source::File(path) => crate::windows::app::from_folder(&path),
            });
            if let Some(path) = path {
                let (name, _) = crate::windows::version(&path);
                if !name.is_empty() {
                    app.title = name;
                    app.has_file_title = true;
                }
                app.path = path;
            }
            app
        })
    }

    pub fn list(&mut self) -> Vec<StartupApp> {
        // Re-read registry and shortcut identities every tick, but avoid reloading
        // unchanged PE resources or invoking COM at the sampling frequency.
        if self.refreshed.is_none_or(|t| t.elapsed().as_secs() >= 30) {
            self.known.clear();
            self.refreshed = Some(std::time::Instant::now());
        }
        let apps: Vec<_> = [true, false]
            .into_iter()
            .flat_map(|personal| {
                let (root, folder) = scope(personal);
                self.applications(&root, folder.as_deref(), personal)
            })
            .collect();
        self.known = apps
            .iter()
            .map(|app| (app.item.clone(), app.clone()))
            .collect();
        apps
    }
}

pub fn list_scope(personal: bool) -> Vec<Startup> {
    let (root, folder) = scope(personal);
    entries(&root, folder.as_deref(), personal)
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\Wow6432Node\Microsoft\Windows\CurrentVersion\Run";

fn command_info(value: &RegValue) -> Option<(u64, String)> {
    if !matches!(value.vtype, REG_SZ | REG_EXPAND_SZ) || !value.bytes.len().is_multiple_of(2) {
        return None;
    }
    let words: Vec<u16> = value
        .bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect();
    let command = String::from_utf16(words.strip_suffix(&[0]).unwrap_or(&words)).ok()?;
    if command.trim().is_empty() || command.contains('\0') {
        return None;
    }
    Some((
        fingerprint(&(value.vtype.clone() as u32, &value.bytes)),
        command,
    ))
}

// During a change keep the file open with write/delete sharing denied through the
// approval write. Do not follow reparse points or load a large executable every tick.
fn file_id(path: &Path) -> io::Result<(u64, std::fs::File)> {
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    };
    let file = std::fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut link = vec![];
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"))
    {
        if meta.len() > 1024 * 1024 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        (&file).read_to_end(&mut link)?;
    }
    Ok((
        fingerprint(&(
            meta.creation_time(),
            meta.last_write_time(),
            meta.len(),
            link,
        )),
        file,
    ))
}

fn entries(root: &RegKey, folder: Option<&Path>, personal: bool) -> Vec<Startup> {
    // Action validation (including the elevated helper) never loads app metadata.
    scan(root, folder, personal, |item, _| item)
}

fn scan<T>(
    root: &RegKey,
    folder: Option<&Path>,
    personal: bool,
    mut row: impl FnMut(Startup, Option<Source>) -> T,
) -> Vec<T> {
    let mut result = vec![];
    for (key, source) in [(RUN, "Run"), (RUN32, "Run32"), ("", "StartupFolder")] {
        let approved = root
            .open_subkey(format!(r"{APPROVED}\{source}"))
            .map_err(|e| e.kind());
        let mut add = |name: String, origin: Option<(u64, Source)>| {
            if name.is_empty() || name.contains('\u{fffd}') {
                return;
            }
            let enabled = startup_state(
                approved
                    .as_ref()
                    .map_err(|kind| *kind)
                    .and_then(|k| k.get_raw_value(&name).map_err(|e| e.kind())),
            );
            result.push(row(
                Startup {
                    name,
                    personal,
                    source,
                    enabled: origin.as_ref().and(enabled),
                    identity: origin.as_ref().map_or(0, |(id, _)| *id),
                },
                origin.map(|(_, s)| s),
            ));
        };
        if key.is_empty() {
            if let Some(folder) = folder
                && let Ok(files) = folder.read_dir()
            {
                for file in files.flatten() {
                    let Ok(name) = file.file_name().into_string() else {
                        continue;
                    };
                    if !name.eq_ignore_ascii_case("desktop.ini")
                        && let Ok(meta) = file.metadata()
                        && meta.is_file()
                    {
                        add(
                            name,
                            file_id(&file.path())
                                .ok()
                                .map(|(id, _)| (id, Source::File(file.path()))),
                        );
                    }
                }
            }
        } else if let Ok(run) = root.open_subkey(key) {
            for (name, value) in run.enum_values().flatten() {
                add(
                    name,
                    command_info(&value).map(|(id, command)| (id, Source::Run(command))),
                );
            }
        }
    }
    result
}

pub fn apply(item: &Startup) -> Result<(), Failure> {
    let (root, folder) = scope(item.personal);
    toggle(&root, folder.as_deref(), item)
}

fn toggle(root: &RegKey, folder: Option<&Path>, item: &Startup) -> Result<(), Failure> {
    let changed = || Failure::Changed;
    let enabled = item.enabled.ok_or_else(changed)?;
    if !entries(root, folder, item.personal).contains(item) {
        return Err(changed());
    }
    let path = format!(r"{APPROVED}\{}", item.source);
    let (key, _) = root
        .create_subkey_with_flags(path, KEY_QUERY_VALUE | KEY_SET_VALUE)
        .map_err(Failure::opening)?;
    let raw = key.get_raw_value(&item.name).map_err(|e| e.kind());
    let family = raw
        .as_ref()
        .ok()
        .and_then(|v| v.bytes.first())
        .map_or(2, |f| *f & !1);
    if startup_state(raw) != Some(enabled) {
        return Err(changed());
    }
    // StartupApproved stores a DWORD followed by the disable time (Windows FILETIME).
    // Only the approval changes. The Run value or the actual shortcut stays in place.
    let mut bytes = vec![0u8; 12];
    bytes[0] = family | u8::from(enabled);
    if enabled {
        let elapsed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(io::Error::other)?;
        let ticks = 116_444_736_000_000_000u64 + (elapsed.as_nanos() / 100) as u64;
        bytes[4..].copy_from_slice(&ticks.to_le_bytes());
    }
    let _guard = match item.source {
        "StartupFolder" => {
            let path = folder.ok_or_else(changed)?.join(&item.name);
            let (id, file) = file_id(&path).map_err(|_| changed())?;
            if id != item.identity {
                return Err(changed());
            }
            Some(file)
        }
        "Run" | "Run32" => {
            let command = root
                .open_subkey(if item.source == "Run" { RUN } else { RUN32 })?
                .get_raw_value(&item.name)?;
            if command_info(&command).map(|(id, _)| id) != Some(item.identity) {
                return Err(changed());
            }
            None
        }
        _ => return Err(changed()),
    };
    key.set_raw_value(
        &item.name,
        &RegValue {
            vtype: REG_BINARY,
            bytes,
        },
    )?;
    if startup_state(key.get_raw_value(&item.name).map_err(|e| e.kind())) != Some(!enabled) {
        return Err(changed());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const APPROVAL: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const WOW: &str = r"Software\Wow6432Node\Microsoft\Windows\CurrentVersion\Run";
    struct Fixture {
        root: RegKey,
        key: String,
        folder: PathBuf,
    }
    impl Fixture {
        fn new(case: &str) -> Self {
            let name = format!("Dispatcher-{}-{case}", std::process::id());
            let key = format!(r"Software\{name}");
            let (root, created) = RegKey::predef(HKEY_CURRENT_USER)
                .create_subkey(&key)
                .unwrap();
            assert_eq!(created, REG_CREATED_NEW_KEY);
            let folder = std::env::temp_dir().join(name);
            std::fs::create_dir(&folder).unwrap();
            Self { root, key, folder }
        }
        fn flip(&self, item: &Startup) -> Result<(), Failure> {
            toggle(&self.root, Some(&self.folder), item)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.key);
            let _ = std::fs::remove_file(self.folder.join("Report.lnk"));
            let _ = std::fs::remove_dir(&self.folder);
        }
    }
    #[test]
    fn startup_resolves_program_but_toggles_the_original_registry_value() {
        let f = Fixture::new("program");
        let run = f.root.create_subkey(WOW).unwrap().0;
        let exe = std::env::current_exe().unwrap();
        let command = format!(r#""{}" -private"#, exe.display());
        run.set_value("short-key", &command).unwrap();
        let app = Catalog::default()
            .applications(&f.root, None, false)
            .pop()
            .unwrap();
        assert_eq!(app.title, "Dispatcher");
        assert!(app.has_file_title);
        assert_eq!(app.path, exe);
        f.flip(&app.item).unwrap();
        assert_eq!(run.get_value::<String, _>("short-key").unwrap(), command);
        let approved = f.root.open_subkey(format!(r"{APPROVAL}\Run32")).unwrap();
        assert_eq!(approved.get_raw_value("short-key").unwrap().bytes[0], 3);
        assert!(approved.get_raw_value("Dispatcher").is_err());
    }

    #[test]
    fn shortcut_uses_full_filename_without_touching_the_file() {
        let f = Fixture::new("shortcut");
        let file = f.folder.join("Report.lnk");
        std::fs::write(&file, b"sample").unwrap();
        let item = || entries(&f.root, Some(&f.folder), true).pop().unwrap();
        let old = item();
        assert_eq!(old.name, "Report.lnk");
        f.flip(&old).unwrap();
        let key = f
            .root
            .open_subkey(format!(r"{APPROVAL}\StartupFolder"))
            .unwrap();
        let raw = key.get_raw_value("Report.lnk").unwrap();
        assert_eq!(
            (raw.vtype, raw.bytes.len(), raw.bytes[0]),
            (REG_BINARY, 12, 3)
        );
        assert_ne!(raw.bytes[4..], [0; 8]);
        assert!(!item().enabled.unwrap());
        assert!(f.flip(&old).is_err(), "stale target");
        f.flip(&item()).unwrap();
        assert_eq!(item().enabled, Some(true));
        assert_eq!(std::fs::read(file).unwrap(), b"sample");
    }

    #[test]
    fn shortcut_replacement_with_identical_size_and_times_does_not_get_enabled() {
        let f = Fixture::new("replaced-link");
        let file = f.folder.join("Report.lnk");
        std::fs::write(&file, b"alpha").unwrap();
        let item = || entries(&f.root, Some(&f.folder), true).pop().unwrap();
        f.flip(&item()).unwrap();
        let selected = item();
        let time = file.metadata().unwrap().modified().unwrap();
        let key = f
            .root
            .open_subkey(format!(r"{APPROVAL}\StartupFolder"))
            .unwrap();
        let previous = key.get_raw_value("Report.lnk").unwrap();
        std::fs::write(&file, b"bravo").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(time)
            .unwrap();
        assert!(f.flip(&selected).is_err());
        assert_eq!(
            key.get_raw_value("Report.lnk").unwrap().bytes,
            previous.bytes
        );
    }

    #[test]
    fn unsupported_or_malformed_run_values_are_read_only() {
        let f = Fixture::new("bad-command");
        let run = f.root.create_subkey(RUN).unwrap().0;
        for (vtype, bytes) in [
            (REG_DWORD, vec![4, 0, 0, 0]),
            (REG_SZ, vec![0, 0]),
            (REG_EXPAND_SZ, vec![65, 0, 0]),
            (REG_SZ, vec![65, 0, 0, 0, 66, 0, 0, 0]),
        ] {
            run.set_raw_value("Bad", &RegValue { vtype, bytes })
                .unwrap();
            let item = entries(&f.root, None, true).pop().unwrap();
            assert_eq!(item.enabled, None);
            assert!(f.flip(&item).is_err());
            assert!(f.root.open_subkey(APPROVAL).is_err());
        }
    }

    #[test]
    fn separate_run_views_preserve_original_command_and_flag_family() {
        let f = Fixture::new("run");
        for key in [RUN, WOW] {
            f.root
                .create_subkey(key)
                .unwrap()
                .0
                .set_value("Example", &"demo.exe -x")
                .unwrap();
        }
        let approval = f
            .root
            .create_subkey(format!(r"{APPROVAL}\Run32"))
            .unwrap()
            .0;
        let mut bytes = vec![0; 12];
        bytes[0] = 6;
        approval
            .set_raw_value(
                "Example",
                &RegValue {
                    vtype: REG_BINARY,
                    bytes,
                },
            )
            .unwrap();
        let item = || {
            entries(&f.root, None, false)
                .into_iter()
                .find(|e| e.source == "Run32")
                .unwrap()
        };
        f.flip(&item()).unwrap();
        assert_eq!(approval.get_raw_value("Example").unwrap().bytes[0], 7);
        assert!(
            entries(&f.root, None, false)
                .iter()
                .any(|e| e.source == "Run" && e.enabled == Some(true))
        );
        f.flip(&item()).unwrap();
        assert_eq!(
            approval.get_raw_value("Example").unwrap().bytes,
            [6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            f.root
                .open_subkey(WOW)
                .unwrap()
                .get_value::<String, _>("Example")
                .unwrap(),
            "demo.exe -x"
        );
    }

    #[test]
    fn replaced_commands_and_unrecognized_approvals_are_not_modified() {
        let f = Fixture::new("stale");
        let run = f.root.create_subkey(RUN).unwrap().0;
        run.set_value("Demo", &"original").unwrap();
        let item = || entries(&f.root, None, true).pop().unwrap();
        let before = item();
        run.set_value("Demo", &"replacement").unwrap();
        assert!(f.flip(&before).is_err());
        let approved = f.root.create_subkey(format!(r"{APPROVAL}\Run")).unwrap().0;
        assert!(approved.get_raw_value("Demo").is_err());
        approved.set_value("Demo", &123u32).unwrap();
        assert!(f.flip(&item()).is_err());
        assert_eq!(approved.get_value::<u32, _>("Demo").unwrap(), 123);
    }
}

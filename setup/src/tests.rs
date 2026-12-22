use super::*;
use std::fs;
use winreg::enums::{HKEY_CURRENT_USER, REG_DWORD};

struct Sandbox {
    key: RegKey,
    name: String,
    dir: std::path::PathBuf,
}

impl Sandbox {
    fn new(test: &str) -> Self {
        let id = format!("Dispecher-{}-{test}", std::process::id());
        let dir = std::env::temp_dir().join(&id);
        fs::create_dir(&dir).unwrap();
        let name = format!(r"Software\{id}");
        let (key, disposition) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(&name)
            .unwrap();
        assert_eq!(disposition, REG_CREATED_NEW_KEY);
        Self { key, name, dir }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&self.name);
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn install_only_writes_files_and_preserves_every_task_manager_choice() {
    let s = Sandbox::new("files-only");
    let (base, _) = s.key.create_subkey(BASE).unwrap();
    let dir = s.dir.join("Dispecher");
    dispatch("install", &s.key, &dir, true).unwrap();
    let app = dir.join("dispecher.exe");
    assert!(fs::read(&app).unwrap() == FILES[0].1);
    assert!(fs::read(dir.join("localization.json")).unwrap() == FILES[1].1);
    assert!(
        optional(base.open_subkey("taskmgr.exe")).unwrap().is_none(),
        "install must leave Windows Task Manager selected"
    );

    let (task, _) = base.create_subkey("taskmgr.exe").unwrap();
    for selected in [
        format!("\"{}\"", app.display()),
        "another task viewer".to_owned(),
    ] {
        task.set_value("Debugger", &selected).unwrap();
        dispatch("install", &s.key, &dir, true).unwrap();
        assert_eq!(task.get_value::<String, _>("Debugger").unwrap(), selected);
    }
}

#[test]
fn replace_is_explicit_and_restore_keeps_the_standalone_app() {
    let s = Sandbox::new("choice");
    let (base, _) = s.key.create_subkey(BASE).unwrap();
    let dir = s.dir.join("Dispecher");
    let app = dir.join("dispecher.exe");
    let expected = format!("\"{}\"", app.display());
    // First replace from scratch, then replace after a standalone installation.
    for _ in 0..2 {
        dispatch("replace", &s.key, &dir, true).unwrap();
        let task = base
            .open_subkey("taskmgr.exe")
            .expect("replace must select Dispecher");
        assert_eq!(task.get_value::<String, _>("Debugger").unwrap(), expected);
        dispatch("restore", &s.key, &dir, true).unwrap();
        assert!(optional(task.get_raw_value("Debugger")).unwrap().is_none());
        assert!(app.is_file() && dir.join("localization.json").is_file());
        dispatch("install", &s.key, &dir, true).unwrap();
        assert!(optional(task.get_raw_value("Debugger")).unwrap().is_none());
    }
}

#[test]
fn replace_twice_then_restore_even_if_files_are_missing() {
    let s = Sandbox::new("roundtrip");
    let dir = s.dir.join("Program Files").join("Dispecher");
    fs::create_dir(dir.parent().unwrap()).unwrap();
    replace(&s.key, &dir).unwrap();
    let app = dir.join("dispecher.exe");
    assert!(app.is_file(), "installer must write the embedded app");
    assert!(fs::read(&app).unwrap() == FILES[0].1);
    assert!(fs::read(dir.join("localization.json")).unwrap() == FILES[1].1);
    let task = s.key.open_subkey("taskmgr.exe").unwrap();
    let expected = format!("\"{}\"", app.display());
    assert_eq!(task.get_value::<String, _>("Debugger").unwrap(), expected);
    replace(&s.key, &dir).unwrap();
    assert_eq!(task.get_value::<String, _>("Debugger").unwrap(), expected);
    let (writable, _) = s.key.create_subkey("taskmgr.exe").unwrap();
    writable.set_value("unrelated", &42u32).unwrap();
    fs::remove_file(app).unwrap();
    restore(&s.key, &dir).unwrap();
    assert!(task.get_raw_value("Debugger").is_err());
    assert_eq!(task.get_value::<u32, _>("unrelated").unwrap(), 42);
    assert!(dir.join("localization.json").is_file());
    restore(&s.key, &dir).unwrap();
}

#[test]
fn leaves_other_tools_and_filtered_settings_alone() {
    let s = Sandbox::new("conflict");
    let dir = s.dir.join("Dispecher");
    let (task, _) = s.key.create_subkey("taskmgr.exe").unwrap();
    task.set_value("Debugger", &"another task viewer").unwrap();
    assert!(
        replace(&s.key, &dir).is_err(),
        "must refuse another replacement"
    );
    assert!(restore(&s.key, &dir).is_err());
    assert_eq!(
        task.get_value::<String, _>("Debugger").unwrap(),
        "another task viewer"
    );
    task.set_value("Debugger", &0u32).unwrap();
    assert!(restore(&s.key, &dir).is_err());
    assert_eq!(task.get_raw_value("Debugger").unwrap().vtype, REG_DWORD);
    task.delete_value("Debugger").unwrap();
    task.set_value("UseFilter", &1u32).unwrap();
    assert!(replace(&s.key, &dir).is_err());
    task.delete_value("UseFilter").unwrap();
    task.create_subkey("another filter").unwrap();
    assert!(replace(&s.key, &dir).is_err());
    assert!(!dir.exists());
    assert!(task.get_raw_value("Debugger").is_err());
}

#[test]
fn changes_during_install_survive_a_failed_activation() {
    let s = Sandbox::new("edited");
    let dir = s.dir.join("Dispecher");
    let json = dir.join("localization.json");
    let result = deploy(&dir, || {
        // Simulate an editor saving between the file write and activation.
        assert!(fs::read(&json).unwrap() == FILES[1].1);
        fs::write(&json, "my translations").unwrap();
        activate(&s.key, &dir)
    });
    assert!(result.is_err());
    assert!(s.key.open_subkey("taskmgr.exe").is_err());
    assert_eq!(
        fs::read_to_string(json).expect("must keep the edited file"),
        "my translations"
    );
}

#[test]
fn existing_files_are_never_overwritten_or_partially_activated() {
    let s = Sandbox::new("translations");
    let dir = s.dir.join("Dispecher");
    fs::create_dir(&dir).unwrap();
    let json = dir.join("localization.json");
    fs::write(&json, "my translations").unwrap();
    assert!(dispatch("install", &s.key, &dir, true).is_err());
    assert_eq!(fs::read_to_string(&json).unwrap(), "my translations");
    assert!(!dir.join("dispecher.exe").exists());
    assert!(
        replace(&s.key, &dir).is_err(),
        "must preserve existing translations"
    );
    assert_eq!(fs::read_to_string(&json).unwrap(), "my translations");
    assert!(!dir.join("dispecher.exe").exists());
    fs::write(&json, FILES[1].1).unwrap();
    fs::write(dir.join("dispecher.exe"), "different program").unwrap();
    assert!(replace(&s.key, &dir).is_err());
    fs::write(dir.join("dispecher.exe"), FILES[0].1).unwrap();
    let mut edited = FILES[1].1.to_vec();
    edited[0] ^= 1;
    fs::write(&json, &edited).unwrap();
    assert!(
        replace(&s.key, &dir).is_err(),
        "must compare dictionary bytes even at the same size"
    );
    assert!(fs::read(&json).unwrap() == edited);
    assert!(s.key.open_subkey("taskmgr.exe").is_err());
    fs::write(&json, FILES[1].1).unwrap();
    let extra = dir.join("extra.dll");
    fs::write(&extra, "unrelated").unwrap();
    assert!(
        replace(&s.key, &dir).is_err(),
        "must reject unexpected files"
    );
    assert_eq!(fs::read_to_string(&extra).unwrap(), "unrelated");
    assert!(s.key.open_subkey("taskmgr.exe").is_err());
    fs::remove_file(extra).unwrap();
    replace(&s.key, &dir).unwrap();
    assert!(s.key.open_subkey("taskmgr.exe").is_ok());
}

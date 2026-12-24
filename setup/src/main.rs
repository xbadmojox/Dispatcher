//! Installer for the fixed, embedded Dispatcher release. No external payload or path arguments.
use std::{
    env, fs, io,
    io::Write,
    os::windows::{
        ffi::OsStrExt,
        fs::MetadataExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    process::ExitCode,
};
use windows_sys::{
    Win32::{
        Foundation::WAIT_OBJECT_0,
        System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::w,
};
use winreg::{RegKey, enums::*, types::ToRegValue};

#[path = "../../src/metrics/location.rs"]
mod location;
mod recorder;
#[cfg(test)]
mod tests;
#[cfg(test)]
use recorder::{data_folder, own_service};

const FILES: [(&str, &[u8]); 2] = [
    ("dispecher.exe", include_bytes!(env!("DISPECHER_PAYLOAD"))),
    (
        "localization.json",
        include_bytes!("../../localization.json"),
    ),
];
const BASE: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
const TASK: &str = "taskmgr.exe";
const APP_DIR: &str = r"C:\Program Files\Dispecher";
const CONFLICT: &str = "Обнаружена другая настройка диспетчера. Она оставлена без изменений.";
const CHANGED: &str =
    "Папка установки содержит другие файлы. Сохраните переводы и проверьте версию вручную.";

#[derive(PartialEq)]
enum State {
    Standard,
    Installed,
    Other,
}

fn optional<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn command(dir: &Path) -> String {
    format!("\"{}\"", dir.join("dispecher.exe").display())
}

fn state(task: &RegKey, dir: &Path) -> io::Result<State> {
    if task.query_info()?.sub_keys > 0 || optional(task.get_raw_value("UseFilter"))?.is_some() {
        return Ok(State::Other);
    }
    match optional(task.get_raw_value("Debugger"))? {
        None => Ok(State::Standard),
        Some(value) if value == command(dir).to_reg_value() => Ok(State::Installed),
        _ => Ok(State::Other),
    }
}

fn inspect(base: &RegKey, dir: &Path) -> io::Result<State> {
    match optional(base.open_subkey(TASK))? {
        Some(task) => state(&task, dir),
        None => Ok(State::Standard),
    }
}

fn check_path(path: &Path, directory: bool) -> io::Result<()> {
    let meta = path.symlink_metadata()?;
    // Reject junctions and other reparse points, even when the file bytes match.
    if meta.file_attributes() & 0x400 != 0 || meta.is_dir() != directory {
        return Err(io::Error::other(CHANGED));
    }
    Ok(())
}

fn verify_files(dir: &Path) -> io::Result<()> {
    check_path(dir.parent().unwrap(), true)?;
    check_path(dir, true)?;
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        if !FILES.iter().any(|(known, _)| name == *known) {
            return Err(io::Error::other(CHANGED));
        }
    }
    for (name, data) in FILES {
        let path = dir.join(name);
        check_path(&path, false)?;
        if path.metadata()?.len() != data.len() as u64 || fs::read(&path)? != data {
            return Err(io::Error::other(CHANGED));
        }
    }
    Ok(())
}

fn replace(base: &RegKey, dir: &Path) -> io::Result<()> {
    match inspect(base, dir)? {
        State::Other => return Err(io::Error::other(CONFLICT)),
        State::Installed => return verify_files(dir),
        State::Standard => {}
    }
    deploy(dir, || activate(base, dir))
}

fn activate(base: &RegKey, dir: &Path) -> io::Result<()> {
    verify_files(dir)?;
    // Only activate after both files are in place and the key has been rechecked.
    let (task, _) = base.create_subkey_with_flags(TASK, KEY_READ | KEY_SET_VALUE)?;
    match state(&task, dir)? {
        State::Standard => task.set_value("Debugger", &command(dir)),
        State::Installed => Ok(()),
        State::Other => Err(io::Error::other(CONFLICT)),
    }
}

fn deploy(dir: &Path, activate: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    check_path(dir.parent().unwrap(), true)?;
    // Never delete files on failure. Another writer may already have changed them.
    if optional(dir.symlink_metadata())?.is_none() {
        fs::create_dir(dir)?;
        for (name, data) in FILES {
            let mut file = fs::File::create_new(dir.join(name))?;
            file.write_all(data)?;
            file.sync_all()?;
        }
    }
    activate()
}

fn restore(base: &RegKey, dir: &Path) -> io::Result<()> {
    let Some(task) = optional(base.open_subkey_with_flags(TASK, KEY_READ | KEY_SET_VALUE))? else {
        return Ok(());
    };
    match state(&task, dir)? {
        State::Installed => task.delete_value("Debugger"),
        State::Standard => Ok(()),
        State::Other => Err(io::Error::other(CONFLICT)),
    }
}

// Request elevation only for an explicit, necessary change. Pass only a known verb.
fn elevated(verb: &str) -> io::Result<()> {
    let exe: Vec<_> = env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: exe.as_ptr(),
        lpParameters: match verb {
            "install" => w!("install"),
            "replace" => w!("replace"),
            "restore" => w!("restore"),
            "remove-service" => w!("remove-service"),
            _ => unreachable!(),
        },
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            return Err(io::Error::last_os_error());
        }
        let child = OwnedHandle::from_raw_handle(info.hProcess);
        let mut status = 0;
        if WaitForSingleObject(child.as_raw_handle(), INFINITE) != WAIT_OBJECT_0
            || GetExitCodeProcess(child.as_raw_handle(), &mut status) == 0
        {
            return Err(io::Error::last_os_error());
        }
        if status != 0 {
            return Err(io::Error::other(
                "Установка или возврат не выполнены. Запустите команду в терминале администратора, чтобы увидеть причину.",
            ));
        }
    }
    Ok(())
}

fn run(verb: &str) -> io::Result<()> {
    let dir = Path::new(APP_DIR);
    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    if matches!(verb, "install" | "replace") {
        let programs: String = machine
            .open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion")?
            .get_value("ProgramFilesDir")?;
        if !programs.eq_ignore_ascii_case(r"C:\Program Files") {
            return Err(io::Error::other(
                "Требуется стандартное расположение C:\\Program Files.",
            ));
        }
    }
    with_service(
        verb,
        &machine,
        dir,
        unsafe { IsUserAnAdmin() != 0 },
        recorder::manage,
    )
}

fn with_service(
    verb: &str,
    machine: &RegKey,
    dir: &Path,
    admin: bool,
    service: impl FnOnce(&str) -> io::Result<()>,
) -> io::Result<()> {
    if verb == "remove-service" {
        return if admin { service(verb) } else { elevated(verb) };
    }
    if matches!(verb, "install" | "replace") {
        if verb == "replace" {
            let base = machine.open_subkey_with_flags(BASE, KEY_READ | KEY_WOW64_64KEY)?;
            if inspect(&base, dir)? == State::Other {
                return Err(io::Error::other(CONFLICT));
            }
        }
        if optional(dir.symlink_metadata())?.is_some() {
            verify_files(dir)?;
        }
        if !admin {
            println!(
                "Для установки программы и службы журнала нагрузки подтвердите запрос Windows."
            );
            if verb == "replace" {
                println!("Dispatcher заменит диспетчер задач Windows для всех пользователей.")
            }
            elevated(verb)?;
            verify_files(dir)?;
            println!("Установлен Dispatcher {}.", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        deploy(dir, || verify_files(dir))?;
        service(verb)?;
        if verb == "install" {
            println!(
                "Установлен Dispatcher {}. Выбор диспетчера задач не изменён.",
                env!("CARGO_PKG_VERSION")
            );
            println!(
                "Для запуска откройте {}",
                dir.join("dispecher.exe").display()
            );
            return Ok(());
        }
    } else if verb == "status" {
        service(verb)?;
    }

    let base = machine.open_subkey_with_flags(BASE, KEY_READ | KEY_WOW64_64KEY)?;
    let current = inspect(&base, dir)?;
    if verb == "status" {
        match current {
            State::Standard => println!("Выбран диспетчер задач Windows."),
            State::Installed => {
                println!("Выбран Dispatcher. Путь {}.", dir.display());
                verify_files(dir)?;
                println!("Файлы соответствуют версии {}.", env!("CARGO_PKG_VERSION"));
            }
            State::Other => println!("{CONFLICT}"),
        }
        return Ok(());
    }
    if current == State::Other {
        return Err(io::Error::other(CONFLICT));
    }
    let replacing = match verb {
        "replace" => true,
        "restore" => false,
        _ => return Err(io::Error::other("Неизвестная команда.")),
    };
    if replacing != (current == State::Installed) {
        if !admin {
            println!("Для всех пользователей вернётся диспетчер задач Windows.");
            elevated(verb)?;
        } else if replacing {
            let writable = machine
                .open_subkey_with_flags(BASE, KEY_READ | KEY_CREATE_SUB_KEY | KEY_WOW64_64KEY)?;
            replace(&writable, dir)?;
        } else {
            restore(&base, dir)?;
        }
    }
    let expected = if replacing {
        State::Installed
    } else {
        State::Standard
    };
    if inspect(&base, dir)? != expected {
        return Err(io::Error::other(CONFLICT));
    }
    if replacing {
        verify_files(dir)?;
        println!(
            "Выбран Dispatcher {}. Нажмите Ctrl+Shift+Esc.",
            env!("CARGO_PKG_VERSION")
        );
    } else {
        println!("Выбран диспетчер задач Windows. Файлы Dispatcher сохранены.");
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [verb]
            if matches!(
                verb.to_str(),
                Some("install" | "replace" | "restore" | "status" | "remove-service")
            ) =>
        {
            if let Err(error) = run(verb.to_str().unwrap()) {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
        _ => {
            println!(
                "Dispatcher Setup {}\n\
                 Dispatcher-Setup.exe install   Установить Dispatcher и службу журнала без замены диспетчера задач\n\
                 Dispatcher-Setup.exe replace   Установить службу журнала и выбрать Dispatcher вместо диспетчера Windows для всех пользователей\n\
                 Dispatcher-Setup.exe restore   Вернуть диспетчер Windows, сохранив Dispatcher\n\
                 Dispatcher-Setup.exe remove-service   Удалить службу, сохранив журнал\n\
                 Dispatcher-Setup.exe status    Проверить службу и выбор диспетчера",
                env!("CARGO_PKG_VERSION")
            );
            if !args.is_empty() {
                return ExitCode::from(2);
            }
        }
    }
    ExitCode::SUCCESS
}

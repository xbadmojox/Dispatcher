use super::*;
use location::{ARG, FILE, KEY, NAME};
use std::{
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_service::{service::*, service_manager::*};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::{Authorization::*, *},
    Storage::FileSystem::CreateDirectoryW,
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

fn installing_user() -> io::Result<String> {
    // TOKEN_USER is followed by the SID in the same aligned buffer.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let token = OwnedHandle::from_raw_handle(token);
        let mut buf = [0usize; 64];
        let mut len = 0;
        if GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as u32,
            &mut len,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let sid = (*(buf.as_ptr().cast::<TOKEN_USER>())).User.Sid;
        let mut value = null_mut();
        if ConvertSidToStringSidW(sid, &mut value) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut n = 0;
        while *value.add(n) != 0 {
            n += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(value, n));
        LocalFree(value.cast());
        Ok(text)
    }
}

pub(super) fn data_folder(path: &Path, key: &RegKey) -> io::Result<()> {
    check_path(path.parent().unwrap(), true)?;
    if optional(path.symlink_metadata())?.is_some() {
        location::hold(path, key, false).map_err(|_| {
            io::Error::other(
                "Не удалось подтвердить папку журнала. Проверьте каталог Dispecher в ProgramData.",
            )
        })?;
        return Ok(());
    }
    // Set permissions atomically on creation. Do not repair or adopt a pre-existing directory.
    let sddl: Vec<_> = format!(
        "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;GRGX;;;{})",
        installing_user()?
    )
    .encode_utf16()
    .chain([0])
    .collect();
    let dir: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut sd = null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            null_mut(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let attrs = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd,
            bInheritHandle: 0,
        };
        let result = CreateDirectoryW(dir.as_ptr(), &attrs);
        let error = io::Error::last_os_error();
        LocalFree(sd);
        if result == 0 {
            return Err(error);
        }
    }
    location::hold(path, key, true)?;
    Ok(())
}

pub(super) use location::matching as own_service;
fn wait(s: &Service, pending: ServiceState) -> io::Result<ServiceState> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let state = s.query_status().map_err(io::Error::other)?.current_state;
        if state != pending {
            return Ok(state);
        }
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

pub(super) fn manage(verb: &str) -> io::Result<()> {
    let installing = matches!(verb, "install" | "replace");
    let mut rights = ServiceManagerAccess::CONNECT;
    if installing {
        rights |= ServiceManagerAccess::CREATE_SERVICE;
    }
    let manager = ServiceManager::local_computer(None::<&str>, rights).map_err(io::Error::other)?;
    let access = ServiceAccess::QUERY_CONFIG
        | ServiceAccess::QUERY_STATUS
        | match verb {
            "remove-service" => ServiceAccess::STOP | ServiceAccess::DELETE,
            "status" => ServiceAccess::empty(),
            _ => ServiceAccess::START,
        };
    let existing = match manager.open_service(NAME, access) {
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => None,
        result => {
            let service = result.map_err(io::Error::other)?;
            let config = service.query_config().map_err(io::Error::other)?;
            if !own_service(
                &config.executable_path,
                config.account_name.as_deref(),
                config.service_type,
            ) {
                return Err(io::Error::other(
                    "Имя DispecherMetrics занято другой службой.",
                ));
            }
            Some((service, config.start_type))
        }
    };
    if !installing {
        let Some((service, _)) = existing else {
            println!("Служба журнала не установлена.");
            return Ok(());
        };
        let state = service
            .query_status()
            .map_err(io::Error::other)?
            .current_state;
        if verb == "status" {
            println!("{NAME} — {state:?}");
            return Ok(());
        }
        if verb != "remove-service" {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if state != ServiceState::Stopped && state != ServiceState::StopPending {
            service.stop().map_err(io::Error::other)?;
        }
        if wait(&service, ServiceState::StopPending)? != ServiceState::Stopped {
            return Err(io::Error::other("Не удалось остановить службу."));
        }
        service.delete().map_err(io::Error::other)?;
        println!("Служба удалена. История сохранена.");
        return Ok(());
    }
    let (key, _) = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(KEY)?;
    data_folder(Path::new(FILE).parent().unwrap(), &key)?;
    if optional(key.get_raw_value("Days"))?.is_none() {
        key.set_value("Days", &1u32)?;
    }
    let service = match existing {
        Some((_, mode)) if mode != ServiceStartType::AutoStart => {
            println!("Сохранён выбранный вручную тип запуска службы.");
            return Ok(());
        }
        Some((s, _)) => s,
        None => manager
            .create_service(
                &ServiceInfo {
                    name: NAME.into(),
                    display_name: "Dispatcher Metrics".into(),
                    service_type: ServiceType::OWN_PROCESS,
                    start_type: ServiceStartType::AutoStart,
                    error_control: ServiceErrorControl::Normal,
                    executable_path: Path::new(APP_DIR).join("dispecher.exe"),
                    launch_arguments: vec![ARG.into()],
                    dependencies: vec![],
                    account_name: None,
                    account_password: None,
                },
                access,
            )
            .map_err(io::Error::other)?,
    };
    if wait(&service, ServiceState::StopPending)? == ServiceState::Stopped {
        service.start::<&str>(&[]).map_err(io::Error::other)?;
    }
    if wait(&service, ServiceState::StartPending)? != ServiceState::Running
        || key.get_value::<u32, _>("Failed")? != 0
    {
        return Err(io::Error::other("Служба не смогла начать запись журнала."));
    }
    println!("Служба DispecherMetrics запущена.");
    Ok(())
}

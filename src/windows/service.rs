use super::wide;
use crate::{
    control::{Command, Config, Failure, Mode, fingerprint, stale},
    monitor::{Service, ServiceState},
};
use std::{
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::System::Services::*;
use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

pub(super) fn state(code: u32) -> ServiceState {
    match code {
        SERVICE_RUNNING => ServiceState::Running,
        SERVICE_STOPPED => ServiceState::Stopped,
        SERVICE_PAUSED => ServiceState::Paused,
        SERVICE_START_PENDING => ServiceState::Starting,
        SERVICE_STOP_PENDING => ServiceState::Stopping,
        _ => ServiceState::Transition,
    }
}

fn mode(raw: u32) -> Option<Mode> {
    match raw {
        SERVICE_AUTO_START => Some(Mode::Auto),
        SERVICE_DEMAND_START => Some(Mode::Manual),
        SERVICE_DISABLED => Some(Mode::Disabled),
        _ => None,
    }
}

// Read the summary locally instead of making hundreds of SCM RPCs on each refresh.
// Changes always use the SCM and are validated again through the open service handle.
pub(super) fn config(name: &str, status: &SERVICE_STATUS_PROCESS) -> Config {
    let Ok(key) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(format!(r"SYSTEM\CurrentControlSet\Services\{name}"))
    else {
        return Config::default();
    };
    let number = |field: &str| key.get_value::<u32, _>(field);
    let image = key.get_raw_value("ImagePath").ok().map(|v| v.bytes);
    Config {
        mode: number("Start").ok().and_then(mode),
        protected: image.is_none()
            || status.dwServiceType & SERVICE_WIN32 == 0
            || number("ErrorControl").unwrap_or(SERVICE_ERROR_SEVERE) >= SERVICE_ERROR_SEVERE
            || number("LaunchProtected").unwrap_or(0) != 0,
        image: fingerprint(&image),
        stoppable: status.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0,
    }
}

struct Handle(SC_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}

impl Handle {
    fn new(raw: SC_HANDLE) -> io::Result<Self> {
        if raw.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
    fn status(&self) -> io::Result<SERVICE_STATUS_PROCESS> {
        let mut status = SERVICE_STATUS_PROCESS::default();
        let mut needed = 0;
        if unsafe {
            QueryServiceStatusEx(
                self.0,
                SC_STATUS_PROCESS_INFO,
                (&raw mut status).cast(),
                size_of_val(&status) as u32,
                &mut needed,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(status)
    }

    fn checked_mode(&self) -> io::Result<Mode> {
        // The API documents 8 KiB as the maximum QUERY_SERVICE_CONFIG buffer.
        let mut buffer = [0usize; 8192 / size_of::<usize>()];
        let ptr = buffer.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
        let mut needed = 0;
        let mut protection = SERVICE_LAUNCH_PROTECTED_INFO::default();
        unsafe {
            if QueryServiceConfigW(self.0, ptr, 8192, &mut needed) == 0
                || QueryServiceConfig2W(
                    self.0,
                    SERVICE_CONFIG_LAUNCH_PROTECTED,
                    (&raw mut protection).cast(),
                    size_of_val(&protection) as u32,
                    &mut needed,
                ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            if (*ptr).dwServiceType & SERVICE_WIN32 == 0
                || (*ptr).dwErrorControl >= SERVICE_ERROR_SEVERE
                || protection.dwLaunchProtected != SERVICE_LAUNCH_PROTECTED_NONE
            {
                return Err(stale());
            }
            mode((*ptr).dwStartType).ok_or_else(stale)
        }
    }
}

pub(crate) fn apply(s: &Service, cmd: Command) -> Result<(), Failure> {
    if !s.allows(cmd) {
        return Err(Failure::Changed);
    }
    let right = match cmd {
        Command::Start => SERVICE_START,
        Command::Stop => SERVICE_STOP,
        Command::Configure(_) => SERVICE_CHANGE_CONFIG,
    };
    let scm = Handle::new(unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT) })?;
    let handle = Handle::new(unsafe {
        OpenServiceW(
            scm.0,
            wide(&s.name).as_ptr(),
            right | SERVICE_QUERY_STATUS | SERVICE_QUERY_CONFIG,
        )
    })
    .map_err(Failure::opening)?;
    let status = handle.status()?;
    if status.dwProcessId != s.pid
        || state(status.dwCurrentState) != s.state
        || config(&s.name, &status) != s.config
        || Some(handle.checked_mode()?) != s.config.mode
    {
        return Err(Failure::Changed);
    }
    // Never edit ImagePath, dependencies, service credentials or delayed-start policy.
    let ok = unsafe {
        match cmd {
            Command::Configure(new) => {
                let start = match new {
                    Mode::Auto => SERVICE_AUTO_START,
                    Mode::Manual => SERVICE_DEMAND_START,
                    Mode::Disabled => SERVICE_DISABLED,
                };
                ChangeServiceConfigW(
                    handle.0,
                    SERVICE_NO_CHANGE,
                    start,
                    SERVICE_NO_CHANGE,
                    null(),
                    null(),
                    null_mut(),
                    null(),
                    null(),
                    null(),
                    null(),
                )
            }
            Command::Stop => ControlService(
                handle.0,
                SERVICE_CONTROL_STOP,
                &mut SERVICE_STATUS::default(),
            ),
            Command::Start => StartServiceW(handle.0, 0, null()),
        }
    };
    if ok == 0 {
        return Err(io::Error::last_os_error().into());
    }
    if let Command::Configure(new) = cmd {
        return if handle.checked_mode()? == new {
            Ok(())
        } else {
            Err(Failure::Changed)
        };
    }
    let desired = if cmd == Command::Start {
        SERVICE_RUNNING
    } else {
        SERVICE_STOPPED
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let now = handle.status()?;
        if now.dwCurrentState == desired {
            return Ok(());
        }
        if cmd == Command::Start && now.dwCurrentState == SERVICE_STOPPED {
            return Err(io::Error::from_raw_os_error(now.dwWin32ExitCode.max(1) as i32).into());
        }
        if Instant::now() >= deadline {
            return Err(Failure::Pending);
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

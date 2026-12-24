//! Actions describe one immutable, user-selected snapshot. Recheck it before any write.
use crate::monitor::{Service, ServiceState, Startup};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Auto,
    Manual,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    Start,
    Stop,
    Configure(Mode),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Config {
    pub mode: Option<Mode>,
    pub stoppable: bool,
    pub protected: bool,
    pub image: u64,
}

pub fn fingerprint(value: &impl Hash) -> u64 {
    let mut hash = DefaultHasher::new();
    value.hash(&mut hash);
    hash.finish()
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    Login(Startup),
    Service(Service, Command),
}

fn allowed(s: &Service, mode: Option<Mode>, stoppable: bool, cmd: Command) -> bool {
    use ServiceState::*;
    let Some(mode) = mode else { return false };
    if s.config.protected
        || !matches!(s.state, Running | Stopped | Paused)
        || matches!(
            s.name.to_ascii_lowercase().as_str(),
            "rpcss"
                | "rpceptmapper"
                | "dcomlaunch"
                | "lsm"
                | "plugplay"
                | "power"
                | "profsvc"
                | "samss"
                | "brokerinfrastructure"
                | "systemeventsbroker"
                | "eventlog"
                | "schedule"
                | "gpsvc"
                | "usermanager"
                | "winmgmt"
                | "appinfo"
                | "bfe"
                | "mpssvc"
                | "securityhealthservice"
                | "windefend"
                | "wscsvc"
                | "wdnissvc"
                | "sense"
                | "cryptsvc"
                | "keyiso"
        )
    {
        return false;
    }
    match cmd {
        Command::Start => s.state == Stopped && mode != Mode::Disabled,
        Command::Stop => matches!(s.state, Running | Paused) && stoppable,
        Command::Configure(new) => mode != new,
    }
}

impl Service {
    pub fn allows(&self, command: Command) -> bool {
        allowed(self, self.config.mode, self.config.stoppable, command)
    }
    pub fn commands(&self) -> [Command; 4] {
        [
            if self.state == ServiceState::Stopped {
                Command::Start
            } else {
                Command::Stop
            },
            Command::Configure(Mode::Auto),
            Command::Configure(Mode::Manual),
            Command::Configure(Mode::Disabled),
        ]
    }
}

pub fn stale() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

impl Change {
    pub fn available(&self) -> bool {
        match self {
            Self::Login(item) => item.enabled.is_some(),
            Self::Service(s, cmd) => s.allows(*cmd),
        }
    }

    fn perform(&self) -> Result<(), Failure> {
        match self {
            Self::Login(item) => crate::startup::apply(item),
            Self::Service(s, cmd) if s.allows(*cmd) => crate::windows::service::apply(s, *cmd),
            _ => Err(Failure::Changed),
        }
    }
}

// The snapshot identifier is only for matching across copies of this executable.
// It never grants access. Windows enforces the ACLs and handles elevation via runas.
fn resolve(token: u64, choices: impl Iterator<Item = Change>) -> io::Result<Change> {
    let mut matches = choices.filter(|change| {
        !matches!(change,Change::Login(item) if item.personal)
            && change.available()
            && fingerprint(change) == token
    });
    let change = matches.next().ok_or_else(stale)?;
    if matches.next().is_some() {
        return Err(stale());
    }
    Ok(change)
}

const HELPER: &str = "--apply-selection";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    NeedAdmin,
    Changed,
    Cancelled,
    Pending,
    Windows(i32),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        match (e.raw_os_error(), e.kind()) {
            (Some(code), _) => Self::Windows(code),
            (None, io::ErrorKind::InvalidData) => Self::Changed,
            (None, io::ErrorKind::TimedOut) => Self::Pending,
            _ => Self::Windows(1),
        }
    }
}

impl Failure {
    // Only a denial while acquiring the write handle can lead to UAC.
    // Once a command has been sent even ERROR_ACCESS_DENIED is a final result.
    pub fn opening(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::PermissionDenied {
            Self::NeedAdmin
        } else {
            e.into()
        }
    }

    fn exit_code(self) -> i32 {
        match self {
            Self::NeedAdmin => 5,
            Self::Changed => -1,
            Self::Pending => -2,
            Self::Cancelled => -3,
            Self::Windows(code) => code.max(1),
        }
    }
    fn from_exit(code: i32) -> Self {
        match code {
            -1 => Self::Changed,
            -2 => Self::Pending,
            -3 => Self::Cancelled,
            other => Self::Windows(other),
        }
    }
}

fn helper_request(token: u64) -> Result<(), Failure> {
    let login = crate::startup::list_scope(false)
        .into_iter()
        .map(Change::Login);
    let services = crate::windows::services()
        .into_iter()
        .flat_map(|s| s.commands().map(|cmd| Change::Service(s.clone(), cmd)));
    resolve(token, login.chain(services))?.perform()
}

pub fn run_helper() {
    let mut args = std::env::args_os().skip(1);
    let Some(verb) = args.next() else { return };
    if verb != HELPER && verb != crate::metrics::CHANGE {
        return;
    }
    let token = args.next().and_then(|a| a.to_str()?.parse::<u64>().ok());
    let Some(token) = token.filter(|_| args.next().is_none()) else {
        std::process::exit(Failure::Changed.exit_code())
    };
    let result = if verb == HELPER {
        helper_request(token)
    } else {
        crate::metrics::apply(token).map_err(Failure::from)
    };
    let code = match result {
        Ok(()) => 0,
        Err(e) => e.exit_code(),
    };
    std::process::exit(code);
}

impl Change {
    pub fn execute(&self) -> Result<(), crate::language::Problem> {
        use crate::language::Problem;
        let result = match self.perform() {
            Err(Failure::NeedAdmin)
                if !matches!(self,Change::Login(item) if item.personal)
                    && unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() } == 0 =>
            {
                elevate(HELPER, fingerprint(self))
            }
            result => result,
        };
        result.map_err(Problem::Control)
    }
}

pub(crate) fn elevate(helper: &'static str, token: u64) -> Result<(), Failure> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::{
        Win32::{
            Foundation::WAIT_OBJECT_0,
            System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
            UI::{Shell::*, WindowsAndMessaging::SW_SHOWNORMAL},
        },
        core::w,
    };
    let exe = crate::windows::wide(std::env::current_exe()?);
    // No target-controlled strings, paths or shell commands are passed to the elevated copy.
    let params = crate::windows::wide(format!("{helper} {token}"));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: exe.as_ptr(),
        lpParameters: params.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            let error = io::Error::last_os_error();
            return Err(if error.raw_os_error() == Some(1223) {
                Failure::Cancelled
            } else {
                error.into()
            });
        }
        let child = OwnedHandle::from_raw_handle(info.hProcess);
        let mut status = 0;
        if WaitForSingleObject(child.as_raw_handle(), INFINITE) != WAIT_OBJECT_0
            || GetExitCodeProcess(child.as_raw_handle(), &mut status) == 0
        {
            return Err(io::Error::last_os_error().into());
        }
        if status != 0 {
            return Err(Failure::from_exit(status as i32));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;
    use Mode::*;
    #[test]
    fn service_exit_codes_never_request_a_retry_or_report_uac_cancellation() {
        assert_eq!(
            Failure::opening(io::Error::from_raw_os_error(5)),
            Failure::NeedAdmin
        );
        for code in [5, 1223, 13, 1460] {
            let failure = Failure::from(io::Error::from_raw_os_error(code));
            assert_ne!(failure, Failure::NeedAdmin, "already started");
            let returned = Failure::from_exit(failure.exit_code());
            let msg = crate::language::Localization::test()
                .text()
                .problem(crate::language::Problem::Control(returned));
            assert!(msg.contains(&code.to_string()), "{msg}");
        }
    }

    #[test]
    fn privileged_selection_rejects_stale_ambiguous_and_private_targets() {
        let mut row = Startup {
            name: "shared".into(),
            personal: false,
            source: "Run",
            enabled: Some(true),
            identity: 92,
        };
        let change = Change::Login(row.clone());
        let id = fingerprint(&change);
        assert!(resolve(id, [change.clone(), change.clone()].into_iter()).is_err());
        row.enabled = Some(false);
        assert!(resolve(id, [Change::Login(row.clone())].into_iter()).is_err());
        row.personal = true;
        let personal = Change::Login(row);
        assert!(resolve(fingerprint(&personal), [personal].into_iter()).is_err());
        assert_eq!(resolve(id, [change.clone()].into_iter()).unwrap(), change);
    }

    #[test]
    fn disabled_running_service_can_stop_but_cannot_start_until_enabled() {
        let mut svc = Service {
            name: "Demo".into(),
            display: "Demo".into(),
            pid: 321,
            state: ServiceState::Running,
            config: Config::default(),
        };
        assert!(allowed(&svc, Some(Auto), true, Configure(Disabled)));
        assert!(allowed(&svc, Some(Disabled), true, Stop));
        assert!(!allowed(&svc, Some(Disabled), false, Stop));
        assert!(!allowed(&svc, Some(Auto), true, Start));
        svc.state = ServiceState::Stopped;
        svc.pid = 0;
        assert!(!allowed(&svc, Some(Disabled), false, Start));
        assert!(allowed(&svc, Some(Disabled), false, Configure(Manual)));
        assert!(allowed(&svc, Some(Manual), false, Start));
        assert!(!allowed(&svc, Some(Manual), false, Configure(Manual)));
        svc.state = ServiceState::Starting;
        assert!(!allowed(&svc, Some(Manual), false, Configure(Disabled)));
    }
    #[test]
    fn unknown_and_core_services_never_offer_changes() {
        let mut svc = Service {
            name: "Demo".into(),
            display: "Demo".into(),
            pid: 123,
            state: ServiceState::Running,
            config: Config::default(),
        };
        assert!(!allowed(&svc, None, true, Configure(Disabled)));
        svc.config.mode = Some(Auto);
        svc.config.protected = true;
        svc.config.stoppable = true;
        assert!(!svc.allows(Stop));
        assert!(!svc.allows(Configure(Disabled)));
        svc.config.protected = false;
        for name in ["RPCss", "DcomLaunch", "WinDefend", "EventLog"] {
            svc.name = name.into();
            assert!(!allowed(&svc, Some(Auto), true, Stop));
            assert!(!allowed(&svc, Some(Auto), true, Configure(Disabled)));
        }
    }
}

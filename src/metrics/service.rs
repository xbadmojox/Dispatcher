use super::*;
use std::{
    ffi::OsString,
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows_service::{
    define_windows_service,
    service::{ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceStatus, ServiceType},
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
};

define_windows_service!(entry, run);
pub fn start() -> windows_service::Result<()> {
    service_dispatcher::start(NAME, entry)
}

fn run(_: Vec<OsString>) {
    let (send, stop) = mpsc::channel();
    let Ok(handle) = service_control_handler::register(NAME, move |event| {
        match event {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                let _ = send.send(());
            }
            ServiceControl::Interrogate => (),
            _ => return ServiceControlHandlerResult::NotImplemented,
        }
        ServiceControlHandlerResult::NoError
    }) else {
        return;
    };
    let report = |state, code| {
        handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: 0,
            wait_hint: if state == ServiceState::StopPending {
                Duration::from_secs(10)
            } else {
                Duration::ZERO
            },
            process_id: None,
        })
    };
    let outcome = (|| -> Result<(), Box<dyn std::error::Error>> {
        let key = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(KEY, KEY_READ | KEY_SET_VALUE)?;
        let _dir = hold(Path::new(FILE).parent().unwrap(), &key, false)?;
        key.set_value("LastWrite", &0u64)?;
        key.set_value("Failed", &0u32)?;
        let mut history = Recorder {
            key,
            db: None,
            batch: Block::new(),
            last: None,
        };
        let mut collector = sample::Collector::new();
        history.tick(&mut collector);
        report(ServiceState::Running, 0)?;
        let second = Duration::from_secs(1);
        let mut next = Instant::now() + second;
        while let Err(mpsc::RecvTimeoutError::Timeout) =
            stop.recv_timeout(next.saturating_duration_since(Instant::now()))
        {
            history.tick(&mut collector);
            next += second;
            if next <= Instant::now() {
                next = Instant::now() + second
            }
        }
        report(ServiceState::StopPending, 0)?;
        if !history.batch.is_empty() {
            history.flush(now(), retention(&history.key))?
        }
        Ok(())
    })();
    let _ = report(ServiceState::Stopped, u32::from(outcome.is_err()));
}

struct Recorder {
    key: RegKey,
    db: Option<store::Store>,
    batch: Block,
    last: Option<(u64, u32)>,
}
impl Recorder {
    fn tick(&mut self, collector: &mut sample::Collector) {
        let data = collector.snapshot();
        let ts = now();
        self.batch.insert(ts, data);
        // Keep retries bounded even if storage is unavailable for hours.
        if self.batch.len() > 60 {
            self.batch.pop_first();
        }
        let days = retention(&self.key);
        if due(ts, days, self.last) {
            self.last = Some((ts, days));
            if self.flush(ts, days).is_err() {
                self.db = None;
                let _ = self.key.set_value("Failed", &1u32);
            }
        }
    }
    fn flush(&mut self, ts: u64, days: u32) -> Result<(), Box<dyn std::error::Error>> {
        let db = match &mut self.db {
            Some(db) => db,
            None => self.db.insert(store::Store::open(Path::new(FILE))?),
        };
        db.write(ts, days, &self.batch)?;
        self.batch.clear();
        self.key.set_value("LastWrite", &ts)?;
        self.key.set_value("Failed", &0u32)?;
        Ok(())
    }
}

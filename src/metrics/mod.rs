mod location;
pub mod power;
mod sample;
mod service;
mod store;

pub use location::*;
use serde::{Deserialize, Serialize};
pub use service::start;
use std::collections::BTreeMap;
pub const DAYS: [u32; 3] = [1, 7, 30];

#[derive(Clone, Copy, Default, PartialEq, Debug, Serialize, Deserialize)]
pub struct Stat {
    pub sum: u64,
    pub count: u32,
    pub peak: u64,
}
type Frame = BTreeMap<String, [Stat; 4]>;
type Block = BTreeMap<u64, Frame>;
use std::io;
use windows_service::{
    service::{ServiceAccess, ServiceState},
    service_manager::{ServiceManager, ServiceManagerAccess},
};
use winreg::{RegKey, enums::*};

pub const CHANGE: &str = "--metrics-days";
fn set_days(key: &RegKey, days: u64) -> io::Result<()> {
    let value = DAYS
        .into_iter()
        .find(|&n| u64::from(n) == days)
        .ok_or(io::ErrorKind::InvalidInput)?;
    key.set_value("Days", &value)
}
fn retention(key: &RegKey) -> u32 {
    key.get_value("Days")
        .ok()
        .filter(|days| DAYS.contains(days))
        .unwrap_or(1)
}
pub fn apply(days: u64) -> io::Result<()> {
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(KEY, KEY_SET_VALUE)?;
    set_days(&key, days)
}
fn due(now: u64, days: u32, last: Option<(u64, u32)>) -> bool {
    last.is_none_or(|(ts, period)| now < ts || now - ts >= 15 || period != days)
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Missing,
    Stopped,
    Starting,
    Running,
    Failed,
    Unavailable,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    pub state: State,
    pub days: u32,
    pub bytes: u64,
}
fn recorder() -> windows_service::Result<Option<windows_service::service::ServiceStatus>> {
    let manager = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT)?;
    let service = match manager.open_service(
        NAME,
        ServiceAccess::QUERY_STATUS | ServiceAccess::QUERY_CONFIG,
    ) {
        Err(windows_service::Error::Winapi(e)) if e.raw_os_error() == Some(1060) => {
            return Ok(None);
        }
        result => result?,
    };
    let config = service.query_config()?;
    if !matching(
        &config.executable_path,
        config.account_name.as_deref(),
        config.service_type,
    ) {
        return Ok(None);
    }
    service.query_status().map(Some)
}
pub fn recorder_pid() -> Option<u32> {
    recorder().ok()??.process_id
}
fn state(key: Option<&RegKey>) -> windows_service::Result<State> {
    let Some(status) = recorder()? else {
        return Ok(State::Missing);
    };
    Ok(match status.current_state {
        ServiceState::Running => {
            let Some(key) = key else {
                return Ok(State::Unavailable);
            };
            let last = key.get_value::<u64, _>("LastWrite").unwrap_or(0);
            if key.get_value::<u32, _>("Failed").unwrap_or_default() != 0 {
                State::Failed
            } else if last == 0 {
                State::Starting
            } else if now().abs_diff(last) > 60 {
                State::Failed
            } else {
                State::Running
            }
        }
        ServiceState::StartPending => State::Starting,
        _ => State::Stopped,
    })
}
pub fn status() -> Status {
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(KEY).ok();
    Status {
        state: state(key.as_ref()).unwrap_or(State::Unavailable),
        days: key.as_ref().map_or(1, retention),
        bytes: std::fs::metadata(FILE).map_or(0, |m| m.len()),
    }
}

#[derive(Default)]
pub struct Timeline {
    pub events: Vec<power::Span>,
    pub observed: Option<std::ops::RangeInclusive<u64>>,
}

pub struct Series {
    pub timeline: Timeline,
    pub apps: BTreeMap<String, [Stat; 4]>,
    pub recorded: u32,
    pub start: u64,
    pub step: u64,
    pub period: std::ops::RangeInclusive<u64>,
    pub points: Vec<[Stat; 4]>,
    pub total: [Stat; 4],
}
impl Series {
    pub fn interval(&self, index: usize) -> (u64, u64) {
        let start = self.start + index as u64 * self.step;
        (
            start.max(*self.period.start()),
            (start + self.step - 1).min(*self.period.end()),
        )
    }
}
pub fn chart(range: usize, app: &str) -> Result<Series, Box<dyn std::error::Error>> {
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(KEY)?;
    let mut series = read_history(&key, std::path::Path::new(FILE), range, app)?;
    if let Some(recorded) = &series.timeline.observed {
        series.timeline.events = power::read(recorded, &series.period);
    }
    Ok(series)
}
fn read_history(
    key: &RegKey,
    path: &std::path::Path,
    range: usize,
    app: &str,
) -> Result<Series, Box<dyn std::error::Error>> {
    let _folder = hold(path.parent().unwrap(), key, false)?;
    store::read(path, now(), range, app)
}
fn merge(dest: &mut [Stat; 4], source: [Stat; 4]) {
    for (dst, src) in dest.iter_mut().zip(source) {
        dst.sum = dst.sum.saturating_add(src.sum);
        dst.count = dst.count.saturating_add(src.count);
        dst.peak = dst.peak.max(src.peak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regression_client_rejects_foreign_service_config() {
        assert!(!matching(
            std::path::Path::new("other.exe"),
            Some("LocalSystem".as_ref()),
            windows_service::service::ServiceType::OWN_PROCESS
        ));
    }
    #[test]
    fn analytics_refuses_unregistered_database() {
        let path =
            std::env::temp_dir().join(format!("Dispecher-{}-untrusted.db", std::process::id()));
        assert!(!path.exists());
        drop(store::Store::open(&path).unwrap());
        let registry = RegKey::predef(HKEY_CURRENT_USER);
        let untrusted = read_history(&registry, &path, 0, "");
        std::fs::remove_file(path).unwrap();
        assert!(untrusted.is_err());
    }
    #[test]
    fn only_supported_periods_are_saved_and_default_is_one_day() {
        let user = RegKey::predef(HKEY_CURRENT_USER);
        let path = format!(r"Software\Dispecher-{}-retention", std::process::id());
        let (key, created) = user.create_subkey(&path).unwrap();
        assert_eq!(created, REG_CREATED_NEW_KEY);
        let start = retention(&key);
        let choices =
            [1, 7, 30, 0, 90, 4294967297].map(|n| (set_days(&key, n).is_ok(), retention(&key)));
        user.delete_subkey_all(&path).unwrap();
        assert_eq!(start, 1);
        assert_eq!(
            choices,
            [
                (true, 1),
                (true, 7),
                (true, 30),
                (false, 30),
                (false, 30),
                (false, 30)
            ]
        );
    }
    #[test]
    fn flush_on_start_shortening_clock_change_and_at_least_every_15_seconds() {
        assert!(due(100, 30, None));
        let last = Some((101, 30));
        assert!(!due(115, 30, last));
        assert!(due(116, 30, last));
        assert!(due(102, 1, last));
        assert!(due(90, 30, last));
    }
}
#[test]
#[ignore = "reads the installed service journal, requires at least one complete recording interval"]
fn installed_history_has_live_system_and_application_samples() {
    let current = status();
    assert_eq!(current.state, State::Running);
    assert!(current.bytes > 0 && current.bytes <= 128 * 1024 * 1024);
    let system = chart(0, "").unwrap();
    let service = chart(0, "dispecher.exe").unwrap();
    for series in [&system, &service] {
        let counts = series.total.map(|v| v.count);
        println!("{} apps, counts {counts:?}", series.apps.len());
        assert!(counts.iter().all(|n| *n >= 2));
        assert!(series.total[1].sum > 0);
        assert!(series.points.iter().rev().take(40).any(|p| p[1].count > 0));
    }
}

#[test]
#[ignore = "requires an installed journal with at least one completed sleep in the System log"]
fn installed_power_history_includes_sleep_only_during_recording() {
    let series = chart(4, "").unwrap();
    let seen = series.timeline.observed.unwrap();
    let events = series.timeline.events;
    println!("recording {seen:?}, transitions {events:?}");
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, power::Kind::Sleep | power::Kind::Hibernate))
    );
    assert!(
        events
            .iter()
            .all(|e| seen.contains(&e.start) && seen.contains(&e.end))
    );
}

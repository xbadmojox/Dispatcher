use crate::control::Failure;
use serde::Deserialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const DICTIONARY: &str = "localization.json";

#[derive(Deserialize)]
struct Dictionary {
    languages: Vec<Pack>,
}
#[derive(Deserialize)]
struct Pack {
    id: String,
    name: String,
    strings: serde_json::Map<String, serde_json::Value>,
}

pub struct Language {
    pub id: String,
    pub name: String,
    pub text: Text,
}

// Required fields and array lengths are checked before the first frame.
#[derive(Deserialize)]
pub struct Text {
    pub title: String,
    pub tabs: [String; 7],
    pub metrics: [String; 4],
    pub minimize: String,
    pub restore: String,
    pub maximize: String,
    pub close: String,
    pub search_process: String,
    pub search_service: String,
    pub search_app: String,
    pub search_history: String,
    pub new_task: String,
    pub run_title: String,
    pub file_filter: String,
    pub launch_failed: String,
    pub refresh_hint: String,
    pub refresh: String,
    pub only_windows: String,
    pub loading: String,
    pub no_results: String,
    pub no_services: String,
    pub no_entries: String,
    pub refresh_status: [String; 4],
    pub language: String,
    pub language_failed: String,
    pub refresh_speed: String,
    pub rates: [String; 4],
    pub manual: String,
    pub window_options: String,
    pub always_top: String,
    pub analytics: String,
    pub top_apps: String,
    pub back_chart: String,
    pub rank_mean: String,
    pub rank_peak: String,
    pub open_chart: String,
    pub short_login: String,
    pub log_title: String,
    pub retention: String,
    pub periods: [String; 5],
    pub log_note: String,
    pub log_help: String,
    pub log_states: [String; 6],
    pub whole: String,
    pub mean: String,
    pub peak: String,
    pub no_samples: String,
    pub power_states: [String; 5],
    pub power_times: [String; 4],
    pub time_units: [String; 3],
    pub no_data: String,
    pub first_sample: String,
    pub read_error: String,
    pub history_refresh: String,
    pub log_details: String,
    pub check_updates: String,
    pub release_hint: String,
    pub checking: String,
    pub current_release: String,
    pub available_release: String,
    pub check_error: String,
    pub open_release: String,
    pub manage: String,
    pub select_entry: String,
    pub enable_entry: String,
    pub disable_entry: String,
    pub disable_login: String,
    pub enable_login: String,
    pub login_off_note: String,
    pub login_on_note: String,
    pub all_users: String,
    pub start_type: String,
    pub automatic: String,
    pub on_demand: String,
    pub svc_disabled: String,
    pub stop_service: String,
    pub start_service: String,
    pub disable_service: String,
    pub stop_title: String,
    pub start_title: String,
    pub stop_note: String,
    pub start_note: String,
    pub disable_title: String,
    pub disable_note: String,
    pub change_title: String,
    pub manual_note: String,
    pub auto_note: String,
    pub svc_blocked: String,
    pub unknown_entry: String,
    pub applying: String,
    pub change_failed: String,
    pub changed_entry: String,
    pub change_cancelled: String,
    pub change_pending: String,
    pub decimal: String,
    pub thousands: String,
    pub mb: String,
    pub gb: String,
    pub mbps: String,
    pub mb_second: String,
    pub seconds: String,
    pub apps: String,
    pub background: String,
    pub windows: String,
    pub name: String,
    pub status: String,
    pub cpu_time: String,
    pub read: String,
    pub written: String,
    pub source: String,
    pub publisher: String,
    pub description: String,
    pub history: String,
    pub network_hint: String,
    pub no_network: String,
    pub disk_hint: String,
    pub efficiency: String,
    pub enabled: String,
    pub disabled: String,
    pub personal: String,
    pub shared: String,
    pub folder: String,
    pub running: String,
    pub stopped: String,
    pub paused: String,
    pub starting: String,
    pub stopping: String,
    pub transition: String,
    pub all_disks: String,
    pub all_interfaces: String,
    pub chart_labels: [String; 4],
    pub latest_samples: String,
    pub logical_cores: String,
    pub process_count: String,
    pub in_use: String,
    pub available: String,
    pub disk_note: String,
    pub network_note: String,
    pub end_unavailable: String,
    pub end_wait: String,
    pub select_process: String,
    pub ending: String,
    pub end_task: String,
    pub end_process: String,
    pub end_request_failed: String,
    pub collapse: String,
    pub expand: String,
    pub switch_to: String,
    pub end_pending: String,
    pub go_details: String,
    pub go_services: String,
    pub copy_pid: String,
    pub no_path: String,
    pub open_location: String,
    pub properties: String,
    pub end_one: String,
    pub end_group: String,
    pub warning: String,
    pub cancel: String,
    pub confirm: String,
    pub error_open: String,
    pub error_changed: String,
    pub error_protected: String,
    pub error_denied: String,
    pub error_partial: String,
    pub error_timeout: String,
    pub no_window: String,
    pub switch_failed: String,
    pub no_file: String,
    pub properties_failed: String,
    pub location_failed: String,
    pub os_error: String,
}

pub struct Localization {
    pub languages: Vec<Language>,
    pub current: usize,
    file: Option<PathBuf>,
}

impl Localization {
    pub fn load(dictionary: &Path, file: Option<PathBuf>, ui_language: &str) -> io::Result<Self> {
        let json = fs::read_to_string(dictionary)?;
        let data: Dictionary = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
        let invalid = |field| io::Error::new(io::ErrorKind::InvalidData, field);
        let english = data
            .languages
            .iter()
            .find(|l| l.id == "en")
            .ok_or_else(|| invalid("languages.en"))?
            .strings
            .clone();
        let mut languages = Vec::<Language>::new();
        for pack in data.languages {
            if pack.id.trim().is_empty()
                || pack.id.trim() != pack.id
                || pack.name.trim().is_empty()
                || languages.iter().any(|l| l.id == pack.id)
            {
                return Err(invalid("languages.id / name"));
            }
            let mut merged = english.clone();
            merged.extend(pack.strings);
            let text: Text = serde_json::from_value(serde_json::Value::Object(merged))?;
            languages.push(Language {
                id: pack.id,
                name: pack.name,
                text,
            });
        }
        let stored = file.as_ref().and_then(|path| fs::read_to_string(path).ok());
        let index = |id: &str| languages.iter().position(|l| l.id == id);
        let windows_match = |tag: &str| {
            languages
                .iter()
                .position(|l| l.id.eq_ignore_ascii_case(tag))
        };
        let current = stored
            .as_deref()
            .and_then(|id| index(id.trim()))
            .or_else(|| windows_match(ui_language))
            .or_else(|| {
                ui_language
                    .split_once('-')
                    .and_then(|(base, _)| windows_match(base))
            })
            .or_else(|| index("en"))
            .unwrap_or_default();
        Ok(Self {
            languages,
            current,
            file,
        })
    }

    pub fn text(&self) -> &Text {
        &self.languages[self.current].text
    }
    pub fn selected(&self) -> &str {
        &self.languages[self.current].id
    }
    pub fn change(&mut self, i: usize) -> io::Result<()> {
        self.current = i;
        let file = self.file.as_ref().ok_or(io::ErrorKind::NotFound)?;
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        fs::write(file, self.selected())
    }

    #[cfg(test)]
    pub fn test_index(&self, id: &str) -> usize {
        self.languages.iter().position(|l| l.id == id).unwrap()
    }

    #[cfg(test)]
    pub fn test() -> Self {
        Self::load(Path::new(DICTIONARY), None, "ru").unwrap()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Problem {
    Open(u32, Option<i32>),
    Changed(u32),
    Protected(u32),
    Denied(u32, bool),
    Timeout(u32),
    NoWindow,
    Switch,
    NoFile,
    Properties,
    Location,
    Launch(Option<i32>),
    Send,
    Save,
    Control(Failure),
}

impl Text {
    pub fn startup_status(&self, enabled: Option<bool>) -> &str {
        match enabled {
            Some(true) => &self.enabled,
            Some(false) => &self.disabled,
            None => "—",
        }
    }

    pub fn service_status(&self, state: &crate::monitor::ServiceState) -> &str {
        use crate::monitor::ServiceState::*;
        match state {
            Running => &self.running,
            Paused => &self.paused,
            Stopped => &self.stopped,
            Starting => &self.starting,
            Stopping => &self.stopping,
            Transition => &self.transition,
        }
    }

    pub fn problem(&self, issue: Problem) -> String {
        let process = |s: &str, pid: u32| s.replace("{pid}", &pid.to_string());
        let os = |message: String, code: Option<i32>| match code {
            Some(code) => format!(
                "{} {}",
                message,
                self.os_error.replace("{code}", &code.to_string())
            ),
            None => message,
        };
        match issue {
            Problem::Open(pid, code) => os(process(&self.error_open, pid), code),
            Problem::Changed(pid) => process(&self.error_changed, pid),
            Problem::Protected(pid) => process(&self.error_protected, pid),
            Problem::Denied(pid, partial) => {
                let mut message = process(&self.error_denied, pid);
                if partial {
                    message.push(' ');
                    message.push_str(&self.error_partial);
                }
                message
            }
            Problem::Timeout(pid) => process(&self.error_timeout, pid),
            Problem::NoWindow => self.no_window.clone(),
            Problem::Switch => self.switch_failed.clone(),
            Problem::NoFile => self.no_file.clone(),
            Problem::Properties => self.properties_failed.clone(),
            Problem::Location => self.location_failed.clone(),
            Problem::Launch(code) => os(self.launch_failed.clone(), code),
            Problem::Send => self.end_request_failed.clone(),
            Problem::Control(Failure::Changed) => self.changed_entry.clone(),
            Problem::Control(Failure::Cancelled) => self.change_cancelled.clone(),
            Problem::Control(Failure::Pending) => self.change_pending.clone(),
            Problem::Control(Failure::NeedAdmin) => os(self.change_failed.clone(), Some(5)),
            Problem::Control(Failure::Windows(code)) => os(self.change_failed.clone(), Some(code)),
            Problem::Save => self.language_failed.clone(),
        }
    }

    pub fn decimal(&self, n: f64) -> String {
        format!("{n:.1}").replace('.', &self.decimal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_language_is_used_only_without_a_valid_preference() {
        let dir = std::env::temp_dir().join(format!("dispecher-lang-{}", std::process::id()));
        let path = dir.join("language.txt");
        let load =
            |tag: &str| Localization::load(Path::new(DICTIONARY), Some(path.clone()), tag).unwrap();
        let mut pref = load("RU-ru");
        assert_eq!(pref.selected(), "ru");
        for tag in ["en-US", "fr-FR", ""] {
            assert_eq!(load(tag).selected(), "en");
        }
        assert!(!path.exists());
        pref.change(pref.test_index("en")).unwrap();
        assert_eq!(load("ru-RU").selected(), "en");
        pref.change(pref.test_index("ru")).unwrap();
        assert_eq!(load("en-US").selected(), "ru");
        std::fs::write(&path, "missing").unwrap();
        assert_eq!(load("ru-RU").selected(), "ru");
        std::fs::write(&path, [0xff]).unwrap();
        assert_eq!(load("en-US").selected(), "en");
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn unwritable_preference_still_changes_current_language_and_reports_failure() {
        let mut pref = Localization::test();
        assert!(pref.change(pref.test_index("en")).is_err());
        assert_eq!(pref.selected(), "en");
    }
    #[test]
    fn an_external_language_can_override_one_label_and_inherit_the_rest() {
        let path =
            std::env::temp_dir().join(format!("dispecher-dictionary-{}.json", std::process::id()));
        let mut data: serde_json::Value =
            serde_json::from_slice(&std::fs::read("localization.json").unwrap()).unwrap();
        let packs = data["languages"].as_array_mut().unwrap();
        packs.retain(|pack| pack["id"] != "de-AT" && pack["id"] != "de");
        packs.push(serde_json::json!({"id": "de", "name": "Deutsch", "strings": {}}));
        packs.insert(
            0,
            serde_json::json!({
                "id": "de-AT",
                "name": "Deutsch",
                "strings": {"new_task": "Neue Aufgabe"}
            }),
        );
        std::fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
        let catalog = Localization::load(&path, None, "de-at").unwrap();
        std::fs::remove_file(path).unwrap();
        let german = &catalog.languages[catalog.test_index("de-AT")];
        assert_eq!(german.name, "Deutsch");
        assert_eq!(german.text.new_task, "Neue Aufgabe");
        assert_eq!(german.text.always_top, "Always on top");
        assert_eq!(catalog.selected(), "de-AT");
    }
}

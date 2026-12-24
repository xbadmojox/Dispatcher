use crate::{
    model::{Counters, Process},
    windows,
};
use std::{collections::HashMap, path::PathBuf, time::Instant};
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Default)]
pub struct Snapshot {
    pub processes: Vec<Process>,
    pub memory: u64,
    pub used: u64,
    pub cpu_name: String,
    pub cores: usize,
    pub seconds: f32,
    pub metrics: [f32; 4],
    pub startup: Vec<crate::startup::StartupApp>,
    pub services: Vec<Service>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Service {
    pub name: String,
    pub display: String,
    pub pid: u32,
    pub state: ServiceState,
    pub config: crate::control::Config,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ServiceState {
    Running,
    Stopped,
    Paused,
    Starting,
    Stopping,
    Transition,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Startup {
    pub name: String,
    pub personal: bool,
    pub source: &'static str,
    pub enabled: Option<bool>,
    pub identity: u64,
}

pub struct Monitor {
    system: System,
    network: Networks,
    disk: Option<windows::Disk>,
    previous: Option<Instant>,
    login: crate::startup::Catalog,
    versions: HashMap<PathBuf, (String, String)>,
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            system: System::new(),
            network: Networks::new_with_refreshed_list(),
            disk: windows::Disk::open(),
            previous: None,
            login: Default::default(),
            versions: HashMap::new(),
        }
    }
}

impl Monitor {
    pub fn read(&mut self) -> Snapshot {
        self.system.refresh_cpu_all();
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_disk_usage()
                .with_exe(UpdateKind::OnlyIfNotSet),
        );
        self.network.refresh(true);
        let now = Instant::now();
        let seconds = self
            .previous
            .replace(now)
            .map_or(0., |t| now.duration_since(t).as_secs_f32());
        let traffic: u64 = self
            .network
            .values()
            .map(|n| n.received() + n.transmitted())
            .sum();
        let mbps = if seconds > 0. {
            traffic as f32 * 8. / 1e6 / seconds
        } else {
            f32::NAN
        };
        let memory = self.system.total_memory();
        let used = self.system.used_memory();
        let cores = self.system.cpus().len().max(1);
        let metrics = [
            if seconds > 0. {
                self.system.global_cpu_usage()
            } else {
                f32::NAN
            },
            used as f32 * 100. / memory.max(1) as f32,
            self.disk
                .as_ref()
                .and_then(|d| d.activity())
                .unwrap_or(f32::NAN),
            mbps,
        ];
        let visible = windows::windows();
        let root = std::env::var("SystemRoot")
            .unwrap_or_else(|_| r"C:\Windows".into())
            .to_lowercase();
        let services = windows::services();
        let recorder_pid = if services
            .iter()
            .any(|s| s.name == crate::metrics::NAME && s.pid != 0)
        {
            crate::metrics::recorder_pid()
        } else {
            None
        };
        let mut processes = vec![];
        let drives = windows::app::Drives::default();
        for (id, p) in self.system.processes() {
            let pid = id.as_u32();
            if pid == 0 {
                continue;
            }
            let exe = p.name().to_string_lossy().to_string();
            let mut path = p
                .exe()
                .unwrap_or_else(|| std::path::Path::new(""))
                .to_owned();
            let info = windows::process_info(pid, &mut path);
            // sysinfo uses Unix seconds. Never pair a stale sample with a recycled PID.
            if info.started != 0 && info.started / 10_000_000 != p.start_time() + 11_644_473_600 {
                continue;
            }
            let display_image = if path.as_os_str().is_empty() {
                drives.process_file(pid, &exe)
            } else {
                None
            };
            let image = display_image.as_ref().unwrap_or(&path);
            let (desc, company) = self
                .versions
                .entry(image.clone())
                .or_insert_with(|| windows::version(image));
            let recorder = recorder_pid == Some(pid);
            let name = if recorder {
                "Dispatcher Metrics".into()
            } else if pid == std::process::id() {
                "Dispatcher".into()
            } else {
                process_label(pid, &exe, desc, &services)
            };
            let disk = p.disk_usage();
            let mut process = Process {
                pid,
                started: info.started,
                can_end: info.can_end && !recorder,
                exe,
                name,
                path,
                display_image,
                company: company.clone(),
                window: visible.contains_key(&pid),
                system: false,
                efficient: info.efficient,
                cpu: (p.cpu_usage() / cores as f32).clamp(0., 100.),
                memory: p.memory(),
                io: 0.,
                network_bytes: info.network_bytes,
                network: None,
                total: Counters {
                    cpu_ms: p.accumulated_cpu_time(),
                    read: disk.total_read_bytes,
                    written: disk.total_written_bytes,
                },
            };
            process.system = is_windows_component(&root, &process);
            processes.push(process);
        }
        Snapshot {
            processes,
            seconds,
            memory,
            used,
            metrics,
            cores,
            cpu_name: self
                .system
                .cpus()
                .first()
                .map(|cpu| cpu.brand().trim().to_owned())
                .unwrap_or_default(),
            services,
            startup: self.login.list(),
        }
    }
}

fn process_label(pid: u32, exe: &str, desc: &str, services: &[Service]) -> String {
    if !desc.is_empty() {
        return desc.into();
    }
    let mut hosted = services.iter().filter(|s| s.pid == pid);
    if let Some(service) = hosted.next()
        && hosted.next().is_none()
        && !service.display.trim().is_empty()
    {
        return service.display.clone();
    }
    exe.into()
}

// Classification for display only. A matching name is insufficient if we know the path.
fn is_windows_component(root: &str, p: &Process) -> bool {
    if p.pid == 4 {
        return true;
    }
    if p.path.as_os_str().is_empty() {
        return matches!(
            p.exe.to_ascii_lowercase().as_str(),
            "system"
                | "registry"
                | "secure system"
                | "memory compression"
                | "system interrupts"
                | "smss.exe"
                | "csrss.exe"
                | "wininit.exe"
                | "services.exe"
                | "winlogon.exe"
                | "lsass.exe"
                | "lsaiso.exe"
                | "ngciso.exe"
                | "svchost.exe"
                | "fontdrvhost.exe"
                | "dwm.exe"
                | "sihost.exe"
                | "runtimebroker.exe"
                | "audiodg.exe"
                | "spoolsv.exe"
                | "ctfmon.exe"
                | "wmiprvse.exe"
                | "wudfhost.exe"
                | "searchindexer.exe"
                | "searchfilterhost.exe"
                | "searchprotocolhost.exe"
                | "securityhealthservice.exe"
                | "msmpeng.exe"
                | "mpdefendercoreservice.exe"
                | "nissrv.exe"
                | "defendersessionhelper.exe"
                | "trustedinstaller.exe"
                | "tiworker.exe"
                | "aggregatorhost.exe"
                | "vmmem"
                | "vmmemwsl"
                | "vmcompute.exe"
                | "vmms.exe"
                | "vmwp.exe"
                | "wslservice.exe"
                | "winlogon"
                | "explorer.exe"
                | "taskhostw.exe"
                | "shellexperiencehost.exe"
                | "conhost.exe"
        );
    }

    let path = p.path.to_string_lossy().to_lowercase();
    let path = path.strip_prefix(r"\\?\").unwrap_or(&path);
    let microsoft = p.company.eq_ignore_ascii_case("Microsoft Corporation");
    if let Ok(relative) = std::path::Path::new(path).strip_prefix(root) {
        if microsoft {
            return true;
        }
        if !p.company.is_empty() {
            return false;
        }
        return [
            "system32",
            "syswow64",
            "systemapps",
            "winsxs",
            "servicing",
            "immersivecontrolpanel",
        ]
        .iter()
        .any(|dir| relative.starts_with(dir))
            || relative == std::path::Path::new("explorer.exe");
    }
    microsoft
        && (path.contains(r"\windows defender\")
            || path.contains(r"\program files\wsl\")
            || path.contains(r"\windows defender advanced threat protection\")
            || path.contains(r"\windowsapps\microsoftwindows.")
            || path.contains(r"\windowsapps\microsoft.widgetsplatformruntime_")
            || path.contains(r"\windowsapps\microsoft.startexperiencesapp_")
            || path.contains(r"\windowsapps\microsoft.sechealthui_"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unnamed_service_process_uses_only_an_unambiguous_display_name() {
        let service = |name: &str| Service {
            name: name.into(),
            display: format!("{name} Service"),
            pid: 113,
            state: ServiceState::Running,
            config: Default::default(),
        };
        let single = [service("Example")];
        assert_eq!(
            process_label(113, "agent.exe", "", &single),
            "Example Service"
        );
        assert_eq!(process_label(114, "agent.exe", "", &single), "agent.exe");
        assert_eq!(
            process_label(113, "agent.exe", "Agent UI", &single),
            "Agent UI"
        );
        let shared = [service("First"), service("Second")];
        assert_eq!(process_label(113, "agent.exe", "", &shared), "agent.exe");
    }

    #[test]
    fn windows_component_uses_directory_publisher_and_protected_names() {
        let ms = "Microsoft Corporation";
        for (exe, path, company, expected) in [
            ("explorer.exe", r"D:\OS\explorer.exe", ms, true),
            ("svchost.exe", r"\\?\D:\os\System32\svchost.exe", "", true),
            (
                "ShellHost.exe",
                r"D:\OS\SystemApps\Shell\ShellHost.exe",
                ms,
                true,
            ),
            ("svchost.exe", r"D:\OS-old\svchost.exe", ms, false),
            (
                "msedge.exe",
                r"D:\Program Files\Microsoft\Edge\msedge.exe",
                ms,
                false,
            ),
            (
                "vendor.exe",
                r"D:\OS\System32\DriverStore\vendor.exe",
                "Vendor",
                false,
            ),
            ("tool.exe", r"D:\OS\Temp\tool.exe", "", false),
            ("csrss.exe", "", "", true),
            ("vmcompute.exe", "", "", true),
            (
                "wslservice.exe",
                r"C:\Program Files\WSL\wslservice.exe",
                ms,
                true,
            ),
            (
                "WidgetService.exe",
                r"C:\Program Files\WindowsApps\MicrosoftWindows.Client.WebExperience_x64\WidgetService.exe",
                ms,
                true,
            ),
            (
                "WidgetService.exe",
                r"C:\Program Files\WindowsApps\Microsoft.WidgetsPlatformRuntime_1\WidgetService.exe",
                ms,
                true,
            ),
            (
                "CrossDeviceService.exe",
                r"C:\Program Files\WindowsApps\MicrosoftWindows.CrossDevice_1\CrossDeviceService.exe",
                ms,
                true,
            ),
            ("Memory Compression", "", "", true),
            ("unknown.exe", "", "", false),
            (
                "MsMpEng.exe",
                r"C:\ProgramData\Microsoft\Windows Defender\Platform\4\MsMpEng.exe",
                ms,
                true,
            ),
        ] {
            let p = Process {
                exe: exe.into(),
                path: path.into(),
                company: company.into(),
                ..Default::default()
            };
            assert_eq!(
                is_windows_component(r"d:\os", &p),
                expected,
                "{exe}: {path}"
            );
        }
    }

    #[test]

    fn startup_reports_missing_and_unreadable_values_differently() {
        use std::io::ErrorKind;
        use winreg::{
            RegValue,
            enums::{REG_BINARY, REG_SZ},
        };
        let value = |flag, vtype, len| {
            let mut bytes = vec![0; len];
            bytes[0] = flag;
            Ok(RegValue { bytes, vtype })
        };
        for (input, expected) in [
            (Err(ErrorKind::NotFound), "Включено"),
            (Err(ErrorKind::PermissionDenied), "—"),
            (Err(ErrorKind::InvalidData), "—"),
            (value(3, REG_BINARY, 1), "—"),
            (value(2, REG_SZ, 12), "—"),
            (value(2, REG_BINARY, 12), "Включено"),
            (value(7, REG_BINARY, 12), "Отключено"),
            (value(42, REG_BINARY, 12), "—"),
        ] {
            assert_eq!(
                crate::language::Localization::test()
                    .text()
                    .startup_status(crate::startup::startup_state(input)),
                expected
            );
        }
    }

    #[test]
    fn windows_snapshot_contains_this_program_memory_and_rpc_service() {
        let data = Monitor::default().read();
        assert!(
            data.processes
                .iter()
                .any(|p| p.pid == std::process::id() && p.network_bytes.is_some()),
            "Windows network counter for current process"
        );
        assert!(
            data.processes
                .iter()
                .any(|p| p.pid == std::process::id() && p.memory > 0)
        );
        assert!(
            data.processes
                .iter()
                .any(|p| p.pid == std::process::id() && p.name == "Dispatcher")
        );
        assert!(
            data.metrics[0].is_nan() && data.metrics[3].is_nan(),
            "first sample has no interval"
        );

        assert!(data.memory > 0);
        assert!(data.services.iter().any(|s| s.name == "RpcSs" && s.pid > 0));
        let rpc = data.services.iter().find(|s| s.name == "RpcSs").unwrap();
        for id in [4, rpc.pid] {
            assert!(
                data.processes.iter().any(|p| p.pid == id && p.system),
                "PID {id}"
            );
        }
        assert!(
            data.processes
                .iter()
                .any(|p| p.pid == std::process::id() && !p.system)
        );
    }
}

use super::*;
use crate::windows;
use std::{collections::HashMap, path::Path, time::Instant};
use sysinfo::{Networks, ProcessRefreshKind, ProcessesToUpdate, System};

fn add(frame: &mut Frame, name: &str, values: [Option<u64>; 4]) {
    let key = if name.is_empty() {
        String::new()
    } else {
        let Some(file) = Path::new(name).file_name() else {
            return;
        };
        file.to_string_lossy().to_lowercase()
    };
    for (stat, value) in frame.entry(key).or_default().iter_mut().zip(values) {
        if let Some(value) = value {
            stat.sum = stat.sum.saturating_add(value);
            stat.peak = stat.sum;
            stat.count = 1;
        }
    }
}

fn rate(previous: Option<u64>, current: Option<u64>, seconds: f64) -> Option<u64> {
    if !(0.25..=3.).contains(&seconds) {
        return None;
    }
    Some((current?.checked_sub(previous?)? as f64 / seconds).round() as u64)
}

fn percent(value: f32) -> Option<u64> {
    value
        .is_finite()
        .then(|| (value.clamp(0., 100.) * 100.).round() as u64)
}

fn cpu_delta(previous: u64, current: u64, seconds: f64, cores: usize) -> Option<u64> {
    let ticks_per_second = rate(Some(previous), Some(current), seconds)?;
    Some(
        (ticks_per_second as f64 / (1000. * cores.max(1) as f64))
            .round()
            .min(10000.) as u64,
    )
}
pub(super) struct Collector {
    system: System,
    network: Networks,
    disk: Option<windows::Disk>,
    previous: HashMap<(u32, u64), windows::ProcessCounters>,
    last: Option<Instant>,
}

impl Collector {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            network: Networks::new_with_refreshed_list(),
            disk: windows::Disk::open(),
            previous: HashMap::new(),
            last: None,
        }
    }

    pub fn snapshot(&mut self) -> Frame {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_memory(),
        );
        self.network.refresh(true);
        let now = Instant::now();
        let seconds = self
            .last
            .replace(now)
            .map_or(0., |t| now.duration_since(t).as_secs_f64());
        let valid = (0.25..=3.).contains(&seconds);
        let traffic = self
            .network
            .values()
            .map(|n| n.received() + n.transmitted())
            .sum();
        let disk = self
            .disk
            .as_ref()
            .and_then(|d| d.activity())
            .and_then(percent);
        // Empty key denotes the machine. CPU and machine disk in basis points,
        // RAM in bytes, all transfer rates in bytes per second.
        let mut frame = Frame::new();
        add(
            &mut frame,
            "",
            [
                percent(self.system.global_cpu_usage()).filter(|_| valid),
                Some(self.system.used_memory()),
                disk.filter(|_| valid),
                rate(Some(0), Some(traffic), seconds),
            ],
        );
        let cores = self.system.cpus().len().max(1);
        let mut totals = HashMap::with_capacity(self.system.processes().len());
        for (id, p) in self.system.processes() {
            let pid = id.as_u32();
            if pid == 0 || p.name().is_empty() {
                continue;
            }
            let mut values = [None, (p.memory() != 0).then_some(p.memory()), None, None];
            if let Some(current) = windows::process_counters(pid, p.start_time()) {
                let key = (pid, current.started);
                if let Some(prev) = self.previous.get(&key) {
                    values[0] = cpu_delta(prev.cpu, current.cpu, seconds, cores);
                    values[2] = rate(prev.disk, current.disk, seconds);
                    values[3] = rate(prev.network, current.network, seconds);
                }
                totals.insert(key, current);
            }
            add(&mut frame, &p.name().to_string_lossy(), values);
        }
        self.previous = totals;
        frame
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regression_first_process_interval_uses_only_delta_in_100ns_units() {
        assert_eq!(cpu_delta(25_000_000, 35_000_000, 1., 4), Some(2500));
        assert_eq!(cpu_delta(25_000_000, 35_000_000, 2., 4), Some(1250));
        assert_eq!(cpu_delta(35_000_000, 25_000_000, 1., 4), None);
        assert_eq!(cpu_delta(35_000_000, 95_000_000, 6., 4), None);
    }
    #[test]
    fn folds_executable_names_before_counting_a_second() {
        let mut frame = Frame::new();
        add(
            &mut frame,
            r"C:\Private\ONE.exe",
            [Some(42), Some(14), None, Some(300)],
        );
        add(&mut frame, "one.EXE", [Some(1), Some(8), None, None]);
        assert_eq!(frame.len(), 1);
        assert_eq!(
            frame["one.exe"][0],
            Stat {
                sum: 43,
                count: 1,
                peak: 43
            }
        );
        assert_eq!(frame["one.exe"][1].peak, 22);
        assert_eq!(frame["one.exe"][2], Stat::default());
        assert_eq!(frame["one.exe"][3].sum, 300);
    }
    #[test]
    fn rates_use_the_actual_interval_and_skip_resets_or_gaps() {
        assert_eq!(rate(Some(100), Some(160), 1.5), Some(40));
        for (old, new, secs) in [
            (None, Some(100), 1.),
            (Some(1), None, 1.),
            (Some(200), Some(2), 1.),
            (Some(2), Some(15), 10.),
            (Some(2), Some(15), 0.),
        ] {
            assert_eq!(rate(old, new, secs), None);
        }
    }
    #[test]
    fn initial_windows_frame_has_system_and_application_memory_but_no_rates() {
        let frame = Collector::new().snapshot();
        let name = std::env::current_exe()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_lowercase();
        for key in ["", &name] {
            assert!(frame.contains_key(key));
            assert!(frame[key][1].sum > 0);
            assert_eq!(frame[key][3].count, 0);
        }
    }
}

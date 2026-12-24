#[derive(Default)]
pub struct View {
    pub query: String,
    pub linked_pid: Option<u32>,
    pub current: usize,
    pub sort: Sort,
    pub expanded: std::collections::HashSet<String>,
    pub selected: String,
    pub collapsed: std::collections::HashSet<Section>,
    pub windows_only: bool,
}

impl View {
    pub fn query_changed(&mut self) {
        self.linked_pid = None;
        if self.current == 0 {
            self.collapsed.clear();
        }
    }

    pub fn toggle_section(&mut self, section: Section) {
        if !self.collapsed.remove(&section) {
            self.collapsed.insert(section);
        }
    }

    pub fn toggle_windows(&mut self) {
        self.windows_only = !self.windows_only;
        if self.windows_only {
            self.collapsed.remove(&Section::Windows);
        }
        self.selected.clear();
    }
    pub fn sort_by(&mut self, column: usize, numeric: bool) {
        let descending = if self.sort.column == column {
            !self.sort.descending
        } else {
            numeric
        };
        self.sort = Sort { column, descending };
    }
    pub fn toggle(&mut self, id: &str) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id.into());
        }
    }

    pub fn open(&mut self, index: usize) {
        self.linked_pid = None;
        self.current = index;
        self.selected.clear();
        self.sort = Sort::default();
        self.query.clear();
    }

    pub fn open_pid(&mut self, index: usize, pid: u32) {
        self.open(index);
        self.query = pid.to_string();
        self.linked_pid = Some(pid);
    }
}

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Instance {
    pub pid: u32,
    pub started: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Process {
    pub pid: u32,
    pub started: u64,
    pub can_end: bool,
    pub exe: String,
    pub path: PathBuf,
    /// Optional display-only image when the process handle did not supply a path.
    pub display_image: Option<PathBuf>,
    pub name: String,
    pub company: String,
    pub window: bool,
    pub system: bool,
    pub efficient: bool,
    pub cpu: f32,
    pub memory: u64,
    pub io: f32,
    pub network_bytes: Option<u64>,
    pub network: Option<f64>,
    pub total: Counters,
}

#[derive(Default, Debug, Copy, Clone, PartialEq)]
pub struct Counters {
    pub cpu_ms: u64,
    pub read: u64,
    pub written: u64,
}

#[derive(Default, Debug)]
pub struct Group<'a> {
    pub members: Vec<&'a Process>,
    pub window: bool,
    pub cpu: f32,
    pub memory: u64,
    pub io: f32,
    pub network: Option<f64>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
pub enum Section {
    Apps,
    Background,
    Windows,
}

impl Group<'_> {
    pub fn section(&self) -> Section {
        if self.members[0].system {
            Section::Windows
        } else if self.window {
            Section::Apps
        } else {
            Section::Background
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sort {
    pub column: usize,
    pub descending: bool,
}

impl Process {
    pub fn recorder(&self) -> bool {
        self.name == "Dispatcher Metrics" && self.exe.eq_ignore_ascii_case("dispecher.exe")
    }
    pub fn instance(&self) -> Instance {
        Instance {
            pid: self.pid,
            started: self.started,
        }
    }

    pub fn publisher(&self) -> &str {
        if self.company.is_empty() {
            "—"
        } else {
            &self.company
        }
    }

    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || self.pid.to_string() == query
            || [&self.name, &self.exe, &self.company]
                .iter()
                .any(|s| s.to_lowercase().contains(query))
    }
}

impl Sort {
    pub fn order(self, ordering: std::cmp::Ordering) -> std::cmp::Ordering {
        if self.descending {
            ordering.reverse()
        } else {
            ordering
        }
    }
}

pub fn groups<'a>(rows: &'a [Process], query: &str, sort: Sort) -> Vec<Group<'a>> {
    let query = query.trim().to_lowercase();
    let mut by_image = HashMap::new();
    for p in rows {
        let group = by_image
            .entry((&p.path, &p.exe, p.system, p.recorder()))
            .or_insert_with(Group::default);
        group.window |= p.window;
        if !p.matches(&query) {
            continue;
        }
        group.members.push(p);
        group.cpu += p.cpu;
        group.memory += p.memory;
        group.io += p.io;
        if let Some(rate) = p.network {
            *group.network.get_or_insert(0.) += rate;
        }
    }
    let mut list: Vec<_> = by_image
        .into_values()
        .filter(|g| !g.members.is_empty())
        .collect();
    for g in &mut list {
        g.members.sort_by_key(|p| (!p.window, p.pid));
    }
    list.sort_by(|a, b| {
        let name = || {
            a.members[0]
                .name
                .to_lowercase()
                .cmp(&b.members[0].name.to_lowercase())
                .then_with(|| a.members[0].pid.cmp(&b.members[0].pid))
        };
        let ordering = match sort.column {
            2 => a.cpu.total_cmp(&b.cpu),
            3 => a.memory.cmp(&b.memory),
            4 => a.io.total_cmp(&b.io),
            5 => match (a.network, b.network) {
                (Some(a), Some(b)) => a.total_cmp(&b),
                _ => a.network.is_some().cmp(&b.network.is_some()),
            },
            _ => name(),
        };
        a.section()
            .cmp(&b.section())
            .then(sort.order(ordering))
            .then_with(name)
    });
    list
}

#[derive(Default)]
pub struct History {
    pub totals: HashMap<String, Counters>,
    pub points: VecDeque<[f32; 4]>,
    previous: HashMap<(u32, u64), (Counters, Option<u64>)>,
}

impl History {
    pub fn record(&mut self, rows: &mut [Process], seconds: f32, metrics: [f32; 4]) {
        let mut next = HashMap::with_capacity(rows.len());
        for p in rows {
            let key = (p.pid, p.started);
            let sum = self.totals.entry(p.exe.clone()).or_default();
            p.network = None;
            if let Some((old, previous_bytes)) = self.previous.get(&key) {
                let read = p.total.read.saturating_sub(old.read);
                let written = p.total.written.saturating_sub(old.written);
                sum.cpu_ms += p.total.cpu_ms.saturating_sub(old.cpu_ms);
                sum.read += read;
                sum.written += written;
                if seconds > 0. {
                    if let (Some(new), Some(old)) = (p.network_bytes, previous_bytes)
                        && let Some(bytes) = new.checked_sub(*old)
                    {
                        p.network = Some(bytes as f64 * 8. / (f64::from(seconds) * 1_000_000.));
                    }
                    p.io = (read as f32 + written as f32) / seconds;
                }
            }
            next.insert(key, (p.total, p.network_bytes));
        }
        self.previous = next;
        if self.points.len() == 60 {
            self.points.pop_front();
        }
        self.points.push_back(metrics);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn network_speed_uses_measured_bytes_and_skips_resets_and_reused_pids() {
        let mut h = History::default();
        let mut p = Process {
            pid: 44,
            started: 100,
            ..Default::default()
        };
        for (start, bytes, expected) in [
            (100, Some(100), None),
            (100, Some(250_100), Some(1.0)),
            (100, Some(250_100), Some(0.0)),
            (100, Some(10), None),
            (101, Some(500_000), None),
            (101, None, None),
            (101, Some(900_000), None),
        ] {
            p.started = start;
            p.network_bytes = bytes;
            h.record(std::slice::from_mut(&mut p), 2., [0.; 4]);
            assert_eq!(p.network, expected);
        }
    }

    #[test]
    fn network_sort_and_filter_count_only_the_matching_group_members() {
        let mut data = sample();
        data[1].window = false;
        data[0].network = Some(2.);
        data[1].network = Some(4.);
        data[2].network = Some(5.);
        let sort = Sort {
            column: 5,
            descending: true,
        };
        let list = groups(&data, "", sort);
        assert_eq!(list[0].members[0].pid, 7);
        assert_eq!(list[0].network, Some(6.));
        assert_eq!(groups(&data, "78", sort)[0].network, Some(4.));
        data[1].network = None;
        assert_eq!(groups(&data, "", sort)[0].members[0].pid, 5);
        assert_eq!(groups(&data, "78", sort)[0].network, None);
    }

    #[test]
    fn history_excludes_prior_use_and_keeps_closed_apps_when_pid_reused() {
        let mut h = History::default();
        let mut p = Process {
            pid: 3,
            exe: "app.exe".into(),
            total: Counters {
                cpu_ms: 900,
                read: 80,
                written: 100,
            },
            ..Process::default()
        };
        h.record(std::slice::from_mut(&mut p), 0., [0.; 4]);
        assert_eq!(p.io, 0.);
        p.total = Counters {
            cpu_ms: 920,
            read: 90,
            written: 130,
        };
        h.record(std::slice::from_mut(&mut p), 2., [0.; 4]);
        assert_eq!(p.io, 20.);
        p.started = 8;
        p.exe = "new.exe".into();
        p.total = Counters {
            cpu_ms: 1500,
            read: 200,
            written: 300,
        };
        h.record(&mut [p], 2., [0.; 4]);
        h.record(&mut [], 2., [0.; 4]);
        assert_eq!(
            h.totals.get("app.exe"),
            Some(&Counters {
                cpu_ms: 20,
                read: 10,
                written: 30
            })
        );
        assert_eq!(h.totals.get("new.exe"), Some(&Counters::default()));
    }

    #[test]
    fn graph_slides_over_the_last_sixty_readings() {
        let mut h = History::default();
        for n in 0..65 {
            h.record(&mut [], 1., [n as f32; 4]);
        }
        assert_eq!(
            (h.points.len(), h.points.front(), h.points.back()),
            (60, Some(&[5.; 4]), Some(&[64.; 4]))
        );
    }

    #[test]
    fn header_toggles_sort_and_switching_view_resets_selection() {
        let mut v = View::default();
        v.sort_by(3, true);
        assert!(v.sort.descending);
        v.sort_by(3, true);
        assert!(!v.sort.descending);
        v.toggle("browser");
        assert!(v.expanded.contains("browser"));
        v.toggle("browser");
        assert!(v.expanded.is_empty());
        v.selected = "browser".into();
        v.open(5);
        assert_eq!((v.selected.as_str(), v.sort.column), ("", 0));
    }

    #[test]
    fn publisher_label_distinguishes_unavailable_metadata() {
        assert_eq!(Process::default().publisher(), "—");
        assert_eq!(sample()[0].publisher(), "Издатель");
    }

    fn sample() -> Vec<Process> {
        let p = Process {
            pid: 7,
            name: "Браузер".into(),
            exe: "browse.exe".into(),
            company: "Издатель".into(),
            memory: 12,
            cpu: 2.5,
            ..Process::default()
        };
        vec![
            p.clone(),
            Process {
                pid: 78,
                window: true,
                cpu: 0.5,
                memory: 5,
                ..p
            },
            Process {
                pid: 5,
                exe: "agent.exe".into(),
                name: "Agent".into(),
                memory: 34,
                ..Process::default()
            },
        ]
    }

    #[test]
    fn windows_images_are_separate_even_with_windows_and_high_memory() {
        let mut rows = sample();
        rows.extend([
            Process {
                pid: 100,
                name: "Explorer".into(),
                exe: "explorer.exe".into(),
                window: true,
                system: true,
                memory: 500,
                ..Default::default()
            },
            Process {
                pid: 101,
                name: "Service".into(),
                exe: "svchost.exe".into(),
                system: true,
                memory: 1000,
                ..Default::default()
            },
        ]);
        let sorted = groups(
            &rows,
            "",
            Sort {
                column: 3,
                descending: true,
            },
        );
        assert_eq!(
            sorted
                .iter()
                .map(|g| (g.section(), g.memory))
                .collect::<Vec<_>>(),
            [
                (Section::Apps, 17),
                (Section::Background, 34),
                (Section::Windows, 1000),
                (Section::Windows, 500)
            ]
        );
    }

    #[test]
    fn child_pid_search_preserves_its_application_section() {
        let rows = sample();
        let list = groups(&rows, "7", Sort::default());
        assert_eq!((list[0].section(), list[0].memory), (Section::Apps, 12));
    }

    #[test]
    fn background_siblings_count_towards_windowed_app() {
        let rows = sample();
        let list = groups(&rows, "", Sort::default());
        assert_eq!(list.len(), 2);
        let app = &list[0];
        assert_eq!(
            (app.window, app.members.len(), app.cpu, app.memory),
            (true, 2, 3.0, 17)
        );
        assert!(!list[1].window);
    }

    #[test]
    fn filter_handles_publisher_executable_and_exact_pid() {
        let rows = sample();
        for (q, expected) in [
            (" ИЗДА ", 2),
            ("browse.exe", 2),
            ("7", 1),
            ("78", 1),
            ("узер", 2),
            ("8", 0),
        ] {
            let count: usize = groups(&rows, q, Sort::default())
                .iter()
                .map(|g| g.members.len())
                .sum();
            assert_eq!(count, expected, "{q}");
        }
    }

    #[test]
    fn resource_sort_keeps_apps_first_and_compares_numbers() {
        let mut rows = sample();
        rows.push(Process {
            pid: 9,
            exe: "z.exe".into(),
            name: "Z".into(),
            memory: 9,
            ..Process::default()
        });
        let sort = Sort {
            column: 3,
            descending: true,
        };
        let list = groups(&rows, "", sort);
        assert_eq!(
            list.iter().map(|g| g.memory).collect::<Vec<_>>(),
            [17, 34, 9]
        );
    }

    #[test]
    fn service_search_preserves_collapsed_process_sections() {
        let mut v = View::default();
        v.toggle_section(Section::Background);
        v.open(5);
        v.query = "RpcSs".into();
        v.query_changed();
        v.open(0);
        assert!(v.collapsed.contains(&Section::Background));
        v.query = "agent".into();
        v.query_changed();
        assert!(!v.collapsed.contains(&Section::Background));
    }

    #[test]
    fn navigation_opens_each_section_and_clears_previous_search() {
        assert_eq!(
            crate::language::Localization::test()
                .text()
                .tabs
                .each_ref()
                .map(String::as_str),
            [
                "Процессы",
                "Производительность",
                "Журнал приложений",
                "Автозагрузка приложений",
                "Сведения",
                "Службы",
                "Параметры"
            ]
        );
        let mut view = View::default();
        for index in 1..7 {
            view.query = "explorer".into();
            view.open(index);
            assert_eq!((view.current, view.query.as_str()), (index, ""));
        }
    }
}

use super::actions::Target;
use super::*;
use crate::model::{Process, Section, groups};
use std::path::Path;

const MB: f32 = 1_048_576.;
pub(super) fn decimal(x: f32) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn mb(bytes: u64) -> String {
    let n = bytes as f32 / MB;
    if n >= 1000. {
        let s = decimal(n);
        let split = s.len() - 5;
        format!("{} {} МБ", &s[..split], &s[split..])
    } else {
        format!("{} МБ", decimal(n))
    }
}

fn cpu(n: f32) -> String {
    if n < 0.05 {
        "0%".into()
    } else {
        format!("{}%", decimal(n))
    }
}
fn io(n: f32) -> String {
    if n < 0.05 * MB {
        "0 МБ/с".into()
    } else {
        format!("{} МБ/с", decimal(n / MB))
    }
}

struct Cell {
    text: String,
    number: Option<f64>,
    heat: f32,
}
impl Cell {
    fn text(s: impl Into<String>) -> Self {
        Self {
            text: s.into(),
            number: None,
            heat: 0.,
        }
    }
    fn value(s: impl Into<String>, n: impl Into<f64>) -> Self {
        Self {
            text: s.into(),
            number: Some(n.into()),
            heat: 0.,
        }
    }
    fn heat(mut self, v: f32) -> Self {
        self.heat = v.clamp(0., 1.);
        self
    }
}

#[derive(Default)]
struct Row {
    target: Option<Target>,
    key: String,
    section: Option<Section>,
    cells: Vec<Cell>,
    tip: String,
    nested: bool,
    expandable: bool,
    efficient: bool,
}

fn resources(cpu_pct: f32, memory: u64, rate: f32, physical: u64) -> [Cell; 4] {
    [
        Cell::value(cpu(cpu_pct), cpu_pct).heat(cpu_pct / 100.),
        Cell::value(mb(memory), memory as f64).heat(memory as f32 / physical.max(1) as f32),
        Cell::value(io(rate), rate),
        Cell::text("—"),
    ]
}

fn process_row(p: &Process, name: String, nested: bool) -> Row {
    Row {
        key: format!("{}-{}", p.pid, p.started),
        target: Some(Target {
            instances: vec![p.instance()],
            can_end: p.can_end,
            window: p.window,
            path: p.path.clone(),
            name: p.name.clone(),
        }),
        tip: format!("{} · PID {}\n{}", p.exe, p.pid, p.company)
            .trim()
            .to_owned(),
        cells: vec![Cell::text(name), Cell::text("")],
        nested,
        efficient: p.efficient,
        ..Default::default()
    }
}

fn process_rows(data: &Snapshot, view: &View) -> Vec<Row> {
    let groups = groups(&data.processes, &view.query, view.sort);
    let mut list = vec![];
    for (section, title) in [
        (Section::Apps, "Приложения"),
        (Section::Background, "Фоновые процессы"),
        (Section::Windows, "Процессы Windows"),
    ] {
        if view.windows_only && section != Section::Windows {
            continue;
        }
        let relevant: Vec<_> = groups.iter().filter(|g| g.section() == section).collect();
        if relevant.is_empty() {
            continue;
        }
        list.push(Row {
            key: format!("{title} ({})", relevant.len()),
            section: Some(section),
            ..Default::default()
        });
        if view.collapsed.contains(&section) {
            continue;
        }
        for g in relevant {
            let p = g.members[0];
            let many = g.members.len() > 1;
            let name = if many {
                format!("{} ({})", p.name, g.members.len())
            } else {
                p.name.clone()
            };
            let mut row = process_row(p, name, false);
            if let Some(target) = &mut row.target {
                for member in &g.members[1..] {
                    target.instances.push(member.instance());
                    target.can_end &= member.can_end;
                }
            }
            row.expandable = many;
            row.key = format!("{}:{}", p.exe, p.path.display());
            row.cells
                .extend(resources(g.cpu, g.memory, g.io, data.memory));
            row.efficient = g.members.iter().any(|m| m.efficient);
            let expanded = many && view.expanded.contains(&row.key);
            list.push(row);
            if expanded {
                for child in &g.members {
                    let mut row =
                        process_row(child, format!("{} · PID {}", child.exe, child.pid), true);
                    row.cells
                        .extend(resources(child.cpu, child.memory, child.io, data.memory));
                    list.push(row);
                }
            }
        }
    }
    list
}

fn rows(app: &App) -> Vec<Row> {
    let (data, v) = (&app.data, &app.view);
    let q = v.query.trim().to_lowercase();
    let matches = |s: &str| s.to_lowercase().contains(&q);
    let mut rows: Vec<Row> = match v.current {
        0 => return process_rows(data, v),
        2 => app
            .history
            .totals
            .iter()
            .filter(|(name, _)| matches(name))
            .map(|(name, t)| {
                let sec = t.cpu_ms / 1000;
                Row {
                    key: name.clone(),
                    cells: vec![
                        Cell::text(name),
                        Cell::value(
                            format!("{:02}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60),
                            t.cpu_ms as f64,
                        ),
                        Cell::value(mb(t.read), t.read as f64),
                        Cell::value(mb(t.written), t.written as f64),
                    ],
                    ..Default::default()
                }
            })
            .collect(),
        3 => data
            .startup
            .iter()
            .filter(|e| matches(&e[0]))
            .map(|e| Row {
                key: e.join("|"),
                cells: e.iter().map(Cell::text).collect(),
                ..Default::default()
            })
            .collect(),
        4 => data
            .processes
            .iter()
            .filter(|p| {
                v.linked_pid
                    .map_or_else(|| p.matches(&q), |pid| p.pid == pid)
            })
            .map(|p| {
                let mut row = process_row(p, p.exe.clone(), false);
                row.cells = vec![
                    Cell::text(&p.exe),
                    Cell::value(p.pid.to_string(), p.pid),
                    Cell::value(cpu(p.cpu), p.cpu),
                    Cell::value(mb(p.memory), p.memory as f64),
                    Cell::text(p.publisher()),
                ];
                row
            })
            .collect(),
        _ => data
            .services
            .iter()
            .filter(|s| {
                v.linked_pid.map_or_else(
                    || matches(&s.name) || matches(&s.display) || s.pid.to_string() == q,
                    |pid| s.pid == pid,
                )
            })
            .map(|s| Row {
                key: s.name.clone(),
                cells: vec![
                    Cell::text(&s.name),
                    Cell::value(
                        if s.pid == 0 {
                            String::new()
                        } else {
                            s.pid.to_string()
                        },
                        s.pid,
                    ),
                    Cell::text(&s.display),
                    Cell::text(s.state),
                ],
                ..Default::default()
            })
            .collect(),
    };
    let sort = v.sort;
    rows.sort_by(|a, b| {
        let (aa, bb) = (&a.cells[sort.column], &b.cells[sort.column]);
        sort.order(match (aa.number, bb.number) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => aa.text.to_lowercase().cmp(&bb.text.to_lowercase()),
        })
        .then_with(|| a.key.cmp(&b.key))
    });
    rows
}

struct Column {
    title: &'static str,
    area: Rect,
    numeric: bool,
}

fn columns(page: usize, area: Rect) -> Vec<Column> {
    let width = area.width() - 8.;
    let defs: &[(&str, f32, bool)] = match page {
        0 => &[
            ("Имя", width * 0.302, false),
            ("Состояние", width * 0.115, false),
            ("ЦП", width * 0.161, true),
            ("Память", width * 0.189, true),
            ("Диск", width * 0.117, true),
            ("Сеть", width * 0.116, true),
        ],
        2 => &[
            ("Имя", width * 0.40, false),
            ("Время ЦП", width * 0.2, true),
            ("Чтение", width * 0.2, true),
            ("Запись", width * 0.2, true),
        ],
        3 => &[
            ("Имя", width * 0.49, false),
            ("Источник", width * 0.29, false),
            ("Состояние", width * 0.22, false),
        ],
        4 => &[
            ("Имя", width * 0.345, false),
            ("PID", width * 0.11, true),
            ("ЦП", width * 0.11, true),
            ("Память", width * 0.16, true),
            ("Издатель", width * 0.275, false),
        ],
        _ => &[
            ("Имя", width * 0.29, false),
            ("PID", width * 0.10, true),
            ("Описание", width * 0.425, false),
            ("Состояние", width * 0.185, false),
        ],
    };
    let mut x = area.left();
    let top = area.top() + if page == 2 { 32. } else { 0. };
    defs.iter()
        .map(|&(title, width, numeric)| {
            let r = rect(x, top, width, 36.);
            x += width;
            Column {
                title,
                area: r,
                numeric,
            }
        })
        .collect()
}

fn cell_text(ui: &Ui, r: Rect, s: &str, right: bool, color: Color32) -> bool {
    let mut job =
        egui::text::LayoutJob::simple_singleline(s.to_owned(), FontId::proportional(14.), color);
    job.wrap.max_width = r.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let elided = galley.elided;
    let at = if right {
        RIGHT.anchor_size(r.right_center(), galley.size())
    } else {
        LEFT.anchor_size(r.left_center(), galley.size())
    };
    ui.painter().galley(at.min, galley, color);
    elided
}

impl App {
    #[cfg(feature = "screenshots")]
    pub(super) fn preview_menu(&mut self, pos: Pos2, group: bool) {
        let list = rows(self);
        let Some(row) = list.iter().find(|row| {
            row.target
                .as_ref()
                .is_some_and(|t| !group || (t.instances.len() > 1 && t.can_end))
        }) else {
            return;
        };
        self.view.selected.clone_from(&row.key);
        self.selection.clone_from(&row.target);
        self.process_menu = Some(pos);
    }

    fn headers(&mut self, ui: &Ui, cols: &[Column], area: Rect) {
        let page = self.view.current;
        if page == 2 {
            label(
                ui,
                area.min + vec2(17., 16.),
                LEFT,
                "Использование ресурсов с момента запуска Диспетчера задач",
                13.,
                SUB,
            );
        }
        let bottom = cols[0].area.bottom();
        fill(
            ui,
            rect(area.left(), cols[0].area.top(), area.width(), 36.),
            0,
            Color32::from_rgb(31, 36, 44),
        );
        fill(ui, rect(area.left(), bottom, area.width(), 1.), 0, DIVIDER);
        for (i, col) in cols.iter().enumerate() {
            let r = col.area;
            if page != 0 || !matches!(i, 1 | 5) {
                let action = button(ui, ("header", page, i), r.shrink(1.));
                if action.clicked() {
                    self.view.sort_by(i, col.numeric);
                }
            }
            let x = r.left() + if i == 0 { 16. } else { 13. };
            let active = self.view.sort.column == i;
            let name = ui.painter().text(
                pos2(x, r.center().y - 1.),
                LEFT,
                col.title,
                FontId::new(14., FontFamily::Name("Bold".into())),
                if active { TEXT } else { SUB },
            );
            if active {
                glyph(
                    ui,
                    name.right_center() + vec2(13., 0.),
                    if self.view.sort.descending {
                        '\u{e70d}'
                    } else {
                        '\u{e70e}'
                    },
                    10.,
                    ACCENT,
                );
            }
            if i > 0 {
                fill(ui, rect(r.left(), r.top(), 1., r.height()), 0, DIVIDER);
            }
        }
    }

    fn draw_icon(&mut self, ui: &Ui, path: &Path, r: Rect) {
        let icon = self.icons.entry(path.to_owned()).or_insert_with(|| {
            if path.as_os_str().is_empty() {
                return None;
            }
            windows::icon(path).map(|img| {
                ui.ctx()
                    .load_texture(path.to_string_lossy(), img, TextureOptions::LINEAR)
            })
        });
        if let Some(texture) = icon {
            ui.painter()
                .image(texture.id(), r, rect(0., 0., 1., 1.), Color32::WHITE);
        } else {
            fill(ui, r.shrink2(vec2(0., 2.)), 1, Color32::from_gray(191));
            fill(ui, r.shrink2(vec2(1., 3.)), 0, Color32::from_gray(245));
            fill(
                ui,
                rect(r.left() + 1., r.top() + 3., 14., 2.),
                0,
                Color32::from_rgb(99, 133, 158),
            );
            fill(
                ui,
                rect(r.left() + 2., r.top() + 6., 3., 6.),
                0,
                Color32::from_gray(159),
            );
        }
    }
    fn draw_row(&mut self, ui: &Ui, cols: &[Column], row: &Row, r: Rect) {
        let cy = r.center().y;
        let x = r.left();
        if let Some(section) = row.section {
            let action = ui.interact(r, Id::new(("section", section)), Sense::click());
            if action.clicked() {
                self.view.toggle_section(section);
            }
            fill(
                ui,
                rect(r.left(), r.top(), r.width() + 8., r.height()),
                0,
                if action.hovered() { HOVER } else { FRAME },
            );
            let closed = self.view.collapsed.contains(&section);
            glyph(
                ui,
                pos2(x + 21., cy),
                if closed { '\u{e76c}' } else { '\u{e70d}' },
                12.,
                if closed { SUB } else { TEXT },
            );
            bold(ui, pos2(x + 42., cy - 1.), &row.key, 16.);
            if action.has_focus() {
                stroke_box(ui, r.shrink(1.), ACCENT);
            }
            fill(
                ui,
                rect(r.left(), r.bottom() - 1., r.width() + 8., 1.),
                0,
                DIVIDER,
            );
            return;
        }
        let processes = self.view.current == 0;
        let action = ui.interact(
            r,
            Id::new(("row", self.view.current, &row.key)),
            Sense::click(),
        );
        let context_click = action.secondary_clicked() && row.target.is_some();
        if action.clicked() || context_click {
            self.view.selected.clone_from(&row.key);
            self.selection.clone_from(&row.target);
            self.process_menu = None;
            if context_click {
                self.more = false;
                self.process_menu = action.interact_pointer_pos();
                ui.ctx().request_repaint();
            } else if row.expandable
                && (action.double_clicked()
                    || action.interact_pointer_pos().is_some_and(|p| p.x < x + 36.))
            {
                self.view.toggle(&row.key);
            }
        }
        let selected = self.view.selected == row.key;
        let hovered = action.hovered();
        if selected || hovered {
            fill(ui, r, 0, if selected { SELECTED } else { HOVER });
            if selected {
                fill(ui, rect(x, r.top(), 4., r.height()), 1, ACCENT);
            }
        }
        fill(ui, rect(x, r.bottom() - 1., r.width() + 8., 1.), 0, DIVIDER);
        let mut tip = row.tip.clone();
        let pointer = ui.input(|i| i.pointer.hover_pos());
        for (i, (cell, col)) in row.cells.iter().zip(cols).enumerate() {
            let area = rect(col.area.left(), r.top(), col.area.width(), r.height());
            let mut bounds = area.shrink2(vec2(13., 0.));
            if i > 0 {
                fill(
                    ui,
                    rect(area.left(), area.top(), 1., area.height()),
                    0,
                    DIVIDER,
                );
            }
            if processes && i >= 2 {
                if i <= 3 {
                    let reserved = if i == 2 { 62. } else { 97. };
                    let bar = rect(bounds.left(), cy - 2.5, bounds.width() - reserved, 5.);
                    if bar.width() > 8. {
                        fill(ui, bar, 2, Color32::from_rgb(52, 61, 72));
                        if cell.heat > 0. {
                            fill(
                                ui,
                                rect(
                                    bar.left(),
                                    bar.top(),
                                    (bar.width() * cell.heat).max(1.),
                                    bar.height(),
                                ),
                                2,
                                METRICS[i - 2],
                            );
                        }
                        bounds.min.x = bar.right() + 5.;
                    }
                }
                if pointer.is_some_and(|p| area.contains(p)) {
                    if i == 5 {
                        tip = "Сетевой трафик доступен только для системы в целом".into();
                    }
                    if i == 4 {
                        tip = "Скорость чтения и записи процесса, включая недисковый ввод-вывод"
                            .into();
                    }
                }
            }
            if i == 0 {
                let mut offset = 17.;
                if processes {
                    if row.expandable {
                        glyph(
                            ui,
                            pos2(x + 27., cy),
                            if self.view.expanded.contains(&row.key) {
                                '\u{e70d}'
                            } else {
                                '\u{e76c}'
                            },
                            10.,
                            SUB,
                        );
                    }
                    offset = if row.nested { 68. } else { 42. };
                }
                if let Some(target) = &row.target {
                    self.draw_icon(ui, &target.path, rect(x + offset, cy - 10., 20., 20.));
                    offset += 30.;
                }
                bounds.min.x = x + offset;
            }
            if processes && i == 1 && row.efficient {
                glyph(
                    ui,
                    area.center(),
                    '\u{e8be}',
                    15.,
                    Color32::from_rgb(149, 226, 122),
                );
                if pointer.is_some_and(|p| area.contains(p)) {
                    tip = "Режим эффективности".into();
                }
            }
            if cell_text(
                ui,
                bounds,
                &cell.text,
                col.numeric,
                if cell.text == "—" { SUB } else { TEXT },
            ) && pointer.is_some_and(|p| area.contains(p))
            {
                tip = cell.text.clone();
            }
        }
        if action.has_focus() {
            ui.painter()
                .rect_stroke(r, 0, Stroke::new(1_f32, ACCENT), StrokeKind::Inside);
        }
        if !tip.is_empty() && self.process_menu.is_none() && self.confirmation.is_none() {
            action.on_hover_text(tip);
        }
    }

    pub(super) fn table(&mut self, ui: &mut Ui, area: Rect) {
        let cols = columns(self.view.current, area);
        self.headers(ui, &cols, area);
        let rows = rows(self);
        if let Some(selected) = &self.selection {
            let current = rows
                .iter()
                .find(|row| row.key == self.view.selected)
                .and_then(|row| row.target.as_ref());
            if let Some(current) = current.filter(|t| t.same_instances(selected)) {
                self.selection = Some(current.clone());
            } else {
                self.view.selected.clear();
                self.selection = None;
                self.process_menu = None;
            }
        }
        let top = cols[0].area.bottom() + 1.;
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect(
            area.left(),
            top,
            area.width(),
            area.bottom() - top,
        )));
        child.set_clip_rect(child.max_rect());
        let width = cols.last().unwrap().area.right() - area.left();
        if rows.is_empty() {
            let msg = if !self.view.query.trim().is_empty() {
                "Ничего не найдено"
            } else if self.view.current == 5 {
                "Список служб недоступен"
            } else {
                "Нет записей"
            };
            label(&child, child.max_rect().center(), CENTER, msg, 16., SUB);
        } else {
            ScrollArea::vertical()
                .id_salt((
                    "list",
                    self.view.current,
                    self.view.current == 0 && self.view.windows_only,
                ))
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    for row in &rows {
                        let h = if row.section.is_some() { 40. } else { 34. };
                        let (_, r) = ui.allocate_space(vec2(width, h));
                        if ui.is_rect_visible(r) {
                            self.draw_row(ui, &cols, row, r);
                        }
                    }
                });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actions_use_filtered_group_or_just_the_selected_pid_and_reject_replacements() {
        let process = |pid| Process {
            pid,
            started: 100,
            exe: "sample.exe".into(),
            name: "Sample".into(),
            can_end: true,
            ..Default::default()
        };
        let mut data = Snapshot {
            processes: vec![process(101), process(102)],
            ..Default::default()
        };
        let mut view = View::default();
        let rows = process_rows(&data, &view);
        assert!(rows[0].target.is_none());
        let group = rows[1].target.as_ref().expect("group actions");
        assert_eq!(group.pids(), "101, 102");
        view.toggle(&rows[1].key);
        let rows = process_rows(&data, &view);
        assert_eq!(rows[3].target.as_ref().unwrap().pids(), "102");
        view.query = "101".into();
        let filtered = process_rows(&data, &view);
        let one = filtered[1].target.as_ref().unwrap();
        assert_eq!(one.pids(), "101");
        assert!(!one.same_instances(group));
        data.processes[0].started += 1;
        let replacement = process_rows(&data, &view);
        assert!(!replacement[1].target.as_ref().unwrap().same_instances(one));
        data.processes[1].can_end = false;
        view.query.clear();
        let rows = process_rows(&data, &view);
        assert!(!rows[1].target.as_ref().unwrap().can_end);
        assert!(rows[2].target.as_ref().unwrap().can_end);
    }

    #[test]
    fn process_columns_fill_window_without_sacrificing_numbers() {
        for width in [850., 960., 1280., 1920.] {
            let cols = columns(0, rect(0., 0., width, 500.));
            assert!((width - cols.last().unwrap().area.right()).abs() <= 13.);
            for (col, min) in cols.iter().zip([220., 88., 100., 128., 92., 80.]) {
                assert!(col.area.width() >= min, "{} in {width}", col.title);
            }
        }
    }

    #[test]
    fn sections_collapse_independently_and_windows_can_be_isolated() {
        let data = Snapshot {
            processes: vec![
                Process {
                    exe: "one.exe".into(),
                    name: "App".into(),
                    window: true,
                    pid: 1,
                    ..Default::default()
                },
                Process {
                    exe: "two.exe".into(),
                    name: "Agent".into(),
                    pid: 2,
                    ..Default::default()
                },
                Process {
                    exe: "win.exe".into(),
                    name: "Win".into(),
                    pid: 3,
                    system: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let mut view = View::default();
        let labels = |v: &View| {
            process_rows(&data, v)
                .into_iter()
                .map(|r| r.cells.first().map_or(r.key, |c| c.text.clone()))
                .collect::<Vec<_>>()
        };
        view.toggle_section(Section::Background);
        assert_eq!(
            labels(&view),
            [
                "Приложения (1)",
                "App",
                "Фоновые процессы (1)",
                "Процессы Windows (1)",
                "Win"
            ]
        );
        view.toggle_section(Section::Windows);
        view.toggle_windows();
        assert_eq!(labels(&view), ["Процессы Windows (1)", "Win"]);
        view.toggle_windows();
        view.toggle_section(Section::Background);
        assert_eq!(
            labels(&view),
            [
                "Приложения (1)",
                "App",
                "Фоновые процессы (1)",
                "Agent",
                "Процессы Windows (1)",
                "Win"
            ]
        );
    }

    #[test]
    fn resource_bars_are_proportional_to_cpu_and_physical_memory() {
        let cells = resources(25., 1024, 0., 2048);
        assert_eq!((cells[0].heat, cells[1].heat), (0.25, 0.5));
    }
}

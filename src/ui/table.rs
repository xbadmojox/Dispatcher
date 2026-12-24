use super::actions::Target;
use super::*;
use crate::model::{Process, Section, groups};
use std::path::Path;

const MB: f32 = 1_048_576.;
fn mb(bytes: u64, t: &Text) -> String {
    let n = bytes as f64 / f64::from(MB);
    let s = format!("{n:.1}");
    let (whole, tenth) = s.split_once('.').unwrap();
    let mut value = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            value.push_str(&t.thousands);
        }
        value.push(digit);
    }
    format!("{value}{}{tenth} {}", t.decimal, t.mb)
}

fn cpu(n: f32, t: &Text) -> String {
    if n < 0.05 {
        "0%".into()
    } else {
        format!("{}%", t.decimal(f64::from(n)))
    }
}

fn io(n: f32, t: &Text) -> String {
    let rate = if n < 0.05 * MB {
        "0".into()
    } else {
        t.decimal(f64::from(n / MB))
    };
    format!("{rate} {}", t.mb_second)
}

fn network(rate: Option<f64>, t: &Text) -> Cell {
    let Some(value) = rate else {
        return Cell::text("—");
    };
    let label = if value == 0. {
        "0".into()
    } else if value < 0.05 {
        format!("<{}", t.decimal(0.1))
    } else {
        t.decimal(value)
    };
    Cell::value(format!("{label} {}", t.mbps), value)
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
    entry: Option<manage::Entry>,
    key: String,
    section: Option<Section>,
    cells: Vec<Cell>,
    tip: String,
    icon: Option<PathBuf>,
    suffix: String,
    nested: bool,
    expandable: bool,
    efficient: bool,
}

fn resources(
    cpu_pct: f32,
    memory: u64,
    rate: f32,
    physical: u64,
    net: Option<f64>,
    t: &Text,
) -> [Cell; 4] {
    [
        Cell::value(cpu(cpu_pct, t), cpu_pct).heat(cpu_pct / 100.),
        Cell::value(mb(memory, t), memory as f64).heat(memory as f32 / physical.max(1) as f32),
        Cell::value(io(rate, t), rate),
        network(net, t),
    ]
}

fn process_row(p: &Process, name: String, nested: bool) -> Row {
    let details = format!("{} · PID {}\n{}", p.exe, p.pid, p.company);
    let tip = if p.name == p.exe {
        details.trim_end().to_owned()
    } else {
        format!("{}\n{}", p.name, details.trim_end())
    };
    Row {
        key: format!("{}-{}", p.pid, p.started),
        target: Some(Target {
            instances: vec![p.instance()],
            can_end: p.can_end,
            window: p.window,
            path: p.path.clone(),
            name: p.name.clone(),
        }),
        icon: Some(p.display_image.as_ref().unwrap_or(&p.path).clone()),
        suffix: if nested {
            format!(" · PID {}", p.pid)
        } else {
            String::new()
        },
        tip,
        cells: vec![Cell::text(name), Cell::text("")],
        nested,
        efficient: p.efficient,
        ..Default::default()
    }
}

fn process_rows(data: &Snapshot, view: &View, t: &Text) -> Vec<Row> {
    let groups = groups(&data.processes, &view.query, view.sort);
    let mut list = vec![];
    for (section, title) in [
        (Section::Apps, &t.apps),
        (Section::Background, &t.background),
        (Section::Windows, &t.windows),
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
            let mut row = process_row(p, p.name.clone(), false);
            if let Some(target) = &mut row.target {
                for member in &g.members[1..] {
                    target.instances.push(member.instance());
                    target.can_end &= member.can_end;
                }
            }
            row.expandable = many;
            if many {
                row.suffix = format!(" ({})", g.members.len());
            }
            row.key = if p.recorder() {
                format!("service:{}", p.pid)
            } else {
                format!("{}:{}", p.exe, p.path.display())
            };
            row.cells
                .extend(resources(g.cpu, g.memory, g.io, data.memory, g.network, t));
            row.efficient = g.members.iter().any(|m| m.efficient);
            let expanded = many && view.expanded.contains(&row.key);
            list.push(row);
            if expanded {
                for child in &g.members {
                    let mut row = process_row(child, child.name.clone(), true);
                    row.cells.extend(resources(
                        child.cpu,
                        child.memory,
                        child.io,
                        data.memory,
                        child.network,
                        t,
                    ));
                    list.push(row);
                }
            }
        }
    }
    list
}

fn rows(app: &App) -> Vec<Row> {
    let (data, v) = (&app.data, &app.view);
    let t = app.locale.text();
    let q = v.query.trim().to_lowercase();
    let matches = |s: &str| s.to_lowercase().contains(&q);
    let mut rows: Vec<Row> = match v.current {
        0 => return process_rows(data, v, t),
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
                        Cell::value(mb(t.read, app.locale.text()), t.read as f64),
                        Cell::value(mb(t.written, app.locale.text()), t.written as f64),
                    ],
                    ..Default::default()
                }
            })
            .collect(),
        3 => data
            .startup
            .iter()
            .filter(|app| {
                matches(&app.title)
                    || matches(&app.item.name)
                    || app
                        .path
                        .file_name()
                        .is_some_and(|s| matches(&s.to_string_lossy()))
            })
            .map(|app| {
                let e = &app.item;
                let scope = if e.personal { &t.personal } else { &t.shared };
                let source = if e.source == "StartupFolder" {
                    &t.folder
                } else {
                    e.source
                };
                Row {
                    key: format!("{}|{}|{}", e.name, e.personal, e.source),
                    entry: Some(manage::Entry::Login(e.clone())),
                    icon: Some(app.path.clone()),
                    tip: app.details(),
                    cells: vec![
                        Cell::text(&app.title),
                        Cell::text(format!("{scope} · {source}")),
                        Cell::text(t.startup_status(e.enabled)),
                    ],
                    ..Default::default()
                }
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
                    Cell::value(cpu(p.cpu, t), p.cpu),
                    Cell::value(mb(p.memory, t), p.memory as f64),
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
                entry: Some(manage::Entry::Service(s.clone())),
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
                    Cell::text(t.service_status(&s.state)),
                    Cell::text(manage::mode_text(t, s.config.mode)),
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
    title: String,
    area: Rect,
    numeric: bool,
}

fn columns(page: usize, area: Rect, t: &Text) -> Vec<Column> {
    let width = area.width();
    let defs: &[(&str, f32, bool)] = match page {
        0 => &[
            (&t.name, width * 0.302, false),
            (&t.status, width * 0.115, false),
            (&t.metrics[0], width * 0.161, true),
            (&t.metrics[1], width * 0.189, true),
            (&t.metrics[2], width * 0.117, true),
            (&t.metrics[3], width * 0.116, true),
        ],
        2 => &[
            (&t.name, width * 0.40, false),
            (&t.cpu_time, width * 0.2, true),
            (&t.read, width * 0.2, true),
            (&t.written, width * 0.2, true),
        ],
        3 => &[
            (&t.name, width * 0.49, false),
            (&t.source, width * 0.29, false),
            (&t.status, width * 0.22, false),
        ],
        4 => &[
            (&t.name, width * 0.345, false),
            ("PID", width * 0.11, true),
            (&t.metrics[0], width * 0.11, true),
            (&t.metrics[1], width * 0.16, true),
            (&t.publisher, width * 0.275, false),
        ],
        _ => &[
            (&t.name, width * 0.235, false),
            ("PID", width * 0.09, true),
            (&t.description, width * 0.325, false),
            (&t.status, width * 0.17, false),
            (&t.start_type, width * 0.18, false),
        ],
    };
    let mut x = area.left();
    let top = area.top() + if page == 2 { 32. } else { 0. };
    defs.iter()
        .map(|&(title, width, numeric)| {
            let r = rect(x, top, width, 36.);
            x += width;
            Column {
                title: title.to_owned(),
                area: r,
                numeric,
            }
        })
        .collect()
}

pub(super) fn cell_text(ui: &Ui, r: Rect, s: &str, right: bool, color: Color32) -> bool {
    let size = if right && r.width() < 90. { 13. } else { 14. };
    let mut job =
        egui::text::LayoutJob::simple_singleline(s.to_owned(), FontId::proportional(size), color);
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
                &self.locale.text().history,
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
            if page != 0 || i != 1 {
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
                &col.title,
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
                rect(r.left(), r.top(), r.width() + SCROLL_SPACE, r.height()),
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
                rect(r.left(), r.bottom() - 1., r.width() + SCROLL_SPACE, 1.),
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
        let context_click =
            action.secondary_clicked() && (row.target.is_some() || row.entry.is_some());
        if action.clicked() || context_click {
            self.view.selected.clone_from(&row.key);
            self.selection.clone_from(&row.target);
            self.management.selected.clone_from(&row.entry);
            self.management.menu = None;
            self.process_menu = None;
            if context_click {
                self.more = false;
                if row.entry.is_some() {
                    self.management.menu = action.interact_pointer_pos();
                } else {
                    self.process_menu = action.interact_pointer_pos();
                }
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
        fill(
            ui,
            rect(x, r.bottom() - 1., r.width() + SCROLL_SPACE, 1.),
            0,
            DIVIDER,
        );
        let mut tip = row.tip.clone();
        let pointer = ui.input(|i| i.pointer.hover_pos());
        for (i, (cell, col)) in row.cells.iter().zip(cols).enumerate() {
            let area = rect(col.area.left(), r.top(), col.area.width(), r.height());
            let inset = if col.numeric && area.width() < 120. {
                6.
            } else {
                13.
            };
            let mut bounds = area.shrink2(vec2(inset, 0.));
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
                        tip = if cell.number.is_some() {
                            self.locale.text().network_hint.clone()
                        } else {
                            self.locale.text().no_network.clone()
                        };
                    }
                    if i == 4 {
                        tip = self.locale.text().disk_hint.clone();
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
                if let Some(path) = &row.icon {
                    self.draw_icon(ui, path, rect(x + offset, cy - 10., 20., 20.));
                    offset += 30.;
                }
                bounds.min.x = x + offset;
                if !row.suffix.is_empty() {
                    // Ellipsize only the label. Keep the PID or group size intact.
                    let font = FontId::proportional(14.);
                    let suffix =
                        ui.painter()
                            .layout_no_wrap(row.suffix.clone(), font.clone(), TEXT);
                    bounds.max.x -= suffix.size().x;
                    let name = ui.painter().layout_no_wrap(cell.text.clone(), font, TEXT);
                    let end = bounds.left() + name.size().x.min(bounds.width());
                    let at = LEFT.anchor_size(pos2(end, cy), suffix.size());
                    ui.painter().galley(at.min, suffix, TEXT);
                }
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
                    tip = self.locale.text().efficiency.clone();
                }
            }
            if cell_text(
                ui,
                bounds,
                &cell.text,
                col.numeric,
                if cell.text == "—" {
                    SUB
                } else if self.view.current == 3 && i == 2 {
                    if cell.text == self.locale.text().enabled {
                        ACCENT
                    } else {
                        SUB
                    }
                } else {
                    TEXT
                },
            ) && pointer.is_some_and(|p| area.contains(p))
                && (i != 0 || tip.is_empty())
            {
                tip = cell.text.clone();
            }
        }
        if action.has_focus() {
            ui.painter()
                .rect_stroke(r, 0, Stroke::new(1_f32, ACCENT), StrokeKind::Inside);
        }
        if !tip.is_empty()
            && self.process_menu.is_none()
            && self.confirmation.is_none()
            && self.management.menu.is_none()
            && self.management.confirm.is_none()
        {
            action.on_hover_text(tip);
        }
    }

    pub(super) fn table(&mut self, ui: &mut Ui, area: Rect) {
        let mut content = area;
        content.max.x -= SCROLL_SPACE + RESIZE_EDGE;
        let cols = columns(self.view.current, content, self.locale.text());
        self.headers(ui, &cols, area);
        let rows = rows(self);
        if let Some(entry) = &self.management.selected
            && !rows
                .iter()
                .any(|r| r.key == self.view.selected && r.entry.as_ref() == Some(entry))
        {
            self.view.selected.clear();
            self.management.selected = None;
            self.management.menu = None;
        }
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
            area.width() - RESIZE_EDGE,
            area.bottom() - top,
        )));
        child.set_clip_rect(child.max_rect());
        let width = cols.last().unwrap().area.right() - area.left();
        if rows.is_empty() {
            let msg = if !self.view.query.trim().is_empty() {
                &self.locale.text().no_results
            } else if self.view.current == 5 {
                &self.locale.text().no_services
            } else {
                &self.locale.text().no_entries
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
    fn paused_snapshot_uses_current_language_for_network_units_and_statuses() {
        let mut app = App::new(&Context::default(), Localization::test());
        app.data.processes = vec![Process {
            name: "Пример".into(),
            system: true,
            network: Some(1.25),
            memory: 1536 * 1024 * 1024,
            ..Default::default()
        }];
        app.data.services = vec![crate::monitor::Service {
            name: "Svc".into(),
            pid: 1,
            display: "Служба".into(),
            state: crate::monitor::ServiceState::Running,
            config: crate::control::Config::default(),
        }];
        app.data.startup = vec![
            crate::monitor::Startup {
                name: "Браузер".into(),
                personal: true,
                source: "StartupFolder",
                identity: 0,
                enabled: Some(true),
            }
            .into(),
        ];
        let table = rows(&app);
        assert_eq!(table[1].cells[5].text, "1,2 Мбит/с");
        app.locale.current = app.locale.test_index("en");
        let table = rows(&app);
        assert_eq!(table[0].key, "Windows processes (1)");
        assert_eq!(table[1].cells[0].text, "Пример");
        assert_eq!(table[1].cells[3].text, "1,536.0 MB");
        assert_eq!(table[1].cells[5].text, "1.2 Mbps");
        app.view.open(5);
        assert_eq!(rows(&app)[0].cells[3].text, "Running");
        app.view.open(3);
        let table = rows(&app);
        assert_eq!(table[0].cells[1].text, "Current user · Folder");
        assert_eq!(table[0].cells[2].text, "Enabled");
    }
    #[test]
    fn expanded_process_keeps_the_app_name_pid_and_searchable_executable() {
        let mut app = App::new(&Context::default(), Localization::test());
        app.data.processes = [15228, 10592]
            .into_iter()
            .map(|pid| Process {
                pid,
                exe: "kpm.exe".into(),
                display_image: Some(r"C:\Apps\kpm.exe".into()),
                name: "Kaspersky Password Manager".into(),
                ..Default::default()
            })
            .collect();
        app.view.query = "KPM.exe".to_owned();
        app.view.toggle(&rows(&app)[1].key);
        let table = rows(&app);
        assert_eq!(table[2].cells[0].text, "Kaspersky Password Manager");
        assert_eq!(table[2].suffix, " · PID 10592");
        assert_eq!(table[1].suffix, " (2)");
        assert!(table[2].tip.contains("kpm.exe") && table[2].tip.contains("10592"));
        assert_eq!(
            table[2].icon.as_deref(),
            Some(Path::new(r"C:\Apps\kpm.exe"))
        );
        assert!(
            table[2]
                .target
                .as_ref()
                .unwrap()
                .path
                .as_os_str()
                .is_empty()
        );
        app.view.open(4);
        assert_eq!(rows(&app)[0].cells[0].text, "kpm.exe");
        for process in &mut app.data.processes {
            process.name = "kpm.exe".into();
        }
        assert_eq!(rows(&app)[0].tip.matches("kpm.exe").count(), 1);
    }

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
        let rows = process_rows(&data, &view, Localization::test().text());
        assert!(rows[0].target.is_none());
        let group = rows[1].target.as_ref().expect("group actions");
        assert_eq!(group.pids(), "101, 102");
        view.toggle(&rows[1].key);
        let rows = process_rows(&data, &view, Localization::test().text());
        assert_eq!(rows[3].target.as_ref().unwrap().pids(), "102");
        view.query = "101".into();
        let filtered = process_rows(&data, &view, Localization::test().text());
        let one = filtered[1].target.as_ref().unwrap();
        assert_eq!(one.pids(), "101");
        assert!(!one.same_instances(group));
        data.processes[0].started += 1;
        let replacement = process_rows(&data, &view, Localization::test().text());
        assert!(!replacement[1].target.as_ref().unwrap().same_instances(one));
        data.processes[1].can_end = false;
        view.query.clear();
        let rows = process_rows(&data, &view, Localization::test().text());
        assert!(!rows[1].target.as_ref().unwrap().can_end);
        assert!(rows[2].target.as_ref().unwrap().can_end);
    }

    #[test]
    fn recorder_is_not_a_child_of_the_gui() {
        let mut data = Snapshot::default();
        for (pid, name) in [(12, "Dispatcher"), (13, "Dispatcher Metrics")] {
            data.processes.push(Process {
                pid,
                name: name.into(),
                exe: "dispecher.exe".into(),
                window: pid == 12,
                ..Default::default()
            });
        }
        let rows = process_rows(&data, &View::default(), Localization::test().text());
        assert_eq!(rows.len(), 4);
        assert_ne!(rows[1].key, rows[3].key);
    }

    #[test]
    fn process_columns_fill_window_without_sacrificing_numbers() {
        for width in [850., 960., 1280., 1920.] {
            let cols = columns(0, rect(0., 0., width, 500.), Localization::test().text());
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
            process_rows(&data, v, Localization::test().text())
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
        let cells = resources(25., 1024, 0., 2048, None, Localization::test().text());
        assert_eq!((cells[0].heat, cells[1].heat), (0.25, 0.5));
    }
}

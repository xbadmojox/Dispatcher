use super::*;

#[derive(Clone)]
pub(super) struct Target {
    pub instances: Vec<Instance>,
    pub can_end: bool,
    pub window: bool,
    pub path: PathBuf,
    pub name: String,
}

impl Target {
    pub fn pids(&self) -> String {
        self.instances
            .iter()
            .map(|p| p.pid.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
    pub fn same_instances(&self, other: &Self) -> bool {
        self.instances == other.instances
    }
}
pub(super) const DANGER: Color32 = Color32::from_rgb(255, 143, 138);

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Toggle,
    Switch,
    End,
    Details,
    Services,
    Copy,
    Folder,
    Properties,
}

impl App {
    pub(super) fn end_button(&mut self, ui: &Ui, r: Rect, size: f32) {
        let enabled = self.selection.as_ref().is_some_and(|t| t.can_end)
            && !self.ending
            && !self.management.busy;
        let color = if enabled { DANGER } else { FAINT };
        if enabled {
            if button(ui, "stop", r).clicked() {
                self.open_confirmation();
            }
        } else {
            let t = self.locale.text();
            let reason = if self.management.busy {
                t.applying.as_str()
            } else if self.ending {
                t.end_wait.as_str()
            } else if self.selection.is_some() {
                t.end_unavailable.as_str()
            } else {
                t.select_process.as_str()
            };
            ui.interact(r, Id::new("stop"), Sense::hover())
                .on_hover_text(reason);
        }
        stroke_box(
            ui,
            r,
            if enabled {
                DANGER
            } else {
                Color32::from_rgb(65, 72, 81)
            },
        );
        glyph(ui, r.left_center() + vec2(19., 0.), '\u{e733}', 15., color);
        let t = self.locale.text();
        let text = if self.ending {
            t.ending.as_str()
        } else {
            t.end_task.as_str()
        };
        label(
            ui,
            r.left_center() + vec2(36., -1.),
            LEFT,
            text,
            size,
            color,
        );
    }

    fn open_confirmation(&mut self) {
        if let Some(target) = self
            .selection
            .as_ref()
            .filter(|t| t.can_end && !self.ending && !self.management.busy)
        {
            self.process_menu = None;
            self.more = false;
            self.confirmation = Some(target.clone());
        }
    }

    pub(super) fn process_actions(&mut self, ctx: &Context) {
        if self.selection.is_some()
            && !self.more
            && self.confirmation.is_none()
            && self.error.is_none()
            && ctx.input(|i| i.modifiers.is_none() && i.key_pressed(Key::Delete))
            && ctx.memory(|m| {
                m.focused()
                    .is_none_or(|id| id == Id::new(("row", self.view.current, &self.view.selected)))
            })
        {
            self.open_confirmation();
        }
        if let (Some(anchor), Some(target)) = (self.process_menu, &self.selection) {
            let lead = target.instances[0];
            let (action, close) = menu(ctx, anchor, target, self);
            if close || action.is_some() {
                self.process_menu = None;
                ctx.request_repaint();
            }
            if let Some(action) = action {
                match action {
                    Action::Toggle => self.view.toggle(&self.view.selected.clone()),
                    Action::Switch => self.error = windows::switch_to(lead).err(),
                    Action::End => self.open_confirmation(),
                    Action::Copy => ctx.copy_text(target.pids()),
                    Action::Details => {
                        let mut single = target.clone();
                        single.instances.truncate(1);
                        self.view.open_pid(4, lead.pid);
                        self.view.selected = format!("{}-{}", lead.pid, lead.started);
                        self.selection = Some(single);
                    }
                    Action::Services => {
                        self.view.open_pid(5, lead.pid);
                        self.selection = None;
                    }
                    Action::Folder | Action::Properties => {
                        self.error =
                            windows::show_file(&target.path, action == Action::Properties).err();
                    }
                }
            }
        }
        if let Some(target) = &self.confirmation
            && let Some(confirmed) = confirm(ctx, target, self.locale.text())
        {
            if confirmed {
                let job = Job::End(target.instances.clone());
                if self.request.try_send(job).is_ok() {
                    self.pending = true;
                    self.ending = true;
                } else {
                    self.error = Some(Problem::Send);
                }
                self.view.selected.clear();
                self.selection = None;
            }
            self.confirmation = None;
            ctx.request_repaint();
        }
    }
}

fn menu(ctx: &Context, anchor: Pos2, target: &Target, app: &App) -> (Option<Action>, bool) {
    let t = app.locale.text();
    let expanded = app.view.expanded.contains(&app.view.selected);
    let processes = app.view.current == 0;
    let services = app.view.current == 4
        && app
            .data
            .services
            .iter()
            .any(|s| s.pid == target.instances[0].pid);
    let ending = app.ending || app.management.busy;
    let mut items = vec![];
    if target.instances.len() > 1 {
        let (icon, name) = if expanded {
            ('\u{e70e}', t.collapse.as_str())
        } else {
            ('\u{e70d}', t.expand.as_str())
        };
        items.push((Action::Toggle, "toggle-group", icon, name, None));
    }
    if target.window {
        items.push((
            Action::Switch,
            "switch",
            '\u{e8a7}',
            t.switch_to.as_str(),
            None,
        ));
    }
    let unavailable = if ending {
        Some(t.end_pending.as_str())
    } else {
        (!target.can_end).then_some(t.end_unavailable.as_str())
    };
    items.push((
        Action::End,
        "menu-end",
        '\u{e733}',
        if processes {
            t.end_task.as_str()
        } else {
            t.end_process.as_str()
        },
        unavailable,
    ));
    if processes {
        items.push((
            Action::Details,
            "details",
            '\u{e8fd}',
            t.go_details.as_str(),
            None,
        ));
    } else if services {
        items.push((
            Action::Services,
            "services",
            '\u{e713}',
            t.go_services.as_str(),
            None,
        ));
    }
    items.push((
        Action::Copy,
        "copy-pid",
        '\u{e8c8}',
        t.copy_pid.as_str(),
        None,
    ));
    let missing = (!target.path.is_absolute()).then_some(t.no_path.as_str());
    items.push((
        Action::Folder,
        "folder",
        '\u{e838}',
        t.open_location.as_str(),
        missing,
    ));
    items.push((
        Action::Properties,
        "properties",
        '\u{e90f}',
        t.properties.as_str(),
        missing,
    ));

    let size = vec2(286., 12. + items.len() as f32 * 34. + 18.);
    let screen = ctx.content_rect().shrink(6.);
    let mut origin = anchor;
    if origin.x + size.x > screen.right() {
        origin.x -= size.x;
    }
    if origin.y + size.y > screen.bottom() {
        origin.y -= size.y;
    }
    origin = origin.clamp(screen.min, screen.max - size);
    let response = Area::new(Id::new("process-menu"))
        .order(Order::Foreground)
        .fixed_pos(origin)
        .default_size(size)
        .fade_in(false)
        .movable(false)
        .show(ctx, |ui| {
            let (_, bounds) = ui.allocate_space(size);
            fill(ui, bounds, 7, FRAME);
            stroke_box(ui, bounds, Color32::from_rgb(77, 87, 100));
            let mut y = bounds.top() + 6.;
            let mut chosen = None;
            for (action, id, icon, name, disabled) in items {
                if matches!(action, Action::Folder | Action::Details | Action::Services)
                    || (!processes && !services && action == Action::Copy)
                {
                    fill(
                        ui,
                        rect(bounds.left() + 10., y + 4., size.x - 20., 1.),
                        0,
                        DIVIDER,
                    );
                    y += 9.;
                }
                let r = rect(bounds.left() + 6., y, size.x - 12., 34.);
                let color = if let Some(reason) = disabled {
                    ui.interact(r, Id::new(id), Sense::hover())
                        .on_hover_text(reason);
                    FAINT
                } else {
                    let response = button(ui, id, r);
                    if response.clicked() {
                        chosen = Some(action);
                    }
                    if action == Action::End { DANGER } else { TEXT }
                };
                glyph(ui, r.left_center() + vec2(19., 0.), icon, 15., color);
                label(ui, r.left_center() + vec2(40., -1.), LEFT, name, 14., color);
                if action == Action::End {
                    label(
                        ui,
                        r.right_center() - vec2(14., 1.),
                        RIGHT,
                        "Del",
                        13.,
                        if disabled.is_some() { FAINT } else { SUB },
                    );
                }
                y += 34.;
            }
            chosen
        });
    let close = ctx.input(|i| {
        i.key_pressed(Key::Escape)
            || i.events.contains(&Event::WindowFocused(false))
            || (i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !response.response.rect.contains(p)))
    });
    (response.inner, close)
}

fn confirm(ctx: &Context, target: &Target, t: &Text) -> Option<bool> {
    let count = target.instances.len();
    let title = if count == 1 {
        t.end_one.clone()
    } else {
        t.end_group.replace("{count}", &count.to_string())
    };
    let frame = Frame::popup(&ctx.style())
        .fill(FRAME)
        .corner_radius(10)
        .inner_margin(22)
        .stroke(Stroke::new(1_f32, Color32::from_rgb(77, 87, 100)));
    let modal = Modal::new(Id::new("end-dialog"))
        .frame(frame)
        .backdrop_color(Color32::from_black_alpha(152))
        .show(ctx, |ui| {
            ui.set_width(408.);
            let (_, heading) = ui.allocate_space(vec2(408., 30.));
            glyph(
                ui,
                heading.left_center() + vec2(11., 0.),
                '\u{e7ba}',
                21.,
                DANGER,
            );
            bold(ui, heading.left_center() + vec2(34., -1.), &title, 20.);
            ui.add_space(14.);
            let name = match target.path.file_name().and_then(|f| f.to_str()) {
                Some(exe) if !exe.eq_ignore_ascii_case(&target.name) => {
                    format!("{} ({exe})", target.name)
                }
                _ => target.name.clone(),
            };
            ui.add(Label::new(RichText::new(&name).size(16.).color(TEXT)).truncate())
                .on_hover_text(name);
            ui.add_space(5.);
            ScrollArea::vertical()
                .max_height(84.)
                .id_salt("target-pids")
                .show(ui, |ui| {
                    ui.add(
                        Label::new(
                            RichText::new(format!("PID  {}", target.pids()))
                                .size(14.)
                                .color(SUB),
                        )
                        .wrap(),
                    );
                });
            ui.add_space(16.);
            ui.label(RichText::new(t.warning.as_str()).size(15.).color(TEXT));
            ui.add_space(22.);
            let (_, row) = ui.allocate_space(vec2(408., 36.));
            let cancel = button(ui, "cancel-end", rect(row.left(), row.top(), 195., 36.));
            if ui.memory(|m| m.focused() != Some(Id::new("confirm-end"))) {
                cancel.request_focus();
            }
            stroke_box(
                ui,
                cancel.rect,
                if cancel.has_focus() { ACCENT } else { DIVIDER },
            );
            label(
                ui,
                cancel.rect.center(),
                CENTER,
                t.cancel.as_str(),
                15.,
                TEXT,
            );
            let end = button(
                ui,
                "confirm-end",
                rect(row.right() - 201., row.top(), 201., 36.),
            );
            fill(
                ui,
                end.rect,
                5,
                if end.hovered() {
                    Color32::from_rgb(255, 170, 164)
                } else {
                    DANGER
                },
            );
            if end.has_focus() {
                stroke_box(ui, end.rect.expand(2.), TEXT);
            }
            strong(
                ui,
                end.rect.center(),
                CENTER,
                t.confirm.as_str(),
                15.,
                SURFACE,
            );
            (cancel.clicked(), end.clicked())
        });
    if modal.should_close() || modal.inner.0 {
        Some(false)
    } else {
        modal.inner.1.then_some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Process;

    struct Screen {
        ctx: Context,
        app: App,
    }

    impl Screen {
        fn labels(&mut self) -> Vec<String> {
            painted(self.frame(vec![]))
        }
        fn new() -> Self {
            let ctx = Context::default();
            let mut app = App::new(&ctx, Localization::test());
            app.rate = 3;
            Self { ctx, app }
        }
        fn wait_for_sample(&mut self) {
            while self.app.pending {
                let sample = self
                    .app
                    .receiver
                    .recv_timeout(Duration::from_secs(12))
                    .unwrap();
                self.app.apply_sample(sample);
            }
        }
        fn frame(&mut self, events: Vec<Event>) -> FullOutput {
            self.ctx.run(
                RawInput {
                    screen_rect: Some(rect(0., 0., 960., 600.)),
                    events,
                    ..Default::default()
                },
                |ctx| self.app.draw(ctx),
            )
        }
        fn click(&mut self, pos: Pos2, button: PointerButton) -> FullOutput {
            let pointer = |pressed| Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos), pointer(true)]);
            let out = self.frame(vec![pointer(false)]);
            self.frame(vec![]);
            self.frame(vec![]);
            out
        }
        fn press(&mut self, id: &str) -> FullOutput {
            let r = self
                .ctx
                .read_response(Id::new(id))
                .unwrap_or_else(|| panic!("missing button {id}"));
            self.click(r.rect.center(), PointerButton::Primary)
        }
        fn right_click_first(&mut self) {
            self.frame(vec![]);
            let y = if self.app.view.current == 0 {
                245.
            } else {
                205.
            };
            self.click(pos2(189., y), PointerButton::Secondary);
            assert!(
                self.app.process_menu.is_some(),
                "right click opens the process menu"
            );
        }
    }

    #[test]
    fn update_response_shows_retry_or_opens_only_the_known_release_page() {
        use crate::ui::release::Check;
        let mut screen = Screen::new();
        screen.app.view.open(6);
        for result in [Err(()), Ok(None), Ok(Some("v0.9.9".to_string()))] {
            let (send, recv) = mpsc::channel();
            screen.app.update = Check::Waiting(recv);
            screen.frame(vec![]);
            screen.press("check-updates");
            send.send(result.clone())
                .expect("busy button must not replace the first check");
            screen.app.update.poll();
            let labels = screen.labels().join(" ");
            match result {
                Err(()) => assert!(
                    labels.contains("Не удалось проверить")
                        && labels.contains("Проверить обновления")
                ),
                Ok(None) => assert!(labels.contains("Обновлений нет")),
                Ok(Some(_)) => {
                    assert!(labels.contains("v0.9.9"));
                    // egui emits an output command. The headless test never starts a browser.
                    let out = screen.press("open-release");
                    assert!(out.platform_output.commands.iter().any(|c|matches!(c, OutputCommand::OpenUrl(url) if url.url=="https://github.com/xbadmojox/Dispatcher/releases/tag/v0.9.9")));
                }
            }
        }
    }

    fn painted(out: FullOutput) -> Vec<String> {
        out.shapes
            .into_iter()
            .filter_map(|s| {
                if let Shape::Text(t) = s.shape {
                    Some(t.galley.text().to_owned())
                } else {
                    None
                }
            })
            .collect()
    }

    fn app_picker(keys: &[&str], snapshot: Snapshot) -> Screen {
        let mut screen = Screen::new();
        screen.app.view.open(7);
        screen.app.apply_sample(Sample {
            snapshot,
            action_result: None,
        });
        // Only the history remains after closing these applications.
        screen.app.apply_sample(Sample {
            snapshot: Snapshot::default(),
            action_result: None,
        });
        let stats = [crate::metrics::Stat::default(); 4];
        screen.app.log.seed(
            crate::metrics::Series {
                timeline: Default::default(),
                start: 172804,
                step: 1,
                period: 172804..=172805,
                recorded: 2,
                total: stats,
                points: vec![stats; 2],
                apps: keys.iter().map(|&s| (s.to_owned(), stats)).collect(),
            },
            "",
            0,
        );
        screen.frame(vec![]);
        screen.press("log-app");
        screen
    }

    #[test]
    fn picker_remembers_unambiguous_names_and_keeps_exe_as_identity() {
        let process = |exe: &str, name: &str| Process {
            exe: exe.into(),
            name: name.into(),
            ..Default::default()
        };
        let login = |key: &str, source, exe: &str| {
            let mut item = crate::startup::StartupApp::from(crate::monitor::Startup {
                name: key.into(),
                source,
                personal: true,
                identity: 2,
                enabled: Some(true),
            });
            item.path = exe.into();
            item
        };
        let mut resolved = login("Kaspersky Password Manager", "Run32", "KPM.exe");
        resolved.title = "Kaspersky Password Manager".into();
        resolved.has_file_title = true;
        let shortcut = login("Отчёт.lnk", "StartupFolder", "report.exe");
        let mut screen = app_picker(
            &[
                "calc.exe",
                "host.exe",
                "kpm.exe",
                "raw.exe",
                "missing.exe",
                "report.exe",
            ],
            Snapshot {
                processes: vec![
                    process("CALC.EXE", "Калькулятор"),
                    process("calc.exe", "Калькулятор"),
                    process("host.exe", "One"),
                    process("host.exe", "Two"),
                    process("raw.exe", "Raw.EXE"),
                ],
                startup: vec![resolved, shortcut],
                ..Default::default()
            },
        );
        let labels = screen.labels();
        for expected in [
            "Калькулятор — calc.exe",
            "host.exe",
            "Kaspersky Password Manager — kpm.exe",
            "raw.exe",
            "missing.exe",
            "report.exe",
        ] {
            assert_eq!(
                labels.iter().filter(|s| *s == expected).count(),
                1,
                "{expected} in {labels:?}"
            );
        }
        let row = screen
            .ctx
            .read_response(Id::new(("log-item", "calc.exe")))
            .unwrap();
        screen.click(row.rect.center(), PointerButton::Primary);
        assert!(!Popup::is_any_open(&screen.ctx));
        assert!(
            screen
                .labels()
                .iter()
                .any(|s| s == "Калькулятор — calc.exe")
        );
        // A later conflict must update the label of the selected EXE.
        screen.app.apply_sample(Sample {
            snapshot: Snapshot {
                processes: vec![process("calc.exe", "Other calculator")],
                ..Default::default()
            },
            action_result: None,
        });
        assert!(screen.labels().iter().any(|s| s == "calc.exe"));
    }

    #[test]
    fn picker_filters_by_either_name_and_clears_an_empty_result_without_closing() {
        let mut screen = app_picker(
            &["calc.exe", "other.exe"],
            Snapshot {
                processes: vec![Process {
                    exe: "calc.exe".into(),
                    name: "Калькулятор".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        );
        for query in ["  КУЛЯтор ", "CaLc.EXE"] {
            screen.frame(vec![Event::Text(query.into())]);
            let rows = screen.labels();
            assert!(
                rows.iter().any(|s| s == "Калькулятор — calc.exe"),
                "{rows:?}"
            );
            assert!(!rows.iter().any(|s| s == "other.exe"));
            // Only the closed field behind the popup still shows the current selection.
            assert_eq!(rows.iter().filter(|s| *s == "Весь компьютер").count(), 1);
            screen.frame(vec![Event::Text("xyz".into())]);
            assert!(screen.labels().iter().any(|s| s == "Ничего не найдено"));
            screen.press("clear-log-search");
            assert!(screen.labels().iter().any(|s| s == "other.exe"));
        }
        screen.frame(vec![Event::Text("other".into())]);
        screen.click(pos2(735., 450.), PointerButton::Primary);
        assert!(!Popup::is_any_open(&screen.ctx));
        screen.press("log-app");
        assert!(
            screen
                .labels()
                .iter()
                .any(|s| s == "Калькулятор — calc.exe")
        );
    }

    #[test]
    fn picker_keeps_search_and_at_least_eight_full_rows_visible() {
        let mut screen = app_picker(
            &[
                "a.exe", "b.exe", "c.exe", "d.exe", "e.exe", "f.exe", "g.exe", "h.exe", "i.exe",
                "j.exe", "k.exe", "l.exe",
            ],
            Snapshot::default(),
        );
        screen.labels();
        let row = screen
            .ctx
            .read_response(Id::new(("log-item", "g.exe")))
            .expect("eighth visible row");
        assert!(
            row.interact_rect.height() >= 34. && row.interact_rect.width() >= 480.,
            "{row:?}"
        );
        let query = screen
            .ctx
            .read_response(
                screen
                    .ctx
                    .memory(|m| m.focused())
                    .expect("search takes focus"),
            )
            .unwrap();
        assert!(
            query.interact_rect.height() >= 36. && query.interact_rect.width() >= 440.,
            "{query:?}"
        );
        screen.click(query.rect.center(), PointerButton::Primary);
        assert!(Popup::is_any_open(&screen.ctx));
    }

    #[test]
    fn power_bands_keep_the_actual_duration_and_leave_other_metrics_accessible() {
        use crate::metrics::{
            Series, Stat, Timeline,
            power::{Kind, Span},
        };
        let mut screen = Screen::new();
        screen.app.view.open(7);
        let sample = [Stat {
            sum: 2840,
            count: 1,
            peak: 2840,
        }; 4];
        let mut points = vec![[Stat::default(); 4]; 101];
        points[78] = sample;
        let timeline = Timeline {
            observed: Some(0..=180059),
            events: vec![
                Span {
                    kind: Kind::Sleep,
                    start: 169139,
                    end: 175200,
                },
                Span {
                    kind: Kind::Restart,
                    start: 177480,
                    end: 177482,
                },
                Span {
                    kind: Kind::Unexpected,
                    start: 178200,
                    end: 178200,
                },
                Span {
                    kind: Kind::Restart,
                    start: 178843,
                    end: 178847,
                },
                Span {
                    kind: Kind::Unexpected,
                    start: 178850,
                    end: 178850,
                },
            ],
        };
        screen.app.log.seed(
            Series {
                start: 172800,
                step: 60,
                period: 172800..=178859,
                recorded: 1,
                total: [Stat {
                    sum: 3100,
                    peak: 3100,
                    count: 1,
                }; 4],
                apps: Default::default(),
                points,
                timeline,
            },
            "demo.exe",
            2,
        );
        screen.frame(vec![]);
        let r = screen.ctx.read_response(Id::new("log-plot")).unwrap().rect;
        let inspect = |screen: &mut Screen, x, y| {
            let at = pos2(r.left() + r.width() * x, r.top() + y);
            painted(screen.frame(vec![Event::PointerMoved(at)]))
        };
        let nap = inspect(&mut screen, 0.2, 90.);
        for text in ["Спящий режим", "Начало", "Окончание", "1 ч 41 мин 1 с"]
        {
            assert!(nap.iter().any(|s| s == text), "{text} in {nap:?}");
        }
        let missing = inspect(&mut screen, 0.6, 90.);
        assert!(missing.iter().any(|s| s == "Нет данных"));
        let normal = inspect(&mut screen, 0.77515, 90.);
        assert!(normal.iter().any(|s| s == "28,4%"));
        let restart = inspect(&mut screen, 0.77515, 7.);
        assert!(restart.iter().any(|s| s == "Перезагрузка"));
        assert!(restart.iter().any(|s| s == "2 с"));
        screen.app.locale.current = screen.app.locale.test_index("en");
        let fault = inspect(&mut screen, 0.9, 8.);
        assert!(fault.iter().any(|s| s == "Unexpected shutdown"));
        assert!(!fault.iter().any(|s| s == "Duration"));
        // Both final events fit into the same few screen pixels on a long chart.
        let mut edge = vec![];
        for dy in [11., 33.] {
            edge.extend(inspect(&mut screen, 1. - 10. / r.width(), dy));
        }
        assert!(edge.iter().any(|s| s == "Restart") && edge.iter().any(|s| s == "4 s"));
        assert!(
            edge.iter().any(|s| s == "Unexpected shutdown"),
            "second marker must also be reachable"
        );
    }

    #[test]
    fn chart_hover_tracks_time_all_counters_gaps_and_grouped_peaks_immediately() {
        use crate::metrics::{Series, Stat};
        let mut screen = Screen::new();
        screen.app.view.open(7);
        let sample = |sum| Stat {
            count: 1,
            sum,
            peak: sum,
        };
        let first = [4230, 64 << 20, 1800, 250000].map(sample);
        let last = [1260, 18 << 20, 8 << 20, 500000].map(sample);
        for (app, range, step) in [("", 0, 1), ("demo.exe", 1, 10)] {
            let mut end = last;
            if step > 1 {
                end[0] = Stat {
                    count: 2,
                    sum: 2520,
                    peak: 2410,
                };
                end[3] = Stat::default();
            }
            screen.app.log.seed(
                Series {
                    timeline: Default::default(),
                    start: 172804,
                    period: 172804..=172804 + 3 * step - 1,
                    step,
                    recorded: 3,
                    apps: Default::default(),
                    total: [sample(100); 4],
                    points: vec![first, [Stat::default(); 4], end],
                },
                app,
                range,
            );
            screen.frame(vec![]);
            let r = screen.ctx.read_response(Id::new("log-plot")).unwrap().rect;
            let mut at = |p| painted(screen.frame(vec![Event::PointerMoved(p)]));
            if app.is_empty() {
                let left = at(r.left_center() + vec2(1., 0.));
                for expected in ["42,3%", "64,0 МБ", "18,0%", "2,0 Мбит/с"] {
                    assert!(left.iter().any(|s| s == expected), "{expected} in {left:?}");
                }
                assert!(left.iter().any(|s| s.len() > 8 && s.ends_with(":04")));
                let middle = at(r.center());
                assert_eq!(middle.iter().filter(|s| *s == "—").count(), 4);
                assert!(!middle.iter().any(|s| s == "42,3%"));
                // The picker can shrink below the pointer while filtering. Don't
                // attribute a reading from the previous chart to the result.
                screen.press("log-app");
                assert!(Popup::is_any_open(&screen.ctx));
                let behind = painted(
                    screen.frame(vec![Event::PointerMoved(r.left_center() + vec2(1., 0.))]),
                );
                assert!(!behind.iter().any(|s| s == "42,3%"));
                screen.press("log-app");
            } else {
                let right = at(r.right_bottom() - vec2(1., 1.));
                for expected in ["12,6%", "24,1%", "18,0 МБ", "8,0 МБ/с", "—"] {
                    assert!(
                        right.iter().any(|s| s == expected),
                        "{expected} in {right:?}"
                    );
                }
                assert!(
                    right
                        .iter()
                        .any(|s| s.contains(":24") && s.ends_with(":33"))
                );
                assert!(!at(r.max + vec2(8., 8.)).iter().any(|s| s == "24,1%"));
            }
        }
    }

    #[test]
    fn details_scrollbar_widens_and_dragging_outer_lane_scrolls_without_selecting() {
        let mut screen = Screen::new();
        screen.app.view.open(4);
        screen.app.data.processes = (1..=70)
            .map(|pid| Process {
                pid,
                exe: format!("demo-{pid:03}.exe"),
                ..Default::default()
            })
            .collect();
        let mut handle = |pointer: Pos2| {
            screen.frame(vec![Event::PointerMoved(pointer)]);
            for _ in 0..15 {
                screen.frame(vec![]);
            }
            screen
                .frame(vec![])
                .shapes
                .into_iter()
                .find_map(|s| match s.shape {
                    Shape::Rect(shape)
                        if shape.rect.right() >= 950.
                            && shape.rect.width() <= 22.
                            && (32.0..90.).contains(&shape.rect.height()) =>
                    {
                        Some(shape.rect)
                    }
                    _ => None,
                })
        };
        let idle = handle(pos2(40., 40.));
        let press = pos2(942., 205.);
        let hot = handle(press);
        assert!(idle.is_some_and(|r| r.width() >= 9.), "idle: {idle:?}");
        assert!(hot.unwrap().width() > idle.unwrap().width());
        assert!(
            hot.is_some_and(|r| r.width() >= 16. && r.contains(press) && r.right() <= 956.),
            "hover: {hot:?}"
        );
        assert!(screen.labels().iter().any(|s| s == "demo-001.exe"));
        let drag = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let end = pos2(942., 539.);
        screen.frame(vec![drag(press, true)]);
        screen.frame(vec![Event::PointerMoved(end)]);
        screen.frame(vec![drag(end, false)]);
        let labels = screen.labels();
        assert!(labels.iter().any(|s| s == "demo-070.exe"), "{labels:?}");
        assert!(screen.app.view.selected.is_empty());
    }

    #[test]
    fn ranking_opens_available_chart_when_sorted_counter_is_missing() {
        use crate::metrics::{Series, Stat};
        let mut screen = Screen::new();
        screen.app.view.open(7);
        let mut stats = [Stat {
            sum: 1540,
            peak: 1540,
            count: 1,
        }; 4];
        stats[3] = Stat::default();
        let data = || Series {
            timeline: Default::default(),
            start: 172804,
            step: 1,
            period: 172804..=172805,
            recorded: 1,
            total: stats,
            points: vec![stats, [Stat::default(); 4]],
            apps: [("writer.exe".to_string(), stats)].into(),
        };
        screen.app.log.seed(data(), "", 0);
        screen.frame(vec![]);
        screen.press("top-apps");
        for id in [
            Id::new(("rank-sort", 3usize)),
            Id::new(("rank-app", "writer.exe")),
        ] {
            let r = screen.ctx.read_response(id).unwrap().rect;
            screen.click(r.center(), PointerButton::Primary);
        }
        assert!(screen.labels().iter().any(|s| s == "writer.exe"));
        screen.app.log.seed(data(), "writer.exe", 0);
        let labels = screen.labels();
        assert!(
            labels
                .iter()
                .any(|s| s.contains("ЦП") && s.contains("15,4%")),
            "{labels:?}"
        );
        let plot = screen.ctx.read_response(Id::new("log-plot")).unwrap().rect;
        let labels =
            painted(screen.frame(vec![Event::PointerMoved(plot.left_center() + vec2(1., 0.))]));
        assert_eq!(
            labels.iter().filter(|s| *s == "—").count(),
            2,
            "network card and tooltip"
        );
    }

    #[test]
    fn top_apps_orders_period_load_peaks_and_unknowns_then_opens_the_same_range() {
        use crate::metrics::{Series, Stat};
        let mut screen = Screen::new();
        screen.app.view.open(7);
        let stats = |count: u32, cpu: u64, mb: u64, disk: u64, net: u64| {
            [cpu, mb << 20, disk << 20, net * 125000].map(|n| Stat {
                count,
                sum: n * u64::from(count),
                peak: n,
            })
        };
        let mut steady = stats(10, 1800, 90, 3, 4);
        steady[0].peak = 9800;
        let short = stats(1, 9300, 1500, 2, 0);
        let mut writer = stats(10, 300, 90, 15, 2);
        writer[3] = Stat::default();
        let other = stats(10, 0, 50, 0, 8);
        screen.app.log.seed(
            Series {
                timeline: Default::default(),
                start: 172804,
                period: 172804..=173103,
                step: 300,
                recorded: 10,
                apps: [
                    ("a.exe", short),
                    ("b.exe", steady),
                    ("c.exe", writer),
                    ("d.exe", other),
                ]
                .into_iter()
                .map(|(n, v)| (n.to_owned(), v))
                .collect(),
                total: [Stat::default(); 4],
                points: vec![],
            },
            "gone.exe",
            2,
        );
        assert!(screen.labels().iter().any(|s| s == "Топ приложений"));
        screen.press("top-apps");
        let order = |s: &mut Screen| {
            s.labels()
                .into_iter()
                .filter(|v| v.ends_with(".exe"))
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&mut screen), ["b.exe", "a.exe", "c.exe", "d.exe"]);
        assert!(screen.labels().iter().any(|s| s == "9,3%"));
        let click = |s: &mut Screen, id| {
            let r = s.ctx.read_response(id).unwrap().rect;
            s.click(r.center(), PointerButton::Primary);
        };
        for (i, expected) in [
            (1usize, ["a.exe", "b.exe", "c.exe", "d.exe"]),
            (2, ["c.exe", "b.exe", "a.exe", "d.exe"]),
            (3, ["d.exe", "b.exe", "a.exe", "c.exe"]),
            (3, ["a.exe", "b.exe", "d.exe", "c.exe"]),
            (0, ["b.exe", "a.exe", "c.exe", "d.exe"]),
        ] {
            click(&mut screen, Id::new(("rank-sort", i)));
            assert_eq!(order(&mut screen), expected);
        }
        screen.press("rank-peak");
        assert_eq!(order(&mut screen), ["b.exe", "a.exe", "c.exe", "d.exe"]);
        assert!(screen.labels().iter().any(|s| s == "98,0%"));
        assert!(screen.labels().iter().any(|s| s == "93,0%"));
        click(&mut screen, Id::new(("rank-sort", 2usize)));
        click(&mut screen, Id::new(("rank-app", "c.exe")));
        assert_eq!(screen.app.log.metric, 2);
        assert!(screen.labels().iter().any(|s| s == "c.exe"));
        assert_eq!(screen.app.log.selected_range(), 2);
        screen.app.locale.current = screen.app.locale.test_index("en");
        assert!(screen.labels().iter().any(|s| s == "Top apps"));
        screen.press("top-apps");
        screen.press("rank-back");
        assert!(screen.labels().iter().any(|s| s == "c.exe"));
    }

    #[test]
    fn analytics_has_its_own_refresh_and_selectable_metrics() {
        let mut screen = Screen::new();
        screen.app.view.open(7);
        let labels = screen.labels().join(" ");
        assert!(!labels.contains("приостановлено"), "{labels}");
        assert!(labels.contains("15 с"));
        for i in 0usize..4 {
            let r = screen.ctx.read_response(Id::new(("chart", i))).unwrap();
            screen.click(r.rect.center(), PointerButton::Primary);
            assert_eq!(screen.app.log.metric, i);
        }
    }

    #[test]
    fn recorder_settings_and_analytics_in_both_languages_while_paused() {
        let mut screen = Screen::new();
        for (lang, heading, period, tab, whole) in [
            (
                "ru",
                "Журнал нагрузки",
                "30 дней",
                "Аналитика",
                "Весь компьютер",
            ),
            (
                "en",
                "Resource log",
                "30 days",
                "Analytics",
                "Whole computer",
            ),
        ] {
            screen.app.locale.current = screen.app.locale.test_index(lang);
            screen.app.view.open(6);
            let labels = screen.labels().join(" ");
            assert!(
                labels.contains(heading) && labels.contains(period),
                "{labels}"
            );
            assert!(labels.contains(tab));
            screen.app.view.open(7);
            let labels = screen.labels().join(" ");
            assert!(
                labels.contains(whole) && labels.contains(period),
                "{labels}"
            );
        }
    }

    #[test]
    fn settings_exposes_release_check_in_both_languages_while_paused() {
        let mut screen = Screen::new();
        screen.app.view.open(6);
        for (locale, expected) in [("ru", "Проверить обновления"), ("en", "Check for updates")]
        {
            screen.app.locale.current = screen.app.locale.test_index(locale);
            let labels = screen.labels();
            assert!(labels.iter().any(|label| label == expected), "{labels:?}");
            assert!(screen.app.locale.text().title.ends_with(" — Dispatcher"));
            assert!(labels.iter().any(|label| label == "Dispatcher"));
            assert!(
                labels
                    .iter()
                    .any(|label| label == concat!("Dispatcher ", env!("CARGO_PKG_VERSION")))
            );
        }
    }

    #[test]
    fn startup_finds_full_name_key_and_exe_and_shows_the_icon_and_original_selection() {
        let mut screen = Screen::new();
        screen.app.view.open(3);
        screen.app.data.processes.push(Process::default());
        let path = std::env::current_exe().unwrap();
        let texture = screen.ctx.load_texture(
            "startup-test-icon",
            ColorImage::filled([20, 20], Color32::BLUE),
            TextureOptions::LINEAR,
        );
        let id = texture.id();
        screen.app.icons.insert(path.clone(), Some(texture));
        screen.app.data.startup.push(crate::startup::StartupApp {
            has_file_title: true,
            title: "Kaspersky Password Manager".into(),
            item: crate::monitor::Startup {
                name: "kpm".into(),
                personal: true,
                source: "Run",
                identity: 42,
                enabled: Some(true),
            },
            path: path.clone(),
        });
        screen.app.view.query = "no-such-app".into();
        assert!(
            !screen
                .labels()
                .iter()
                .any(|label| label == "Kaspersky Password Manager")
        );
        for query in [
            "kpm",
            "pAssWord",
            path.file_name().unwrap().to_str().unwrap(),
        ] {
            screen.app.view.query = query.into();
            assert!(
                screen
                    .labels()
                    .iter()
                    .any(|l| l == "Kaspersky Password Manager"),
                "{query}"
            );
        }
        let output = screen.frame(vec![]);
        let row_icon = output
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Mesh(mesh) if mesh.texture_id==id));
        assert!(row_icon, "application icon in the startup row");
        screen.click(pos2(189., 205.), PointerButton::Primary);
        screen.press("manage");
        assert!(
            screen
                .labels()
                .iter()
                .any(|label| label == "Kaspersky Password Manager (kpm)")
        );
    }

    #[test]
    fn startup_action_confirms_the_selection_and_can_be_cancelled() {
        let mut screen = Screen::new();
        let (sender, commands) = mpsc::sync_channel(2);
        screen.app.request = sender;
        screen.app.view.open(3);
        screen.app.data.processes.push(Process::default());
        screen.app.data.startup.push(
            crate::monitor::Startup {
                name: "Example.lnk".into(),
                personal: true,
                source: "StartupFolder",
                identity: 0,
                enabled: Some(true),
            }
            .into(),
        );
        screen.frame(vec![]);
        screen.click(pos2(189., 205.), PointerButton::Primary);
        assert!(screen.labels().iter().any(|l| l == "Отключить"));
        screen.press("manage");
        let labels = screen.labels();
        assert!(labels.iter().any(|l| l.contains("Example.lnk")));
        screen.press("cancel-change");
        assert!(!screen.labels().iter().any(|l| l == "Отмена"));
        assert_eq!(screen.app.data.startup[0].item.enabled, Some(true));
        assert!(matches!(
            commands.try_recv(),
            Err(mpsc::TryRecvError::Empty)
        ));
    }

    #[test]
    fn stale_startup_command_on_pause_identifies_the_failure_and_refreshes() {
        let mut screen = Screen::new();
        screen.wait_for_sample();
        screen.app.view.open(3);
        screen.app.data.startup = vec![
            crate::monitor::Startup {
                name: "NoSuchApp.lnk".into(),
                personal: true,
                source: "MissingSource",
                identity: 0,
                enabled: Some(false),
            }
            .into(),
        ];
        screen.frame(vec![]);
        screen.click(pos2(189., 205.), PointerButton::Secondary);
        screen.press("enable-login");
        assert!(screen.ctx.memory(|m| m.has_focus(Id::new("cancel-change"))));
        screen.app.refresh();
        screen.press("apply-change");
        screen.wait_for_sample();
        assert!(
            screen
                .app
                .data
                .startup
                .iter()
                .all(|e| e.item.source != "MissingSource")
        );
        screen.frame(vec![]);
        screen.frame(vec![]);
        let labels = screen.labels().join(" ");
        assert!(
            labels.contains("изменилась")
                && labels.contains("NoSuchApp.lnk")
                && labels.contains("Включить"),
            "{labels}"
        );
        screen.press("dismiss-control");
        assert!(screen.app.error.is_none());
    }

    #[test]
    fn services_offer_separate_runtime_and_startup_commands() {
        let mut screen = Screen::new();
        screen.app.view.open(5);
        screen.app.data.processes.push(Process::default());
        screen.app.data.services.push(crate::monitor::Service {
            name: "ExampleSvc".into(),
            display: "Example service".into(),
            pid: 1122,
            state: crate::monitor::ServiceState::Running,
            config: crate::control::Config {
                mode: Some(crate::control::Mode::Auto),
                stoppable: true,
                ..Default::default()
            },
        });
        screen.frame(vec![]);
        screen.click(pos2(189., 205.), PointerButton::Secondary);
        let labels = screen.labels();
        for expected in ["Остановить", "Отключить запуск", "Тип запуска"]
        {
            assert!(labels.iter().any(|l| l == expected), "{labels:?}");
        }
        screen.press("disable-service");
        let labels = screen.labels();
        assert!(labels.iter().any(|l| l.contains("ExampleSvc")));
        assert!(labels.iter().any(|l| l.contains("не остановит")));
        screen.press("cancel-change");
        screen.app.view.query = "Other".into();
        screen.frame(vec![]);
        assert!(screen.app.view.selected.is_empty());
    }

    #[test]
    fn language_dropdown_switches_in_place_and_escape_preserves_the_choice() {
        let mut screen = Screen::new();
        let dir = std::env::temp_dir().join(format!("dispecher-choice-{}", std::process::id()));
        let file = dir.join("language.txt");
        screen.app.locale = Localization::load(
            std::path::Path::new("localization.json"),
            Some(file.clone()),
            "ru",
        )
        .unwrap();
        screen.app.view.open(6);
        assert!(screen.labels().contains(&"Параметры".to_string()));
        screen.press("language");
        let current = screen
            .ctx
            .read_response(Id::new(("choose-language", screen.app.locale.current)))
            .unwrap();
        screen.click(current.rect.center(), PointerButton::Primary);
        assert_eq!(std::fs::read_to_string(&file).as_deref().ok(), Some("ru"));
        screen.press("language");
        let en = screen.app.locale.test_index("en");
        let english = screen
            .ctx
            .read_response(Id::new(("choose-language", en)))
            .unwrap();
        screen.click(english.rect.center(), PointerButton::Primary);
        let labels = screen.labels();
        for expected in ["Settings", "Processes", "Always on top", "Updates paused"] {
            assert!(
                labels.iter().any(|s| s == expected),
                "{expected} in {labels:?}"
            );
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "en");
        screen.press("language");
        screen.frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        screen.frame(vec![]);
        assert!(!Popup::is_any_open(&screen.ctx));
        assert_eq!(screen.app.locale.selected(), "en");
        screen.press("language");
        let ru = screen.app.locale.test_index("ru");
        let russian = screen
            .ctx
            .read_response(Id::new(("choose-language", ru)))
            .unwrap();
        screen.click(russian.rect.center(), PointerButton::Primary);
        assert!(screen.labels().contains(&"Параметры".to_string()));
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn late_windows_error_uses_the_display_language_and_preserves_pid() {
        let mut screen = Screen::new();
        screen.app.locale.current = screen.app.locale.test_index("en");
        screen.app.apply_sample(Sample {
            snapshot: Snapshot::default(),
            action_result: Some(windows::terminate(&[Instance { pid: 0, started: 0 }])),
        });
        for _ in 0..3 {
            screen.frame(vec![]);
        }
        let text = screen.labels().join(" ");
        assert!(
            text.contains("Could not open the process with PID 0."),
            "{text}"
        );
    }

    #[test]
    fn english_menu_and_confirmation_display_the_selected_members() {
        let mut screen = Screen::new();
        screen.app.locale.current = screen.app.locale.test_index("en");
        screen.app.data.processes = [913, 914]
            .map(|pid| Process {
                pid,
                exe: "test.exe".into(),
                name: "Test".into(),
                can_end: true,
                ..Default::default()
            })
            .into();
        screen.right_click_first();
        assert!(screen.labels().contains(&"Go to details".to_string()));
        screen.press("menu-end");
        let labels = screen.labels();
        for expected in ["End 2 processes?", "Cancel", "PID  913, 914"] {
            assert!(
                labels.iter().any(|s| s == expected),
                "{expected} in {labels:?}"
            );
        }
    }

    #[test]
    fn pending_sample_preserves_io_interval_and_final_counters_without_replacing_the_table() {
        let mut screen = Screen::new();
        let app = &mut screen.app;
        let row = |pid, name: &str, bytes| Process {
            pid,
            exe: name.to_owned(),
            total: crate::model::Counters {
                read: bytes,
                ..Default::default()
            },
            ..Default::default()
        };
        let sample = |seconds, processes, action_result| Sample {
            snapshot: Snapshot {
                seconds,
                processes,
                ..Default::default()
            },
            action_result,
        };
        app.apply_sample(sample(
            0.,
            vec![row(10, "running", 0), row(20, "closing", 0)],
            None,
        ));
        app.pending = true;
        app.ending = true;
        app.apply_sample(sample(
            10.,
            vec![row(10, "running", 1000), row(20, "closing", 350)],
            None,
        ));
        assert!(app.pending);
        assert_eq!(app.data.processes[0].total.read, 0);
        app.apply_sample(sample(0.5, vec![row(10, "running", 1005)], Some(Ok(()))));
        assert_eq!(app.data.processes[0].io, 10.);
        assert_eq!(app.history.totals["closing"].read, 350);
        assert!(!app.pending);
    }

    #[test]
    fn menu_selects_row_copies_pid_and_jumps_to_details_without_retargeting() {
        let mut screen = Screen::new();
        screen.app.data.processes = vec![Process {
            pid: 987,
            started: 100,
            exe: "sample.exe".into(),
            name: "Sample".into(),
            can_end: true,
            ..Default::default()
        }];
        screen.frame(vec![]);
        let nav = Id::new(("nav", 1_usize));
        screen.ctx.memory_mut(|m| m.request_focus(nav));
        screen.right_click_first();
        assert!(!screen.ctx.memory(|m| m.has_focus(nav)));
        let out = screen.press("copy-pid");
        assert!(
            out.platform_output
                .commands
                .iter()
                .any(|c| { matches!(c, OutputCommand::CopyText(text) if text == "987") })
        );
        assert!(screen.app.process_menu.is_none());
        screen.app.data.processes.push(Process {
            pid: 123,
            exe: "other987.exe".into(),
            name: "Zeta".into(),
            ..Default::default()
        });
        screen.right_click_first();
        screen.press("details");
        assert_eq!(screen.app.view.current, 4);
        assert_eq!(screen.app.view.query, "987");
        assert_eq!(screen.app.selection.as_ref().unwrap().pids(), "987");
        assert!(
            screen
                .ctx
                .read_response(Id::new(("row", 4_usize, "123-0")))
                .is_none()
        );
        screen.app.data.processes[0].started += 1;
        screen.frame(vec![]);
        assert!(screen.app.selection.is_none());
    }

    #[test]
    fn details_menu_links_to_services_hosted_by_this_pid() {
        let mut screen = Screen::new();
        screen.app.view.open(4);
        screen.app.data.processes = vec![Process {
            pid: 822,
            started: 100,
            exe: "host.exe".into(),
            ..Default::default()
        }];
        screen.app.data.services.push(crate::monitor::Service {
            pid: 900,
            name: "Agent822".into(),
            display: "Unrelated".into(),
            state: crate::monitor::ServiceState::Running,
            config: crate::control::Config::default(),
        });
        screen.app.data.services.push(crate::monitor::Service {
            pid: 822,
            name: "Svc".into(),
            display: "Example".into(),
            state: crate::monitor::ServiceState::Running,
            config: crate::control::Config::default(),
        });
        screen.right_click_first();
        screen.press("menu-end");
        assert!(screen.app.confirmation.is_none());
        screen.press("services");
        assert_eq!(screen.app.view.current, 5);
        assert_eq!(screen.app.view.query, "822");
        assert!(screen.app.selection.is_none());
        let visible = |s: &Screen, name: &str| {
            s.ctx
                .read_response(Id::new(("row", 5_usize, name)))
                .is_some()
        };
        assert!(visible(&screen, "Svc"));
        assert!(!visible(&screen, "Agent822"));
        screen.press("clear");
        assert!(visible(&screen, "Agent822"));
    }

    #[test]
    fn delete_in_search_does_not_confirm_or_end_a_selected_group() {
        let mut screen = Screen::new();
        screen.app.data.processes = [913, 914]
            .map(|pid| Process {
                pid,
                started: 123,
                exe: "sample.exe".into(),
                name: "Sample".into(),
                can_end: true,
                ..Default::default()
            })
            .into();
        let delete = |pressed| Event::Key {
            key: Key::Delete,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        screen.right_click_first();
        screen.frame(vec![delete(true), delete(false)]);
        screen.frame(vec![]);
        assert!(
            screen.app.confirmation.is_some(),
            "Del in the menu uses the highlighted group"
        );
        screen.frame(vec![]);
        screen.press("cancel-end");
        assert!(screen.app.confirmation.is_none(), "cancel closes dialog");
        screen.right_click_first();
        screen.press("toggle-group");
        screen.click(pos2(415., 20.), PointerButton::Primary);
        screen.frame(vec![delete(true), delete(false)]);
        assert!(screen.app.confirmation.is_none());
        screen.click(pos2(220., 245.), PointerButton::Primary);
        screen.frame(vec![delete(true), delete(false)]);
        screen.frame(vec![]);
        assert_eq!(
            screen
                .app
                .confirmation
                .as_ref()
                .expect("Delete asks before ending")
                .pids(),
            "913, 914"
        );
        assert!(screen.ctx.memory(|m| m.has_focus(Id::new("cancel-end"))));
        screen.app.data.processes.pop();
        screen.frame(vec![]);
        assert_eq!(screen.app.confirmation.as_ref().unwrap().pids(), "913, 914");
        screen.press("cancel-end");
        assert!(screen.app.confirmation.is_none());
        assert!(screen.app.selection.is_none());
    }

    #[test]
    fn right_click_and_toolbar_require_confirmation_then_refresh_even_when_paused() {
        let mut child = windows::test_child();
        let mut screen = Screen::new();
        screen.wait_for_sample();
        screen.app.data.processes.retain(|p| p.pid == child.id());
        let target = screen.app.data.processes[0].instance();
        screen.app.view.open(4);
        screen.app.view.query = child.id().to_string();
        screen.right_click_first();
        screen.press("menu-end");
        assert_eq!(
            screen.app.confirmation.as_ref().unwrap().instances,
            [target]
        );
        assert!(child.try_wait().unwrap().is_none());
        screen.frame(vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
        screen.frame(vec![]);
        assert!(screen.app.confirmation.is_none());
        assert_eq!(screen.app.view.query, child.id().to_string());
        assert!(child.try_wait().unwrap().is_none());
        screen.press("stop");
        assert_eq!(
            screen.app.confirmation.as_ref().unwrap().instances,
            [target]
        );
        // A sample requested before confirmation must not overwrite the post-action list.
        screen.app.refresh();
        screen.press("confirm-end");
        screen.wait_for_sample();
        assert!(screen.app.error.is_none(), "{:?}", screen.app.error);
        assert!(child.try_wait().unwrap().is_some());
        assert!(
            !screen
                .app
                .data
                .processes
                .iter()
                .any(|p| p.instance() == target)
        );
        assert!(screen.app.confirmation.is_none());
    }
}

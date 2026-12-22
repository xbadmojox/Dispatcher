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
const DANGER: Color32 = Color32::from_rgb(255, 143, 138);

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
        let enabled = self.selection.as_ref().is_some_and(|t| t.can_end) && !self.ending;
        let color = if enabled { DANGER } else { FAINT };
        if enabled {
            if button(ui, "stop", r).clicked() {
                self.open_confirmation();
            }
        } else {
            let t = self.locale.text();
            let reason = if self.ending {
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
            .filter(|t| t.can_end && !self.ending)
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
    let ending = app.ending;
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
            self.frame(vec![])
                .shapes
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
    fn language_dropdown_switches_in_place_and_escape_preserves_the_choice() {
        let mut screen = Screen::new();
        let dir = std::env::temp_dir().join(format!("dispecher-choice-{}", std::process::id()));
        let file = dir.join("language.txt");
        screen.app.locale = Localization::load(
            std::path::Path::new("localization.json"),
            Some(file.clone()),
        )
        .unwrap();
        screen.app.view.open(6);
        assert!(screen.labels().contains(&"Параметры".to_string()));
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
            end_result: Some(windows::terminate(&[Instance { pid: 0, started: 0 }])),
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
        let sample = |seconds, processes, end_result| Sample {
            snapshot: Snapshot {
                seconds,
                processes,
                ..Default::default()
            },
            end_result,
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
        });
        screen.app.data.services.push(crate::monitor::Service {
            pid: 822,
            name: "Svc".into(),
            display: "Example".into(),
            state: crate::monitor::ServiceState::Running,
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

use super::*;

/// Names observed by this client. The log groups all paths by lowercase EXE,
/// so conflicting titles cannot identify a single program in its history.
#[derive(Default)]
pub(super) struct Names(HashMap<String, Option<String>>);

impl Names {
    pub(in crate::ui) fn remember(&mut self, data: &Snapshot) {
        for p in &data.processes {
            if !p.recorder() {
                self.observe(&p.exe, &p.name);
            }
        }
        for item in &data.startup {
            if item.has_file_title
                && let Some(exe) = item.path.file_name().and_then(|n| n.to_str())
            {
                self.observe(exe, &item.title);
            }
        }
    }

    pub(super) fn observe(&mut self, exe: &str, name: &str) {
        let title = name.trim();
        if exe.is_empty() || title.is_empty() || title == exe || title.contains(['\n', '\r']) {
            return;
        }
        let key = exe.to_lowercase();
        if key == title.to_lowercase() {
            return;
        }
        self.0
            .entry(key)
            .and_modify(|saved| {
                if let Some(old) = saved
                    && old != title
                    && old.to_lowercase() != title.to_lowercase()
                {
                    *saved = None;
                }
            })
            .or_insert_with(|| Some(title.to_owned()));
    }

    pub(super) fn caption(&self, t: &Text, exe: &str) -> String {
        if exe.is_empty() {
            return t.whole.clone();
        }
        match self.0.get(exe) {
            Some(Some(title)) => format!("{title} — {exe}"),
            _ => exe.to_owned(),
        }
    }
}

impl Panel {
    pub(super) fn app_menu(&mut self, ui: &mut Ui, t: &Text, field: Rect) {
        let enabled = self.series.is_some() || !self.app.is_empty();
        let name = &self.names.caption(t, &self.app);
        fill(ui, field, 5, FRAME);
        let response = if enabled {
            button(ui, "log-app", field)
        } else {
            ui.interact(field, Id::new("log-app"), Sense::hover())
        };
        stroke_box(
            ui,
            field,
            if response.has_focus() {
                ACCENT
            } else if enabled {
                FAINT
            } else {
                DIVIDER
            },
        );
        let elided = app_text(
            ui,
            rect(field.left() + 13., field.top(), field.width() - 48., 34.),
            name,
            &self.app,
            if enabled { TEXT } else { SUB },
        );
        glyph(
            ui,
            field.right_center() - vec2(17., 0.),
            '\u{e70d}',
            12.,
            SUB,
        );
        if elided {
            response.clone().on_hover_text(name);
        }
        if !enabled {
            return;
        }
        if response.clicked() {
            self.filter.clear();
        }
        let screen = ui.ctx().content_rect();
        let width = (screen.width() * 0.5).clamp(552., 640.);
        // Reserve the frame, search and bottom edge, then fit only whole rows.
        let capacity = ((screen.bottom() - field.bottom() - 80.) / ROW)
            .floor()
            .clamp(1., 12.);
        let mut selected = None;
        Popup::from_toggle_button_response(&response)
            .id(Id::new("metric-menu"))
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .frame(
                Frame::popup(ui.style())
                    .fill(FRAME)
                    .inner_margin(10)
                    .stroke(Stroke::new(1_f32, FAINT))
                    .corner_radius(6),
            )
            .width(width)
            .gap(4.)
            .show(|ui| {
                ui.set_width(width - 22.);
                // Set room for the list before laying out the search. Egui restores the
                // previous popup size even if it only held a single filtered result.
                ui.set_max_height(46. + capacity * ROW);
                let reset = self.search(ui, t, response.clicked());
                ui.add_space(6.);
                let query = self.filter.trim().to_lowercase();
                let mut rows: Vec<_> = self
                    .series
                    .iter()
                    .flat_map(|s| s.apps.keys())
                    .filter_map(|key| {
                        let caption = self.names.caption(t, key);
                        let folded = caption.to_lowercase();
                        folded
                            .contains(&query)
                            .then_some((key.as_str(), caption, folded))
                    })
                    .collect();
                rows.sort_unstable_by(|a, b| a.2.cmp(&b.2));
                if query.is_empty() || t.whole.to_lowercase().contains(&query) {
                    rows.insert(0, ("", t.whole.clone(), String::new()));
                }
                let height = ROW * capacity.min(rows.len().max(1) as f32);
                if rows.is_empty() {
                    let (_, r) = ui.allocate_space(vec2(ui.available_width(), ROW));
                    label(
                        ui,
                        r.left_center() + vec2(12., 0.),
                        LEFT,
                        &t.no_results,
                        14.,
                        SUB,
                    );
                    return;
                }
                let mut scroll = ScrollArea::vertical()
                    .max_height(height)
                    .min_scrolled_height(ROW)
                    .auto_shrink([false, false]);
                if reset {
                    scroll = scroll.vertical_scroll_offset(0.);
                }
                scroll.show_rows(ui, ROW, rows.len(), |ui, range| {
                    for (key, caption, _) in &rows[range] {
                        let (_, r) = ui.allocate_space(vec2(ui.available_width(), ROW));
                        let current = *key == self.app;
                        if current {
                            fill(ui, r, 4, SELECTED);
                        }
                        let b = button(ui, ("log-item", key), r)
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if current {
                            glyph(
                                ui,
                                r.right_center() - vec2(18., 0.),
                                '\u{e73e}',
                                13.,
                                ACCENT,
                            );
                        }
                        let elided = app_text(
                            ui,
                            rect(r.left() + 12., r.top(), r.width() - 48., ROW),
                            caption,
                            key,
                            if current { ACCENT } else { TEXT },
                        );
                        if b.clicked() {
                            selected = Some((*key).to_owned());
                            ui.close();
                        }
                        if elided {
                            b.on_hover_text(caption);
                        }
                    }
                });
            });
        if let Some(key) = selected {
            self.filter.clear();
            if key != self.app {
                self.app = key;
                self.select();
                ui.ctx().request_repaint();
            }
        }
    }

    fn search(&mut self, ui: &mut Ui, t: &Text, opening: bool) -> bool {
        let (_, r) = ui.allocate_space(vec2(ui.available_width(), 40.));
        fill(ui, r, 5, SURFACE);
        let mut area = r;
        if !self.filter.is_empty() {
            area.max.x -= 40.;
        }
        let entry = ui.place(
            area,
            TextEdit::singleline(&mut self.filter)
                .id(Id::new("log-search"))
                .hint_text(RichText::new(&t.search_history).color(SUB))
                .font(FontId::proportional(15.))
                .margin(Margin {
                    left: 40,
                    right: 6,
                    top: 0,
                    bottom: 0,
                })
                .frame(false)
                .vertical_align(Align::Center)
                .min_size(area.size())
                .desired_width(f32::INFINITY),
        );
        let cleared = if !self.filter.is_empty() {
            let r = Rect::from_center_size(r.right_center() - vec2(20., 0.), vec2(36., 36.));
            let b = button(ui, "clear-log-search", r).on_hover_cursor(CursorIcon::PointingHand);
            glyph(
                ui,
                r.center(),
                '\u{e711}',
                14.,
                if b.hovered() { TEXT } else { SUB },
            );
            b.clicked()
        } else {
            false
        };
        if cleared {
            self.filter.clear();
        }
        if opening || cleared {
            entry.request_focus();
        }
        let color = if entry.has_focus() { ACCENT } else { FAINT };
        glyph(ui, r.left_center() + vec2(20., 0.), '\u{e721}', 15., color);
        stroke_box(ui, r, color);
        opening || cleared || entry.changed()
    }
}

const ROW: f32 = 36.;

fn app_text(ui: &Ui, r: Rect, caption: &str, exe: &str, color: Color32) -> bool {
    // When the whole label won't fit, reserve space for the executable.
    if !exe.is_empty() && caption != exe {
        let width = |s: &str| {
            ui.painter()
                .layout_no_wrap(s.to_owned(), FontId::proportional(14.), color)
                .size()
                .x
        };
        if width(caption) > r.width() {
            let suffix = format!(" — {exe}");
            let remaining = r.width() - width(&suffix);
            if remaining >= 36.
                && let Some(title) = caption.strip_suffix(&suffix)
            {
                table::cell_text(
                    ui,
                    rect(r.left(), r.top(), remaining, r.height()),
                    title,
                    false,
                    color,
                );
                table::cell_text(ui, r, &suffix, true, color);
            } else {
                table::cell_text(ui, r, exe, false, color);
            }
            return true;
        }
    }
    table::cell_text(ui, r, caption, false, color)
}

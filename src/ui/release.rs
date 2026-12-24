use super::*;
use crate::updates;

#[derive(Default)]
pub(super) enum Check {
    #[default]
    Idle,
    Waiting(mpsc::Receiver<Result<Option<String>, ()>>),
    Current,
    Available(String),
    Failed,
}

impl Check {
    pub(super) fn poll(&mut self) {
        if let Self::Waiting(rx) = self {
            *self = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return,
                Ok(Ok(Some(tag))) => Self::Available(tag),
                Ok(Ok(None)) => Self::Current,
                _ => Self::Failed,
            };
        }
    }

    fn begin(&mut self, ctx: Context) {
        let (send, receive) = mpsc::channel();
        *self = Self::Waiting(receive);
        std::thread::spawn(move || {
            let _ = send.send(updates::check());
            ctx.request_repaint();
        });
    }
}

impl App {
    pub(super) fn release_row(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.locale.text();
        fill(ui, r, 4, FRAME);
        let x = r.left() + 16.;
        let y = r.center().y;
        bold(
            ui,
            pos2(x, y - 11.),
            concat!("Dispatcher ", env!("CARGO_PKG_VERSION")),
            15.,
        );
        let (text, color) = match &self.update {
            Check::Idle => (t.release_hint.clone(), SUB),
            Check::Waiting(_) => (t.checking.clone(), SUB),
            Check::Current => (t.current_release.clone(), ACCENT),
            Check::Available(tag) => (t.available_release.replace("{tag}", tag), ACCENT),
            Check::Failed => (t.check_error.clone(), actions::DANGER),
        };
        let field = rect(r.right() - 214., y - 17., 202., 34.);
        let note = rect(x, y + 1., field.left() - x - 18., 22.);
        if table::cell_text(ui, note, &text, false, color) {
            ui.interact(note, Id::new("release-status"), Sense::hover())
                .on_hover_text(text);
        }
        let busy = matches!(self.update, Check::Waiting(_));
        let available = matches!(self.update, Check::Available(_));
        let color = if busy { FAINT } else { ACCENT };
        let id = if available {
            "open-release"
        } else {
            "check-updates"
        };
        let action = if busy {
            ui.interact(field, Id::new(id), Sense::hover())
        } else {
            button(ui, id, field)
        };
        stroke_box(ui, field, color);
        if action.has_focus() {
            stroke_box(ui, field.expand(2.), TEXT);
        }
        let icon = field.left_center() + vec2(18., 0.);
        if busy {
            let mut spinner = ui.new_child(
                UiBuilder::new().max_rect(Rect::from_center_size(icon, Vec2::splat(18.))),
            );
            spinner.add(Spinner::new().size(16.).color(ACCENT));
        } else {
            glyph(
                ui,
                icon,
                if available { '\u{e8a7}' } else { '\u{e72c}' },
                15.,
                color,
            );
        }
        let caption = if available {
            &t.open_release
        } else {
            &t.check_updates
        };
        let elided = table::cell_text(
            ui,
            rect(field.left() + 34., field.top(), field.width() - 40., 34.),
            caption,
            false,
            if busy { SUB } else { TEXT },
        );
        if !busy && action.clicked() {
            if let Check::Available(tag) = &self.update {
                ui.ctx()
                    .open_url(OpenUrl::new_tab(updates::release_url(tag)));
            } else {
                self.update.begin(ui.ctx().clone());
            }
        }
        if elided {
            action.on_hover_text(caption);
        }
    }
}

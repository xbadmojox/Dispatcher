use super::actions::DANGER;
use super::*;
use crate::{
    control::{Change, Command, Mode},
    monitor::{Service, Startup},
};

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Entry {
    Login(Startup),
    Service(Service),
}

#[derive(Default)]
pub(super) struct Management {
    pub selected: Option<Entry>,
    pub menu: Option<Pos2>,
    pub confirm: Option<Change>,
    pub busy: bool,
    pub submitted: Option<Change>,
}

pub(super) fn mode_text(t: &Text, mode: Option<Mode>) -> &str {
    match mode {
        Some(Mode::Auto) => &t.automatic,
        Some(Mode::Manual) => &t.on_demand,
        Some(Mode::Disabled) => &t.svc_disabled,
        None => "—",
    }
}

struct Action<'a> {
    caption: &'a str,
    heading: &'a str,
    effect: &'a str,
    danger: bool,
    id: &'static str,
    icon: char,
}

fn describe<'a>(change: &Change, t: &'a Text) -> Action<'a> {
    use Command::*;
    let (caption, heading, effect, danger, id, icon) = match change {
        Change::Login(e) if e.enabled == Some(false) => (
            &t.enable_entry,
            &t.enable_login,
            &t.login_on_note,
            false,
            "enable-login",
            '\u{e73e}',
        ),
        Change::Login(_) => (
            &t.disable_entry,
            &t.disable_login,
            &t.login_off_note,
            true,
            "disable-login",
            '\u{e733}',
        ),
        Change::Service(_, Start) => (
            &t.start_service,
            &t.start_title,
            &t.start_note,
            false,
            "start-service",
            '\u{e768}',
        ),
        Change::Service(_, Stop) => (
            &t.stop_service,
            &t.stop_title,
            &t.stop_note,
            true,
            "stop-service",
            '\u{e71a}',
        ),
        Change::Service(_, Configure(Mode::Auto)) => (
            &t.automatic,
            &t.change_title,
            &t.auto_note,
            false,
            "auto-service",
            '\u{e895}',
        ),
        Change::Service(_, Configure(Mode::Manual)) => (
            &t.on_demand,
            &t.change_title,
            &t.manual_note,
            false,
            "manual-service",
            '\u{e8b0}',
        ),
        Change::Service(_, Configure(Mode::Disabled)) => (
            &t.disable_service,
            &t.disable_title,
            &t.disable_note,
            true,
            "disable-service",
            '\u{e733}',
        ),
    };
    Action {
        caption,
        heading,
        effect,
        danger,
        id,
        icon,
    }
}

impl App {
    pub(super) fn manage_button(&mut self, ui: &Ui, r: Rect, size: f32) {
        let t = self.locale.text();
        let m = &mut self.management;
        let mut reason = None;
        let service_tab = self.view.current == 5;
        let (caption, icon, mut color) = match &m.selected {
            Some(Entry::Login(e)) => {
                if e.enabled.is_none() {
                    reason = Some(&t.unknown_entry);
                }
                if e.enabled == Some(false) {
                    (&t.enable_entry, '\u{e73e}', ACCENT)
                } else {
                    (&t.disable_entry, '\u{e733}', DANGER)
                }
            }
            Some(Entry::Service(s)) => {
                if !s.commands().iter().any(|cmd| s.allows(*cmd)) {
                    reason = Some(&t.svc_blocked);
                }
                (&t.manage, '\u{e713}', ACCENT)
            }
            None => {
                reason = Some(&t.select_entry);
                if service_tab {
                    (&t.manage, '\u{e713}', FAINT)
                } else {
                    (&t.disable_entry, '\u{e733}', FAINT)
                }
            }
        };
        let busy = m.busy || self.ending;
        if busy {
            reason = Some(&t.applying);
        }
        if let Some(reason) = reason {
            color = FAINT;
            ui.interact(r, Id::new("manage"), Sense::hover())
                .on_hover_text(reason);
        } else {
            let response = button(ui, "manage", r);
            if response.has_focus() {
                stroke_box(ui, r.expand(2.), TEXT);
            }
            if response.clicked() {
                self.more = false;
                match &m.selected {
                    Some(Entry::Login(e)) => m.confirm = Some(Change::Login(e.clone())),
                    Some(Entry::Service(_)) => {
                        m.menu = if m.menu.is_some() {
                            None
                        } else {
                            Some(r.left_bottom() + vec2(0., 4.))
                        }
                    }
                    None => {}
                }
                ui.ctx().request_repaint();
            }
        }
        stroke_box(ui, r, if reason.is_some() { DIVIDER } else { color });
        glyph(ui, r.left_center() + vec2(18., 0.), icon, 15., color);
        label(
            ui,
            r.left_center() + vec2(35., -1.),
            LEFT,
            if busy { &t.applying } else { caption },
            size,
            color,
        );
        if service_tab && !busy {
            glyph(ui, r.right_center() - vec2(17., 0.), '\u{e70d}', 12., color);
        }
    }

    pub(super) fn manage_actions(&mut self, ctx: &Context) {
        let m = &mut self.management;
        let t = self.locale.text();
        if self.error.is_some() || m.busy || self.ending || m.confirm.is_some() {
            m.menu = None;
        }
        if let (Some(pos), Some(entry)) = (m.menu, &m.selected) {
            let (change, close) = menu(ctx, pos, entry, t);
            if close || change.is_some() {
                m.menu = None;
                m.confirm = change;
                ctx.request_repaint();
            }
        }
        if let Some(change) = &m.confirm
            && let Some(apply) = confirm(ctx, change, t, &self.data)
        {
            if apply {
                m.submitted = Some(change.clone());
                if self.request.try_send(Job::Change(change.clone())).is_ok() {
                    m.busy = true;
                    self.pending = true;
                } else {
                    self.error = Some(Problem::Control(crate::control::Failure::Windows(1)));
                }
            }
            m.confirm = None;
            ctx.request_repaint();
        }
    }
}

pub(super) fn error_dialog(ctx: &Context, change: &Change, t: &Text, message: &str) -> bool {
    let caption = describe(change, t).caption;
    let name = match change {
        Change::Login(e) => &e.name,
        Change::Service(s, _) => &s.name,
    };
    let dialog = Modal::new(Id::new("manage-error"))
        .frame(
            Frame::popup(&ctx.style())
                .fill(FRAME)
                .corner_radius(10)
                .inner_margin(22)
                .stroke(Stroke::new(1_f32, DIVIDER)),
        )
        .backdrop_color(Color32::from_black_alpha(152))
        .show(ctx, |ui| {
            ui.set_width(410.);
            let title = format!("{caption} · {name}");
            ui.add(Label::new(RichText::new(&title).size(17.).strong()).truncate())
                .on_hover_text(title);
            ui.add_space(12.);
            ui.add(Label::new(RichText::new(message).size(15.).color(SUB)).wrap());
            ui.add_space(20.);
            let (_, row) = ui.allocate_space(vec2(410., 36.));
            let close = button(
                ui,
                "dismiss-control",
                rect(row.right() - 165., row.top(), 165., 36.),
            );
            close.request_focus();
            stroke_box(ui, close.rect, ACCENT);
            label(ui, close.rect.center(), CENTER, &t.close, 15., TEXT);
            close.clicked()
        });
    dialog.inner || dialog.should_close()
}

fn menu(ctx: &Context, anchor: Pos2, entry: &Entry, t: &Text) -> (Option<Change>, bool) {
    let choices: Vec<_> = match entry {
        Entry::Login(e) => vec![Change::Login(e.clone())],
        Entry::Service(s) => s
            .commands()
            .map(|cmd| Change::Service(s.clone(), cmd))
            .into(),
    };
    let size = vec2(236., if choices.len() == 1 { 46. } else { 182. });
    let screen = ctx.content_rect().shrink(6.);
    let origin = anchor.clamp(screen.min, screen.max - size);
    let response=Area::new(Id::new("manage-menu")).order(Order::Foreground).fixed_pos(origin)
        .default_size(size).fade_in(false).movable(false).show(ctx,|ui|{
            let (_,panel)=ui.allocate_space(size);
            fill(ui,panel,7,FRAME);
            stroke_box(ui,panel,Color32::from_rgb(77,87,100));
            let x=panel.left()+6.;
            let mut y=panel.top()+6.;
            let mut selected=None;
            for (i,change) in choices.into_iter().enumerate(){
                if i==1{
                    fill(ui,rect(x+5.,y+4.,size.x-22.,1.),0,DIVIDER);
                    label(ui,pos2(x+10.,y+19.),LEFT,&t.start_type,13.,SUB);
                    y+=34.;
                }
                let current=matches!(&change,Change::Service(s,Command::Configure(new)) if s.config.mode==Some(*new));
                let a=describe(&change,t);
                let r=rect(x,y,size.x-12.,34.);
                let (color,icon)=if current {
                    fill(ui,r,4,SELECTED);
                    (ACCENT,'\u{e73e}')
                }else if change.available(){
                    if button(ui,a.id,r).clicked(){selected=Some(change.clone());}
                    (if a.danger{DANGER}else{TEXT},a.icon)
                }else{
                    ui.interact(r,Id::new(a.id),Sense::hover()).on_hover_text(match entry{
                        Entry::Login(_)=>&t.unknown_entry,Entry::Service(_)=>&t.svc_blocked
                    });
                    (FAINT,a.icon)
                };
                glyph(ui,r.left_center()+vec2(18.,0.),icon,15.,color);
                let caption=if current && a.danger {&t.svc_disabled}else{a.caption};
                table::cell_text(ui,rect(x+38.,y,r.width()-44.,34.),caption,false,color);
                y+=34.;
            }
            selected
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

fn confirm(ctx: &Context, change: &Change, t: &Text, data: &Snapshot) -> Option<bool> {
    let a = describe(change, t);
    let color = if a.danger { DANGER } else { ACCENT };
    let (name, details) = match change {
        Change::Login(e) => {
            let scope = if e.personal { &t.personal } else { &t.shared };
            let source = if e.source == "StartupFolder" {
                &t.folder
            } else {
                e.source
            };
            let name = data
                .startup
                .iter()
                .find(|app| &app.item == e)
                .map_or_else(|| e.name.clone(), |app| app.caption());
            (name, format!("{scope} · {source}"))
        }
        Change::Service(s, _) => (
            format!("{} ({})", s.display, s.name),
            format!(
                "{} · {}",
                t.service_status(&s.state),
                mode_text(t, s.config.mode)
            ),
        ),
    };
    let modal = Modal::new(Id::new("confirm-change-dialog"))
        .frame(
            Frame::popup(&ctx.style())
                .fill(FRAME)
                .corner_radius(10)
                .inner_margin(22)
                .stroke(Stroke::new(1_f32, Color32::from_rgb(77, 87, 100))),
        )
        .backdrop_color(Color32::from_black_alpha(152))
        .show(ctx, |ui| {
            ui.set_width(430.);
            let (_, header) = ui.allocate_space(vec2(430., 32.));
            glyph(
                ui,
                header.left_center() + vec2(11., 0.),
                if a.danger { '\u{e7ba}' } else { a.icon },
                20.,
                color,
            );
            bold(ui, header.left_center() + vec2(34., -1.), a.heading, 19.);
            ui.add_space(12.);
            ui.add(Label::new(RichText::new(&name).size(16.)).truncate())
                .on_hover_text(name);
            ui.add_space(4.);
            ui.label(RichText::new(details).size(14.).color(SUB));
            ui.add_space(14.);
            ui.add(Label::new(RichText::new(a.effect).size(15.)).wrap());
            if matches!(change,Change::Login(e) if !e.personal) {
                ui.add_space(6.);
                ui.label(RichText::new(&t.all_users).size(14.).color(SUB));
            }
            ui.add_space(22.);
            let (_, row) = ui.allocate_space(vec2(430., 36.));
            let cancel = button(ui, "cancel-change", rect(row.left(), row.top(), 208., 36.));
            if ui.memory(|m| m.focused() != Some(Id::new("apply-change"))) {
                cancel.request_focus();
            }
            stroke_box(
                ui,
                cancel.rect,
                if cancel.has_focus() { ACCENT } else { DIVIDER },
            );
            label(ui, cancel.rect.center(), CENTER, &t.cancel, 15., TEXT);
            let yes = button(
                ui,
                "apply-change",
                rect(row.right() - 210., row.top(), 210., 36.),
            );
            fill(
                ui,
                yes.rect,
                5,
                if yes.hovered() {
                    color.gamma_multiply(0.85)
                } else {
                    color
                },
            );
            if yes.has_focus() {
                stroke_box(ui, yes.rect.expand(2.), TEXT);
            }
            strong(ui, yes.rect.center(), CENTER, a.caption, 15., SURFACE);
            (cancel.clicked(), yes.clicked())
        });
    if modal.should_close() || modal.inner.0 {
        Some(false)
    } else {
        modal.inner.1.then_some(true)
    }
}

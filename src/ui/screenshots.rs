//! Optional local UI review run. Captures only this application's framebuffer.
use super::*;

#[derive(Default)]
pub(super) struct Shots {
    pub(super) frame: usize,
    requested: bool,
    staged: f64,
    waiting: Option<mpsc::Sender<Result<Option<String>, ()>>>,
}

impl App {
    pub(super) fn capture(&mut self, ctx: &Context) {
        let controls = std::env::args().any(|arg| arg == "--controls");
        if self.history.points.len() < if controls { 3 } else { 8 } {
            return;
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        let variant = if self.locale.selected() == "en" {
            "en"
        } else {
            "ru"
        };
        let dir = format!("target/ui/{variant}/{}", ctx.content_rect().width().round());
        if controls {
            self.capture_controls(ctx, shot, &dir);
            return;
        }
        if let Some(pic) = shot {
            std::fs::create_dir_all(&dir).unwrap();
            image::save_buffer(
                format!("{dir}/{}.png", self.shots.frame),
                pic.as_raw(),
                pic.width() as u32,
                pic.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            self.shots.frame += 1;
            self.shots.requested = false;
            match self.shots.frame {
                1..=6 => self.view.open(self.shots.frame),
                7 => {
                    self.view.open(0);
                    self.view.query = "dispecher.no-match".into();
                }
                8 => {
                    self.view.query.clear();
                    self.view.sort_by(3, true);
                    if let Some(g) = crate::model::groups(&self.data.processes, "", self.view.sort)
                        .iter()
                        .find(|g| g.members.len() > 1)
                    {
                        let p = g.members[0];
                        self.view.selected = format!("{}:{}", p.exe, p.path.display());
                        self.view.expanded.insert(self.view.selected.clone());
                    }
                }
                9..=11 => {
                    self.view.open(1);
                    self.resource = self.shots.frame - 8;
                }
                12 => {
                    self.view.open(0);
                    self.view.expanded.clear();
                    self.view.toggle_section(crate::model::Section::Background);
                    self.view.toggle_section(crate::model::Section::Apps);
                }
                13 => self.view.toggle_windows(),
                14 => {
                    self.view.toggle_windows();
                    self.view.collapsed.clear();
                    self.view.sort_by(2, true);
                    if let Some(g) =
                        crate::model::groups(&self.data.processes, "", self.view.sort).first()
                    {
                        let p = g.members[0];
                        self.view.selected = format!("{}:{}", p.exe, p.path.display());
                    }
                }
                15 => {
                    self.view.open(0);
                    self.view.query = "nvidia".into();
                }
                16 => {
                    self.view.query.clear();
                    self.rate = 3;
                    self.more = true;
                    ctx.request_repaint();
                    return;
                }
                17 => {
                    self.more = false;
                    ctx.request_repaint();
                    return;
                }
                18 => {
                    // This staged menu bypasses the pointer press that normally clears focus.
                    ctx.memory_mut(|mem| mem.surrender_focus(Id::new(("nav", 1_usize))));
                    self.view.open(0);
                    self.preview_menu(pos2(288., 268.), true);
                    ctx.request_repaint();
                    return;
                }
                19 | 22 => {
                    self.process_menu = None;
                    self.confirmation.clone_from(&self.selection);
                    ctx.request_repaint();
                    return;
                }
                20 | 21 | 23 => {
                    self.confirmation = None;
                    self.view.open(4);
                    let pid = match self.shots.frame {
                        20 => Some(std::process::id()),
                        21 => self
                            .data
                            .processes
                            .iter()
                            .find(|p| p.can_end && p.window)
                            .map(|p| p.pid),
                        _ => self
                            .data
                            .services
                            .iter()
                            .find(|s| s.name == "RpcSs")
                            .map(|s| s.pid),
                    };
                    self.view.query = pid.unwrap_or(std::process::id()).to_string();
                    self.preview_menu(pos2(ctx.content_rect().right() - 16., 207.), false);
                    ctx.request_repaint();
                    return;
                }
                24 => {
                    self.process_menu = None;
                    self.view.open(6);
                    Popup::open_id(ctx, Id::new("language-popup"));
                    ctx.request_repaint();
                    return;
                }
                25 => {
                    self.view.open(0);
                    self.view.sort_by(5, true);
                    ctx.request_repaint();
                    return;
                }
                26 => {
                    self.error = Some(Problem::Changed(1234));
                    ctx.request_repaint();
                    return;
                }
                _ => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
        }
        if matches!(self.shots.frame, 19 | 22) {
            ctx.input_mut(|input| input.focused = true);
        }
        if self.shots.frame == 17 {
            // Model focus throughout capture without activating the OS window.
            ctx.input_mut(|input| input.focused = true);
            ctx.memory_mut(|mem| mem.request_focus(Id::new(("nav", 1_usize))));
        }
        if !self.shots.requested {
            self.shots.requested = true;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint();
    }
}

impl App {
    // All operations are staged for review. The screenshot build ignores physical input.
    fn capture_controls(
        &mut self,
        ctx: &Context,
        shot: Option<std::sync::Arc<ColorImage>>,
        dir: &str,
    ) {
        use crate::control::{Change, Command, Mode};
        use manage::Entry;
        use release::Check;
        let dir = format!("{dir}/controls");
        if self.shots.frame == 0 && std::env::args().any(|arg| arg == "--ranking") {
            self.shots.frame = 17;
        }
        if self.shots.frame == 0 && std::env::args().any(|arg| arg == "--power") {
            self.shots.frame = 28;
        }
        if self.shots.frame == 0 && std::env::args().any(|arg| arg == "--picker") {
            self.shots.frame = 38;
        }
        if let Some(pic) = shot {
            std::fs::create_dir_all(&dir).unwrap();
            image::save_buffer(
                format!("{dir}/{}.png", self.shots.frame),
                pic.as_raw(),
                pic.width() as u32,
                pic.height() as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
            self.shots.frame += 1;
            self.shots.requested = false;
        }
        ctx.input_mut(|input| input.focused = true);
        if !self.shots.requested {
            self.shots.staged = ctx.input(|i| i.time);
            self.management = Default::default();
            self.error = None;
            let frame = self.shots.frame;
            self.log.stage(frame, ctx);
            match frame {
                17..=25 | 28..=42 => self.view.open(7),
                26..=27 => self.view.open(0),
                0..=4 => {
                    self.view.open(6);
                    self.update = match frame {
                        1 => {
                            let (tx, rx) = mpsc::channel();
                            self.shots.waiting = Some(tx);
                            Check::Waiting(rx)
                        }
                        2 => Check::Current,
                        3 => Check::Failed,
                        4 => Check::Available("v0.3.0".into()),
                        _ => Check::Idle,
                    };
                }
                5..=8 => {
                    self.view.open(3);
                    if let Some(e) = self
                        .data
                        .startup
                        .iter()
                        .map(|app| &app.item)
                        .filter(|e| e.enabled == Some(frame < 7))
                        .min_by_key(|e| e.name.to_lowercase())
                    {
                        self.view.selected = format!("{}|{}|{}", e.name, e.personal, e.source);
                        self.management.selected = Some(Entry::Login(e.clone()));
                        if frame % 2 == 1 {
                            self.management.menu = Some(pos2(177., 231.));
                        } else {
                            self.management.confirm = Some(Change::Login(e.clone()));
                        }
                    }
                }
                9..=16 => {
                    self.view.open(5);
                    let command = match frame {
                        11 => Command::Stop,
                        12 | 13 => Command::Start,
                        15 => Command::Configure(Mode::Manual),
                        _ => Command::Configure(Mode::Disabled),
                    };
                    if let Some(s) = self.data.services.iter().find(|s| match frame {
                        14 => s.name == "RpcSs",
                        15 => s.config.mode == Some(Mode::Disabled) && s.allows(command),
                        _ => {
                            s.allows(command)
                                && (frame == 12 || frame == 13 || s.allows(Command::Stop))
                        }
                    }) {
                        self.view.query = s.name.clone();
                        self.view.selected = s.name.clone();
                        self.management.selected = Some(Entry::Service(s.clone()));
                        if matches!(frame, 9 | 12 | 14) {
                            self.management.menu = Some(if frame == 9 {
                                pos2(150., 144.)
                            } else {
                                pos2(ctx.content_rect().right() - 5., 220.)
                            });
                        } else if frame == 16 {
                            self.management.submitted = Some(Change::Service(s.clone(), command));
                            self.error =
                                Some(Problem::Control(crate::control::Failure::Windows(5)));
                        } else {
                            self.management.confirm = Some(Change::Service(s.clone(), command));
                        }
                    }
                }
                _ => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
            }
            self.shots.requested = true;
        } else if ctx.input(|i| i.time) - self.shots.staged > 0.32 {
            // One outstanding capture. A duplicate would consume the next staged state.
            self.shots.staged = f64::INFINITY;
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        ctx.request_repaint();
    }
}

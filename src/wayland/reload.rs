//! One short-lived worker, at most one trailing read and a bounded set of
//! pending datagrams. A reply acknowledges publication, never just scheduling.
use super::{App, Config, Module, Result};
use crate::{ipc::Reply, render::Refresh};
use smithay_client_toolkit::reexports::calloop::ping::Ping;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type Candidate = Result<(Config, Refresh)>;

pub(super) struct Reload {
    wake: Ping,
    pending: Option<Receiver<Candidate>>,
    replies: Vec<Reply>,
    again: bool,
}

impl Reload {
    pub fn new(wake: Ping) -> Self {
        Self {
            wake,
            pending: None,
            replies: Vec::new(),
            again: false,
        }
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
}

impl App {
    pub(super) fn request_reload(&mut self, reply: Option<Reply>) {
        let job = &mut self.reload;
        if let Some(reply) = reply {
            if job.replies.len() >= 32 {
                reply.send(Err("busy".into()));
                return;
            }
            job.replies.push(reply);
        }
        if job.busy() {
            job.again = true;
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let path = self.config.clone();
        let optional = self.optional;
        let old = self.shell.cfg.theme.clone();
        let cover = self.renderer.fallback();
        let icons = self.icons;
        let wake = job.wake.clone();
        let worker = std::thread::Builder::new()
            .name("ses-reload".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(|| -> Candidate {
                    let selected = if optional {
                        Config::default_path().unwrap_or(path)
                    } else {
                        path
                    };
                    let cfg = Config::load(&selected, optional)?;
                    let refresh = Refresh::prepare(&old, &cfg.theme, icons, cover)?;
                    Ok((cfg, refresh))
                })
                .unwrap_or_else(|_| Err("configuration worker failed".into()));
                let _ = tx.send(result);
                wake.ping();
            });
        if worker.is_ok() {
            job.pending = Some(rx);
        } else {
            self.publish_reload(Err("cannot start configuration worker".into()));
        }
    }

    pub(super) fn finish_reload(&mut self) {
        let Some(receiver) = &self.reload.pending else {
            return;
        };
        let candidate = match receiver.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("configuration worker stopped".into()),
        };
        self.reload.pending = None;
        if std::mem::take(&mut self.reload.again) {
            // A rename or another explicit request arrived during the read.
            // Do not publish an obsolete configuration even transiently.
            self.request_reload(None);
        } else {
            self.publish_reload(candidate);
        }
    }

    fn publish_reload(&mut self, candidate: Candidate) {
        let result = match candidate {
            Ok((cfg, refresh)) => {
                if self.failure.take().is_some() {
                    self.dirty = true;
                }
                self.apply_config(cfg, refresh);
                self.stats.reloads += 1;
                Ok(self.panel_status())
            }
            Err(error) => {
                self.stats.rejected += 1;
                // Only surface sanitized validation diagnostics, never an OS path or a source line.
                let detail = error
                    .split_once(": ")
                    .map(|(_, msg)| msg)
                    .filter(|msg| msg.starts_with("line ") || msg.starts_with("TOML parse error"))
                    .unwrap_or("Check the file with ses check-config");
                self.failure = Some((
                    std::time::Instant::now() + std::time::Duration::from_secs(5),
                    detail.chars().take(150).collect(),
                ));
                self.dirty = true;
                // Raw parser diagnostics may include private TOML source.
                if self.reload.replies.is_empty() {
                    eprintln!("ses: configuration rejected, keeping previous settings");
                }
                Err(error)
            }
        };
        for reply in self.reload.replies.drain(..) {
            reply.send(result.clone());
        }
    }

    fn apply_config(&mut self, cfg: Config, refresh: Refresh) {
        if refresh.fonts_changed || refresh.cover_changed {
            self.stats.font_reloads += u64::from(refresh.fonts_changed);
            self.stats.cover_changes += u64::from(refresh.cover_changed);
            for screen in &mut self.screens {
                for surface in screen.layers_mut() {
                    surface.invalidate_assets(refresh.fonts_changed);
                }
            }
            self.dirty = true;
        }
        if self.shell.cfg.resolved.warnings != cfg.resolved.warnings {
            cfg.warn();
        }
        self.renderer.apply(refresh);
        // An explicit reload also refreshes same-path assets, even when
        // settings changed. Automatic palette reloads keep decoded pixels.
        if !self.reload.replies.is_empty() && cfg.enabled(Module::Wallpaper) {
            self.wallpapers.reload();
            self.dirty = true;
        }
        if self.shell.cfg != cfg {
            if self.shell.cfg.osd != cfg.osd || !cfg.enabled(Module::Osd) {
                self.osd = None;
            }
            self.next_minute = None;
            let epoch = self.shell.editor_epoch;
            self.shell.reload(cfg);
            if epoch != self.shell.editor_epoch {
                self.clear_input();
            } else {
                self.hover = None;
                self.drag = None;
            }
            for layer in self.screens.iter_mut().flat_map(super::Screen::layers_mut) {
                layer.stale_targets = true;
            }
            self.dirty = true;
        }
    }
}

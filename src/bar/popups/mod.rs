//! Popups beside the bar: placement and tooltips.

pub(in crate::bar) mod menu;
pub(in crate::bar) mod peek;
pub(in crate::bar) mod shelf;
pub(in crate::bar) mod tray;
pub(in crate::bar) mod window;

use super::*;

impl Bar {
    pub(in crate::bar) fn popup_rect(&self, center: f32, w: f32, h: f32) -> RECT {
        let s = self.scale();
        let (w, h) = ((w * s).round() as i32, (h * s).round() as i32);
        let (margin, gap) = ((8.0 * s) as i32, (POPUP_GAP * s).round() as i32);
        let v = self.view_at(0.0);
        let along = ((v.origin + center * v.zoom) * s).round() as i32;
        let (top, bottom) = self.styles.look.body();
        let (outer, inner) = (((v.top + top * v.zoom) * s).round() as i32, ((v.top + bottom * v.zoom) * s).round() as i32);
        let (m, win) = (&self.place.monitor, &self.win);
        let fit = |c: i32, lo: i32, hi: i32, len: i32| (c - len / 2).clamp(lo + margin, (hi - margin - len).max(lo + margin));
        match self.place.edge {
            Edge::Bottom | Edge::Top => {
                let x = fit(win.left + along, m.left, m.right, w);
                let y = if self.place.edge == Edge::Bottom { win.top + outer - gap - h } else { win.top + inner + gap };
                RECT { left: x, top: y, right: x + w, bottom: y + h }
            }
            Edge::Left | Edge::Right => {
                let y = fit(win.top + along, m.top, m.bottom, h);
                let x = if self.place.edge == Edge::Right { win.left + outer - gap - w } else { win.left + inner + gap };
                RECT { left: x, top: y, right: x + w, bottom: y + h }
            }
        }
    }

    pub(in crate::bar) fn popup_room(&self) -> f32 {
        let m = &self.place.monitor;
        let wide = (m.right - m.left) as f32 / self.scale() - 16.0;
        if self.vertical() { wide - (self.place.margin + self.place.thick * self.zoom.get() + POPUP_GAP) } else { wide }
    }

    pub(in crate::bar) fn tip_text(&self, hit: Hit) -> Option<String> {
        let pct = paint::percent;
        Some(match hit {
            Hit::Start => t("Démarrer").into(),
            Hit::MusicArt if self.vertical() || !self.styles.music_hover => {
                self.music().map(|n| if n.artist.is_empty() { n.title.clone() } else { format!("{} · {}", n.title, n.artist) })?
            }
            Hit::SoundIcon if self.vertical() => {
                let name = if self.device_name.is_empty() { t("Son") } else { &self.device_name };
                format!("{name} · {}", if self.muted { t("muet").into() } else { pct(self.level * 100.0) })
            }
            Hit::MusicArt | Hit::MusicInfo | Hit::Prev | Hit::Play | Hit::Next | Hit::SoundIcon | Hit::SoundMenu | Hit::Volume => {
                return None;
            }
            Hit::App(i) => self.list.apps.get(i)?.name.clone(),
            Hit::Clock => paint::date(&unsafe { GetLocalTime() }, true, true),
            Hit::Usage => {
                let all: Vec<String> =
                    self.styles.metrics.iter().zip(self.live.metrics).filter_map(|(m, v)| Some(m.as_ref()?.text(v))).collect();
                if all.is_empty() { t("Utilisation").into() } else { all.join(" · ") }
            }
            Hit::ControlCenter => t("Centre de contrôle").into(),
            Hit::Desktop => t("Afficher le bureau").into(),
            Hit::Battery => {
                let b = self.live.battery?;
                let state = t(if b.charging {
                    "en charge"
                } else if b.ac {
                    "sur secteur"
                } else {
                    "sur batterie"
                });
                format!("{} · {} · {state}", t("Batterie"), pct(b.percent as f32))
            }
            Hit::Network => {
                let traffic = self.live.traffic;
                let link = match traffic.link {
                    status::Link::Wifi => "Wi-Fi",
                    status::Link::Ethernet => "Ethernet",
                    status::Link::None => return Some(t("Pas de connexion").into()),
                };
                format!("{link} · ↓ {} · ↑ {}", paint::rate(traffic.down, false), paint::rate(traffic.up, false))
            }
            Hit::Disk => {
                let d = self.styles.drive;
                let drive = format!("{d}:");
                match self.live.disk {
                    Some((free, total)) => {
                        paint::fill_in(t("Disque {} · {} libres sur {}"), &[&drive, &paint::bytes(free), &paint::bytes(total)])
                    }
                    None => paint::fill_in(t("Disque {} introuvable"), &[&drive]),
                }
            }
            Hit::Timer => self.pomodoro.view(&self.styles).tip(),
            Hit::WorldClock => {
                let z = self.zone.as_ref().and_then(Zone::now)?;
                format!("{} · {} {}", self.styles.zone_label, paint::weekday(&z), self.live.world.0)
            }
            Hit::Keyboard => format!("{} · {}", self.live.keyboard.2, t("clic : changer de clavier")),
            Hit::Notifications => match self.live.notifications {
                Some(n) if n > 0 => paint::fill_in(t("{} notifications"), &[&n.to_string()]),
                Some(_) => t("Aucune notification").into(),
                None => t("Centre de notifications").into(),
            },
            Hit::Weather => {
                let w = self.live.weather.as_ref()?;
                let Some(temp) = w.temp else { return Some(t("Météo indisponible").into()) };
                let deg = |v: f32| format!("{}°", v.round() as i32);
                let mut parts: Vec<String> = Vec::new();
                if !w.place.is_empty() {
                    parts.push(w.place.clone());
                }
                parts.push(format!("{} {}", paint::conditions(w.code), deg(temp)));
                if let (Some(lo), Some(hi)) = (w.min, w.max) {
                    parts.push(format!("{} / {}", deg(lo), deg(hi)));
                }
                parts.join(" · ")
            }
            Hit::Search => t("Rechercher").into(),
            Hit::AddFolder => t("Épingler un dossier").into(),
            Hit::Tray => t("Tâches de fond").into(),
            Hit::Folder(i) => self.folders.get(i)?.name.clone(),
            Hit::Trash => t(if self.trash_full { "Corbeille" } else { "Corbeille (vide)" }).into(),
        })
    }

    pub(in crate::bar) fn show_tip(&mut self) {
        let Some(hit) = self.hover else { return };
        let busy = self.menu.is_some() || self.peek.is_some() || self.center.is_some() || self.start.is_some();
        if self.pressed.is_some() || self.dragging || self.pin_drag.is_some() || busy {
            return;
        }
        let Some(text) = self.tip_text(hit) else { return };
        let w = (self.painter.measure(&text, false) + 24.0).max(40.0);
        let rect = self.popup_rect(self.hit_center(hit), w, TIP_H);
        let s = self.scale();
        self.tip.show(rect, 8.0 * s, s, self.place.edge);
        let painter = &mut self.painter;
        self.tip.draw(self.place.dpi, |ctx| painter.paint_tooltip(ctx, &text, w));
    }

    pub(in crate::bar) fn hide_tip(&mut self) {
        unsafe { _ = KillTimer(Some(self.hwnd), TIMER_TIP) };
        if self.tip.shown {
            self.tip.hide();
            self.tip_left = Some(Instant::now());
        }
    }
}

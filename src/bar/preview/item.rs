//! One item drawn alone (thumbnails), and the preview's sample readings.

use super::*;

impl Preview {
    #[allow(dead_code)]
    pub fn paint_item(&mut self, ctx: &ID2D1DeviceContext, item: Item, rect: D2D_RECT_F, cfg: Option<&Config>) {
        if !self.ensure_painter(ctx) {
            return;
        }
        let config = cfg.unwrap_or(&self.config).clone();
        let styles = if cfg.is_some() { Styles::new(&config) } else { self.styles.clone() };
        let px = (self.icon_base as f32 * styles.look.icon / 28.0).ceil() as u32;
        let own = self.start_pic.as_ref().is_some_and(|(p, _, x, _)| *p == styles.start_image && *x == px);
        if cfg.is_some() && !own {
            self.thumb_pic = start_picture(self.thumb_pic.take(), &styles, px);
        }
        let live = if cfg.is_some() { sample(&styles, self.zone.as_ref()) } else { self.live.clone() };
        let v = self.edge.vertical();
        let clock = item == Item::Clock;
        let one = Config { layout: if clock { vec![Item::Clock] } else { vec![Item::Clock, item] }, ..config.clone() };
        let apps: Vec<Key> = self.apps.iter().take(3).cloned().collect();
        let [_, row] = rows(&one, &styles, &apps, &self.folders, |w| width_of(&styles, v, w));
        let half = if clock { styles.clock_width(v) / 2.0 } else { 0.0 };
        let mut scene = Scene::new(2.0 * half);
        scene.pad = styles.look.pad;
        scene.sync_both([&[], &row], false);
        let spots = scene.place(true);
        let (mut a, mut b) = spots
            .iter()
            .fold((if clock { -half } else { f32::MAX }, if clock { half } else { f32::MIN }), |(a, b), s| (a.min(s.x), b.max(s.x + s.w)));
        if b <= a {
            (a, b) = (0.0, paint::BTN);
        }
        let (l, r) = (a - styles.look.pad, b + styles.look.pad);
        let (top_y, bottom_y) = styles.look.body();
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let (along, across) = if v { (h, w) } else { (w, h) };
        let zoom = (along / (r - l)).min(across / (bottom_y - top_y)).max(0.01);
        let (mid_along, mid_across) = if v {
            ((rect.top + rect.bottom) / 2.0, (rect.left + rect.right) / 2.0)
        } else {
            ((rect.left + rect.right) / 2.0, (rect.top + rect.bottom) / 2.0)
        };
        let origin = mid_along - (l + r) / 2.0 * zoom;
        let top = mid_across - (top_y + bottom_y) / 2.0 * zoom;
        let (g0, g1, c0, c1) = (origin + l * zoom, origin + r * zoom, top + top_y * zoom, top + bottom_y * zoom);
        let body = if v {
            D2D_RECT_F { left: c0, top: g0, right: c1, bottom: g1 }
        } else {
            D2D_RECT_F { left: g0, top: c0, right: g1, bottom: c1 }
        };
        let radius = styles.look.radius * zoom;
        unsafe {
            let a = if self.frosted { config.glass } else { (0.28 + config.glass).min(0.9) };
            let Ok(brush) = ctx.CreateSolidColorBrush(&D2D1_COLOR_F { a, ..TINT }, None) else { return };
            ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: body, radiusX: radius, radiusY: radius }, &brush);
        }
        let (time, seconds, date) = if cfg.is_some() { clock_strings(&styles) } else { self.clock.clone() };
        let Some((_, painter)) = &mut self.painter else { return };
        painter.accent = accent(config.accent);
        painter.accent2 = config.accent2.map(accent);
        let model = Model {
            edge: self.edge,
            styles: &styles,
            live: &live,
            gauges: live
                .metrics
                .iter()
                .zip(styles.metrics)
                .map(|(v, m)| m.zip(*v).map_or(0.0, |(m, v)| m.level(v)))
                .collect::<Vec<_>>()
                .try_into()
                .unwrap_or([0.0; 3]),
            timer_run: 0.0,
            pulse: 0.0,
            scroll: 0.0,
            origin,
            zoom,
            top,
            only: (!clock).then_some((a, b)),
            bar: (l, r),
            hover: if item == Item::Apps { &self.thumb_hover } else { &self.still },
            press: &self.still,
            rise: &self.still,
            looks: if item == Item::Apps { &self.thumb_looks } else { &self.looks },
            drag: None,
            float: None,
            media: Some(&self.media),
            art: None,
            tint: None,
            progress: styles.music_progress.then_some(0.35),
            pause: 0.0,
            time: &time,
            seconds: &seconds,
            date: &date,
            volume: 0.6,
            controls_on: 0.0,
            muted: false,
            device: crate::sys::i18n::t("Haut-parleurs"),
            trash_full: self.trash_full,
            tilts: &[],
            folder_icons: &self.folder_icons,
            trash_icons: self.trash_icons.as_ref(),
            open_folder: None,
            trash_drop: false,
            start_image: if cfg.is_some() && !own { self.thumb_pic.as_ref() } else { self.start_pic.as_ref() }.map(|(.., icon)| icon),
        };
        painter.paint(ctx, &scene, &spots, &model);
    }
}

pub(in crate::bar) fn sample(styles: &Styles, zone: Option<&Zone>) -> Live {
    use paint::Metric::*;
    let total = styles.seconds(paint::Phase::Work);
    Live {
        metrics: styles.metrics.map(|m| {
            Some(match m? {
                GpuTemp => 42.0,
                Cpu => 27.0,
                Ram => 58.0,
                Gpu => 31.0,
                Disk => 61.0,
                Net => 2.4e6,
            })
        }),
        battery: Some(Battery { percent: 76, charging: false, ac: false }),
        traffic: Traffic { link: Link::Wifi, down: 2.4e6, up: 1.2e5 },
        disk: Some((128_000_000_000, 476_000_000_000)),
        pomodoro: paint::Pomo { phase: paint::Phase::Work, left: total, total, running: false, done: 1, rounds: styles.rounds },
        notifications: Some(3),
        anim: 0.0,
        still: true,
        weather: Some(Weather {
            temp: Some(if styles.fahrenheit { 54.0 } else { 12.0 }),
            code: Some(2),
            day: true,
            min: Some(if styles.fahrenheit { 45.0 } else { 7.0 }),
            max: Some(if styles.fahrenheit { 57.0 } else { 14.0 }),
            place: if styles.city.is_empty() { "Paris".into() } else { styles.city.clone() },
        }),
        world: (world(styles, zone), styles.zone_label.clone()),
        keyboard: status::keyboard().unwrap_or_else(|| ("FR".into(), "Français".into(), "Français (France)".into())),
    }
}

pub(in crate::bar) fn start_picture(
    had: Option<(String, std::time::SystemTime, u32, Rc<Icon>)>,
    styles: &Styles,
    px: u32,
) -> Option<(String, std::time::SystemTime, u32, Rc<Icon>)> {
    let path = &styles.start_image;
    if styles.look.start != paint::StartIcon::Custom || path.is_empty() {
        return None;
    }
    let stamp = picture::stamp(path)?;
    if let Some(h) = had.filter(|(p, s, x, _)| p == path && *s == stamp && *x == px) {
        return Some(h);
    }
    picture::picture(path, px).map(|icon| (path.clone(), stamp, px, Rc::new(icon)))
}

pub(in crate::bar) fn width_of(st: &Styles, v: bool, w: Widget) -> Option<f32> {
    Some(match w {
        Widget::Music => st.music_rest(v),
        Widget::Sound => st.sound_rest(v),
        w => st.width(w, v),
    })
}

pub(in crate::bar) fn world(styles: &Styles, zone: Option<&Zone>) -> String {
    zone.and_then(Zone::now).map_or_else(
        || "09:41".to_owned(),
        |t| {
            let (hm, ampm) = paint::hm(&t, styles.h12);
            format!("{hm}{ampm}")
        },
    )
}

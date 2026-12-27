//! Creating the bar: devices, popups, first readings and layout.

use super::*;

impl Bar {
    pub(in crate::bar) fn new(hwnd: HWND, monitor: Option<String>, parent: Option<Parent>) -> Result<Option<Bar>> {
        let gfx = Gfx::new()?;
        let layer = Layer::with_swap_chain(&gfx, hwnd).or_else(|_| Layer::new(&gfx, hwnd, true))?;
        let eq = layer.equalizer().ok();
        let companion = layer.companion().ok();
        let mut painter = Painter::new(gfx.factory.clone())?;
        let tip = Popup::new(&gfx, Kind::Tooltip, POPUP_TINT)?;
        let preview = Popup::new(&gfx, Kind::Preview, POPUP_TINT)?;
        let menu_win = Popup::new(&gfx, Kind::Menu, POPUP_TINT)?;
        let center_win = Popup::new(&gfx, Kind::Menu, POPUP_TINT)?;
        center_win.set_glass(true);
        crate::sys::quick::probe_brightness();
        let config = config::load();
        painter.accent = accent(config.accent);
        painter.accent2 = config.accent2.map(accent);
        layer.set_tint(D2D1_COLOR_F { a: config.glass, ..TINT })?;
        let main = monitor.is_none();
        let chosen = if main { screens::chosen(&config.screens) } else { Vec::new() };
        let Some(screen) = (match &monitor {
            Some(d) => screens::find(d),
            None => chosen.first().cloned(),
        }) else {
            return Ok(None);
        };
        let look = paint::Look::new(&config);
        let place = Place {
            monitor: screen.rect,
            dpi: screen.dpi.max(96) as f32,
            edge: config.edge,
            size: config.size,
            margin: config.margin,
            thick: look.thickness,
            icon: look.icon,
        };
        let styles = Styles::new(&config);
        let mut tasks = Tasks::new(icon_px(place));
        let list = tasks.refresh(unsafe { GetCurrentProcessId() });
        let folders = pins::folders();
        let mut usage = Usage::new();
        let sample = usage.sample();
        let ring = |v: f32| Value::new(v, Spring { response: 0.35, damping: 1.0 });
        let mut bar = Bar {
            hwnd,
            gfx,
            layer,
            eq,
            painter,
            zone: Zone::find(&styles.zone),
            pomodoro: Pomodoro::new(&styles),
            notifs: None,
            weather: None,
            styles,
            live: Live::default(),
            net: Net::default(),
            gpu: GpuLoad::default(),
            timer_run: Value::new(0.0, Spring::FADE),
            frosted: (paint::Look::new(&Config::default()).blur, paint::Look::new(&Config::default()).saturation),
            shelf: None,
            shelf_wanted: None,
            shelf_box: Arc::new(Mutex::new(None)),
            morph: Value::new(0.0, Spring::LAYOUT),
            morph_lnk: None,
            folder_icons: HashMap::new(),
            icons_for: None,
            icons_box: Arc::new(Mutex::new(None)),
            trash_icons: None,
            trash_drop: false,
            bin_watch: 0,
            shelf_press: None,
            shelf_drag: None,
            shelf_menu: None,
            start_pic: None,
            anim_start: Instant::now(),
            anim_ms: None,
            cameo: None,
            companion,
            pulse: Value::new(0.0, Spring { response: 0.5, damping: 0.4 }),
            title_scroll: Value::dip(0.0, Spring { response: 2.2, damping: 1.0 }),
            config,
            place,
            next: None,
            device: screen.device,
            others: main.then(Others::default),
            extra_screens: chosen.iter().skip(1).map(|s| s.device.clone()).collect(),
            parent,
            hide: Value::precise(1.0, SLIDE, 2e-4),
            faded: 1.0,
            hide_armed: false,
            watch: None,
            covered: false,
            ticker: Ticker::new(hwnd, WM_FRAME),
            last_t: 0.0,
            scene: Scene::new(CLOCK_W),
            targets: Vec::new(),
            hits: Vec::new(),
            hover_fx: HashMap::new(),
            press_fx: HashMap::new(),
            rise_fx: HashMap::new(),
            lit: None,
            squeezed: None,
            lift: Value::new(0.0, Spring::HOVER),
            looks: HashMap::new(),
            rings: [ring(0.0), ring(0.0), ring(0.0)],
            shown_volume: Value::new(0.0, Spring { response: 0.2, damping: 1.0 }),
            pause: Value::new(0.0, Spring::FADE),
            thumbs: Value::new(0.0, Spring::FADE),
            zoom: Value::precise(1.0, Spring::LAYOUT, 1e-5),
            launching: Vec::new(),
            win: RECT::default(),
            region: RECT::default(),
            drawn: RECT::default(),
            pointer: None,
            pointer_px: None,
            opened_at: None,
            hover: None,
            pressed: None,
            dragging: false,
            pin_drag: None,
            tracking: false,
            music_open: false,
            sound_open: false,
            intent: None,
            last_move: None,
            speed: 0.0,
            collapse_armed: false,
            room: None,
            dragged_in: false,
            tip,
            tip_left: None,
            preview,
            peek: None,
            peek_out: None,
            peek_tracking: false,
            outside_ms: 0,
            menu_win,
            menu: None,
            center_win,
            center: None,
            quick: None,
            center_on: Value::new(0.0, Spring::HOVER),
            center_shut: false,
            start_wins: Vec::new(),
            start: None,
            start_data: Default::default(),
            start_sort: 0,
            start_shut: false,
            start_used: false,
            winkey: None,
            launcher: Default::default(),
            tray: None,
            tray_icons: Vec::new(),
            tray_menu: None,
            tray_shut: false,
            pending_tip: None,
            tasks,
            list,
            folders,
            audio: None,
            level: 0.0,
            muted: false,
            device_name: String::new(),
            media: Media::start(Box::new(|| post(WM_MEDIA))),
            now: None,
            art: None,
            tint: None,
            usage,
            sample,
            task_manager: String::new(),
            trash_full: shell::recycle_bin_items() > 0,
            ticks: 0,
            appbar: AppBar::register(hwnd, WM_APPBAR),
            reserved: None,
            guard: None,
            drop_target: None,
            shell_hook: tasks::register_shell_hook(hwnd),
            taskbar_created: shell::taskbar_created_message(),
            config_changed: config::changed_message(),
            trace: std::env::temp_dir().join("atelier-frames.on").exists().then(Vec::new),
            traced: Instant::now(),
            kicked: false,
        };
        bar.task_manager = apps::name(Role::TaskManager, &bar.config.task_manager);
        bar.scene.pad = bar.styles.look.pad;
        bar.apply_frost();
        bar.read_widgets(true);
        bar.update_feeds();
        bar.rings.iter_mut().for_each(|r| r.snap(r.target()));
        bar.refresh_audio();
        bar.shown_volume.snap(bar.level);
        bar.update_looks(false);
        bar.load_folder_icons();
        bar.load_start_picture();
        bar.apply_start();
        bar.bin_watch = shell::watch_recycle_bin(hwnd, WM_BIN);
        bar.sync(false);
        Ok(Some(bar))
    }
}

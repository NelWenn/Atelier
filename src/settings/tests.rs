//! Tests of the sliders, the sheet layouts and their transitions.

use super::*;

fn state(cfg: Config) -> State {
    let screen = |device: &str, primary: bool| Screen {
        device: device.into(),
        name: "Écran".into(),
        rect: RECT::default(),
        work: RECT::default(),
        dpi: 96,
        primary,
        handle: 0,
    };
    let app = |id: &str, name: &str| crate::sys::apps::App { id: id.into(), name: name.into(), exe: None };
    let apps = vec![
        app("CuberLabs.AtlasFileManager_a7q275ta6tkzp!Atlas", "Atlas File Manager"),
        app("dev.argus.taskmanager", "Argus"),
        app("x", "Bloc-notes"),
    ];
    State {
        selected: None,
        screens: vec![screen(r"\\.\DISPLAY1", true), screen(r"\\.\DISPLAY2", false)],
        others: false,
        apps: Some(apps),
        suggested: [vec![0], vec![1]],
        menu: None,
        drives: vec!['C', 'D'],
        folders: vec![("Téléchargements".into(), "Téléchargements.lnk".into())],
        saved: cfg.clone(),
        query: String::new(),
        cfg,
    }
}

#[test]
fn sliders_map_to_values() {
    let glass = Slide::Glass.range();
    assert_eq!(slider::value_at(0.0, 0.0, 200.0, glass), GLASS_MAX);
    assert_eq!(slider::value_at(200.0, 0.0, 200.0, glass), 0.0);
    assert_eq!(slider::value_at(-50.0, 0.0, 200.0, glass), GLASS_MAX);
    assert_eq!(slider::value_at(100.0, 0.0, 200.0, glass), 0.3);
    assert_eq!(slider::value_at(5.0, 5.0, 5.0, glass), GLASS_MAX);
    let size = Slide::Size.range();
    assert_eq!(slider::value_at(0.0, 0.0, 200.0, size), SIZE_MIN);
    assert_eq!(slider::value_at(300.0, 0.0, 200.0, size), SIZE_MAX);
    assert_eq!(slider::value_at(100.0, 0.0, 200.0, size), 1.05);
    let margin = Slide::Margin.range();
    assert_eq!(slider::value_at(100.0, 0.0, 200.0, margin), 24.0);
    assert_eq!(slider::value_at(1.0, 0.0, 200.0, margin), 0.0);
    for slide in [Slide::Glass, Slide::Size, Slide::Margin] {
        let range = slide.range();
        for x in [0.0, 37.0, 120.0, 200.0] {
            let t = fraction(slider::value_at(x, 0.0, 200.0, range), range);
            assert!((t * 200.0 - x).abs() <= 2.0, "{slide:?} at {x}: thumb at {}", t * 200.0);
        }
    }
    assert_eq!(Slide::Size.label(fraction(1.15, Slide::Size.range())), "115 %");
    assert_eq!(Slide::Glass.label(fraction(GLASS_MAX, Slide::Glass.range())), "0 %");
    assert_eq!(Slide::Margin.label(fraction(12.0, Slide::Margin.range())), "12 px");
}

#[test]
fn blocks_are_unique_on_a_leaf() {
    let mut states = Vec::new();
    let mut cfg = Config::default();
    cfg.layout = vec![Item::Start, Item::Apps, Item::Clock, Item::Widget(Widget::Sound)];
    states.push(state(cfg));
    let upright = Config { edge: Edge::Left, ..Config::default() };
    states.push(State { menu: Some(("pomodoro", "work")), others: true, ..state(upright) });
    let items = [Item::Clock, Item::Start, Item::Apps, Item::Separator(1)].into_iter().chain(Widget::ALL.map(Item::Widget));
    let leaves: Vec<Leaf> = (1..PAGES.len())
        .flat_map(|page| (0..dock::CATS[page].len()).map(move |i| Leaf::Cat(page, i)))
        .chain(items.map(Leaf::Item))
        .collect();
    for s in &states {
        for &leaf in &leaves {
            for (w, h) in [(MIN_SIZE.0, MIN_SIZE.1), (WIDTH, HEIGHT), (1800.0, 1000.0)] {
                let keys: Vec<_> = layout(leaf, rect(PAD, TOP, w - PAD, h), s).items.iter().filter_map(|&(_, el)| key_of(el)).collect();
                for (i, k) in keys.iter().enumerate() {
                    assert!(!keys[..i].contains(k), "{k:?} twice in {leaf:?}");
                }
            }
        }
    }
}

#[test]
fn segment_selection_lands_on_its_segment() {
    let mut s = state(Config::default());
    let l = layout(Leaf::Item(Item::Widget(Widget::Sound)), rect(PAD, TOP, WIDTH - PAD, HEIGHT), &s);
    let segs: Vec<_> =
        l.items.iter().filter_map(|&(r, el)| if let El::Ctl(Ctl::Seg(Seg::Compact, i)) = el { Some((r, i)) } else { None }).collect();
    assert_eq!(segs.len(), Seg::Compact.count(&s));
    let first = segs[0].0;
    for (r, i) in segs {
        assert!((r.left - (first.left + i as f32 * (first.right - first.left + SEG_GAP))).abs() < 0.01);
    }
    for i in 0..3 {
        for seg in [Seg::Visibility, Seg::Compact, Seg::Centering] {
            seg.choose(i, &mut s);
            assert_eq!(seg.chosen(&s), Some(i));
        }
    }
    Seg::Language.choose(2, &mut s);
    assert_eq!((s.cfg.language, Seg::Language.chosen(&s)), (Language::English, Some(2)));
}

#[test]
fn page_switch_interrupts_and_turns_around() {
    let run = |p: &mut Pages, frames: usize| {
        for _ in 0..frames {
            for v in [&mut p.leave, &mut p.enter, &mut p.rise] {
                v.step(1.0 / 60.0);
            }
        }
    };
    let leaf = |i: usize| Leaf::Cat(APPARENCE, i);
    let mut p = Pages::new();
    assert_eq!(p.switch(leaf(0), leaf(1), 120.0), 0.0);
    assert_eq!(p.leaving, Some((leaf(0), 120.0, 0.0)));
    assert_eq!((p.leave.get(), p.enter.get(), p.rise.get()), (1.0, 0.0, RISE));
    run(&mut p, 3);
    let (out, inn) = (p.leave.get(), p.enter.get());
    assert!(out < 0.5 && inn > 0.1 && inn < 0.9, "{out} {inn}");

    assert_eq!(p.switch(leaf(1), leaf(0), 0.0), 120.0);
    assert_eq!(p.leaving.map(|l| l.0), Some(leaf(1)));
    assert_eq!((p.enter.get(), p.leave.get()), (out, inn));
    assert!(p.enter.velocity() < 0.0, "turned around without its momentum");
    run(&mut p, 120);
    assert_eq!((p.leave.get(), p.enter.get(), p.rise.get()), (0.0, 1.0, 0.0));

    p.leaving = None;
    p.switch(leaf(0), leaf(1), 0.0);
    run(&mut p, 1);
    p.switch(leaf(1), leaf(2), 0.0);
    assert_eq!(p.leaving.map(|l| l.0), Some(leaf(0)));
    assert_eq!((p.enter.get(), p.rise.get()), (0.0, RISE));
}

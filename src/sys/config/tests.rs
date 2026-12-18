use super::*;

#[test]
fn round_trip() {
    let d = Config::default();
    assert_eq!(Config::parse(&d.serialize()), d);
    let c = Config {
        layout: vec![Item::Start, Item::Apps, Item::Clock, Item::Widget(Widget::Folders), Item::Widget(Widget::Music)],
        left: vec![],
        right: vec![Widget::Folders, Widget::Music],
        clock_seconds: false,
        sound_compact: Compact::Never,
        accent: [0x7F, 0xB2, 0xFF],
        accent2: Some([0x9D, 0x50, 0xBB]),
        glass: 0.37,
        spotify: false,
        youtube: true,
        edge: Edge::Right,
        screens: Screens::Only(vec![r"\\.\DISPLAY2".into(), r"\\.\DISPLAY1".into()]),
        size: 1.15,
        margin: 0.0,
        visibility: Visibility::Smart,
        centering: Centering::Smart,
        language: Language::English,
        instant: true,
        folder_looks: [("Téléchargements.lnk".to_owned(), ("downloads".to_owned(), "orange".to_owned()))].into(),
        opts: [("music.style".to_owned(), "mini".to_owned())].into(),
        file_manager: "CuberLabs.AtlasFileManager_a7q275ta6tkzp!Atlas".into(),
        task_manager: r"C:\Program Files\Argus\argus.exe".into(),
    };
    assert_eq!(Config::parse(&c.serialize()), c);
    for screens in [Screens::All, Screens::Primary] {
        let c = Config { screens, ..Config::default() };
        assert_eq!(Config::parse(&c.serialize()), c);
    }
}

#[test]
fn widgets_move_between_lists() {
    let mut c = Config::default();
    c.place(Widget::Sound, true, 0);
    assert_eq!(
        (c.left.as_slice(), c.right.as_slice()),
        ([Widget::Sound, Widget::Music].as_slice(), [Widget::Usage, Widget::Controls, Widget::Folders].as_slice())
    );
    c.place(Widget::Sound, false, 99);
    assert_eq!(c.right, [Widget::Usage, Widget::Controls, Widget::Folders, Widget::Sound]);
    c.place(Widget::Folders, false, 0);
    assert_eq!(c.right, [Widget::Folders, Widget::Usage, Widget::Controls, Widget::Sound]);
    c.hide(Widget::Usage);
    assert!(!c.shown(Widget::Usage) && c.shown(Widget::Music));
    assert_eq!(Config::parse(&c.serialize()), c);
}

#[test]
fn placement_values_are_checked() {
    let c = Config::parse("edge=diagonal\nsize=7\nmargin=-3\nvisibility=sometimes\nscreens= , ,\nfile_manager=  x  ");
    assert_eq!(c.edge, Edge::Bottom);
    assert_eq!(c.size, SIZE_MAX);
    assert_eq!(c.margin, 0.0);
    assert_eq!(c.visibility, Visibility::Always);
    assert_eq!(c.screens, Screens::Primary);
    assert_eq!(c.file_manager, "x");
    let c = Config::parse(r"screens=\\.\DISPLAY1, \\.\display1,\\.\DISPLAY3");
    assert_eq!(c.screens, Screens::Only(vec![r"\\.\DISPLAY1".into(), r"\\.\DISPLAY3".into()]));
    let c = Config { task_manager: "a\nedge=top".into(), ..Config::default() };
    assert_eq!(Config::parse(&c.serialize()).edge, Edge::Bottom);
}

#[test]
fn garbage_keeps_defaults() {
    let d = Config::default();
    assert_eq!(Config::parse(""), d);
    assert_eq!(
        Config::parse("\0\u{1}=\n==\nnope\nleft\nglass=NaN\naccent=12345\naccent=ZZZZZZ\nclock_seconds=maybe\nsound_compact=big\nfoo=bar"),
        d
    );
    assert_eq!(Config::parse("accent=éé€\naccent=+F+F+F"), d);
}

#[test]
fn lenient_values() {
    let c = Config::parse("\u{feff} left = sound , bogus, sound \r\nright=sound,usage\r\nglass=9\naccent=#ff8a5d\nspotify=0");
    assert_eq!(c.left, vec![Widget::Sound]);
    assert_eq!(c.right, vec![Widget::Usage]);
    assert_eq!(c.glass, GLASS_MAX);
    assert_eq!(c.accent, [0xFF, 0x8A, 0x5D]);
    assert!(!c.spotify);
    assert_eq!(Config::parse("left=usage,music").right, vec![Widget::Sound, Widget::Controls, Widget::Folders]);
    assert!(Config::parse("left=").left.is_empty());
}

//! Tests of the bar's placement and view.

use super::*;

const EXTENTS: (f32, f32) = (-300.0, 300.0);

#[test]
fn the_view_swaps_axes_on_the_sides_and_round_trips() {
    for edge in Edge::ALL {
        let v = view_of(edge, Centering::Clock, 1200.0, 74.0, 12.0, 1.0, EXTENTS, 0.0, BAR_H);
        let (x, y) = v.to_window(-120.0, 31.0);
        let (along, across) = if edge.vertical() { (y, x) } else { (x, y) };
        assert!((along - (600.0 - 120.0)).abs() < 1e-3, "{edge:?}: the clock's centre is the screen's middle");
        assert!((across - (v.top + 31.0)).abs() < 1e-3, "{edge:?}");
        let (sx, sy) = v.to_scene(x, y);
        assert!((sx + 120.0).abs() < 1e-3 && (sy - 31.0).abs() < 1e-3, "{edge:?}");
        let r = v.rect(D2D_RECT_F { left: 10.0, top: 0.0, right: 54.0, bottom: BAR_H });
        assert!(r.left < r.right && r.top < r.bottom, "{edge:?}: rectangles stay upright");
    }
}

#[test]
fn the_bar_keeps_its_margin_from_its_edge_and_hides_past_it() {
    for edge in Edge::ALL {
        let far = matches!(edge, Edge::Bottom | Edge::Right);
        let across = |hide| {
            let v = view_of(edge, Centering::Clock, 1200.0, 74.0, 12.0, 0.8, EXTENTS, hide, BAR_H);
            (v.top, v.top + BAR_H * 0.8)
        };
        let (a, b) = across(0.0);
        let gap = if far { 74.0 - b } else { a };
        assert!((gap - 12.0).abs() < 1e-3, "{edge:?}: {gap}");
        let (a, b) = across(1.0);
        assert!(if far { a >= 74.0 - 1e-3 } else { b <= 1e-3 }, "{edge:?}: hidden, wholly past the screen edge ({a}, {b})");
    }
}

#[test]
fn a_long_bar_moves_over_then_centres() {
    let v = view_of(Edge::Left, Centering::Clock, 1000.0, 74.0, 12.0, 1.0, (-200.0, 600.0), 0.0, BAR_H);
    assert!((v.origin + 600.0 - (1000.0 - EDGE)).abs() < 1e-3, "its far end stops EDGE short of the screen's");
    let v = view_of(Edge::Bottom, Centering::Clock, 1000.0, 74.0, 12.0, 1.0, (-900.0, 300.0), 0.0, BAR_H);
    assert!((v.origin - (500.0 + 300.0)).abs() < 1e-3, "longer than the screen: centred");
}

#[test]
fn visibility_decides_when_the_bar_is_out() {
    use Visibility::*;
    for (v, engaged, covered, out) in [
        (Always, false, true, true),
        (AutoHide, false, false, false),
        (AutoHide, true, true, true),
        (Smart, false, false, true),
        (Smart, false, true, false),
        (Smart, true, true, true),
    ] {
        assert_eq!(visible(v, engaged, covered), out, "{v:?} engaged {engaged} covered {covered}");
    }
}

#[test]
fn the_window_holds_the_bar_and_its_margin_in_whole_pixels() {
    let p = Place {
        monitor: RECT { left: 0, top: 0, right: 3024, bottom: 1898 },
        dpi: 240.0,
        edge: Edge::Top,
        size: 1.15,
        margin: 13.0,
        thick: BAR_H,
        icon: 28.0,
    };
    let (thick, margin) = p.thickness();
    assert_eq!(margin, 33);
    assert!(thick - margin >= (BAR_H * 1.15 * 2.5) as i32, "room for the whole bar");
    assert_eq!(icon_px(p), (28.0f32 * 1.15 * 2.5).ceil() as u32, "icons loaded at their drawn size");
}

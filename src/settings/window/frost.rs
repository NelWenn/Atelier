//! Composition frost under the stage layer: the bar, the panel or menu, the side panel, the capsule.

use super::*;
use windows::System::DispatcherQueueController;
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions};

struct Pane {
    root: ContainerVisual,
    clip: CompositionRoundedRectangleGeometry,
    frost: SpriteVisual,
    tint_visual: SpriteVisual,
    tint: CompositionColorBrush,
    at: Cell<[f32; 5]>,
    color: Cell<[u8; 4]>,
    look: Cell<(f32, f32)>,
    opacity: Cell<f32>,
    alpha: Cell<f32>,
}

pub(crate) struct Frost {
    _queue: DispatcherQueueController,
    compositor: Compositor,
    _target: DesktopWindowTarget,
    bar: Pane,
    sheet: Pane,
    capsule: Pane,
    // Under all the others.
    glass: (ContainerVisual, RefCell<Vec<Pane>>),
}

// The blur and saturation of the real popups.
const POPUP_LOOK: (f32, f32) = (seam::HOST_BLUR, 1.7);

impl Frost {
    pub(crate) fn new(hwnd: HWND) -> Option<Frost> {
        unsafe {
            let options = DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            };
            let queue = CreateDispatcherQueueController(options).ok()?;
            let compositor = Compositor::new().ok()?;
            _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &1i32 as *const i32 as _, 4);
            let target = compositor.cast::<ICompositorDesktopInterop>().ok()?.CreateDesktopWindowTarget(hwnd, false).ok()?;
            let root = compositor.CreateContainerVisual().ok()?;
            target.SetRoot(&root).ok()?;
            let under = compositor.CreateContainerVisual().ok()?;
            root.Children().ok()?.InsertAtTop(&under).ok()?;
            let bar = pane(&compositor, &root)?;
            let capsule = pane(&compositor, &root)?;
            let sheet = pane(&compositor, &root)?;
            let frost = Frost { _queue: queue, compositor, _target: target, bar, sheet, capsule, glass: (under, RefCell::default()) };
            for panel in [&frost.sheet, &frost.capsule] {
                panel.frost_look(&frost.compositor, POPUP_LOOK, 1.0);
            }
            Some(frost)
        }
    }

    pub(crate) fn bar(&self, r: D2D_RECT_F, radius: f32, tint: D2D1_COLOR_F, cfg: &Config, scale: f32, shown: bool) {
        let num = |key: &str, default: f32| cfg.opt("bar", key).parse::<f32>().unwrap_or(default);
        let (blur, saturation) = (num("blur", seam::HOST_BLUR).max(0.0), num("saturation", 170.0).max(0.0) / 100.0);
        let reach = (blur.max(seam::HOST_BLUR) * scale).round();
        self.bar.frost_look(&self.compositor, (reach, saturation), seam::frost_opacity(blur) * seam::frost_opacity(reach));
        self.bar.show(shown, r, radius, tint, 1.0);
    }

    // The control centre's, the Start menu's or the search bar's glass, untinted: one pane per shape.
    pub(crate) fn glass(&self, shapes: &[D2D_RECT_F], radius: f32) {
        let (under, panes) = &self.glass;
        let mut panes = panes.borrow_mut();
        while panes.len() < shapes.len() {
            let Some(pane) = pane(&self.compositor, under) else { break };
            pane.frost_look(&self.compositor, POPUP_LOOK, 1.0);
            panes.push(pane);
        }
        for (i, pane) in panes.iter().enumerate() {
            let shape = shapes.get(i);
            pane.show(shape.is_some(), shape.copied().unwrap_or_default(), radius, rgba(0.0, 0.0, 0.0, 0.0), 1.0);
        }
    }

    pub(crate) fn sheet(&self, r: D2D_RECT_F, radius: f32, tint: D2D1_COLOR_F, shown: bool) {
        self.sheet.show(shown, r, radius, tint, 1.0);
    }

    pub(crate) fn capsule(&self, r: D2D_RECT_F, radius: f32, tint: D2D1_COLOR_F, alpha: f32, shown: bool) {
        self.capsule.show(shown, r, radius, tint, alpha);
    }
}

impl Pane {
    fn frost_look(&self, c: &Compositor, look: (f32, f32), opacity: f32) {
        if self.look.get() != look {
            let brush = seam::frost_brush(c, look.0, look.1).or_else(|| c.CreateHostBackdropBrush().ok().and_then(|b| b.cast().ok()));
            if brush.is_some_and(|b| self.frost.SetBrush(&b).is_ok()) {
                self.look.set(look);
            }
        }
        if self.opacity.get() != opacity && self.frost.SetOpacity(opacity.clamp(0.0, 1.0)).is_ok() {
            self.opacity.set(opacity);
        }
    }

    fn show(&self, shown: bool, r: D2D_RECT_F, radius: f32, c: D2D1_COLOR_F, alpha: f32) {
        let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() / 255.0;
        if alpha != self.alpha.replace(alpha) {
            _ = self.root.SetOpacity(alpha);
        }
        let at = if shown { [r.left, r.top, r.right - r.left, r.bottom - r.top, radius] } else { [0.0; 5] };
        if at != self.at.replace(at) {
            let [x, y, w, h, radius] = at;
            _ = self.root.SetIsVisible(shown);
            _ = self.clip.SetOffset(Vector2::new(x, y));
            _ = self.clip.SetSize(Vector2::new(w.max(0.0), h.max(0.0)));
            _ = self.clip.SetCornerRadius(Vector2::new(radius.max(0.0), radius.max(0.0)));
            for v in [&self.frost, &self.tint_visual] {
                _ = v.SetOffset(windows::Foundation::Numerics::Vector3::new(x - 1.0, y - 1.0, 0.0));
                _ = v.SetSize(Vector2::new(w + 2.0, h + 2.0));
            }
        }
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = [byte(c.a), byte(c.r), byte(c.g), byte(c.b)];
        if color != self.color.replace(color) {
            let [a, r, g, b] = color;
            _ = self.tint.SetColor(Color { A: a, R: r, G: g, B: b });
        }
    }
}

fn pane(c: &Compositor, root: &ContainerVisual) -> Option<Pane> {
    let visual = c.CreateContainerVisual().ok()?;
    let clip = c.CreateRoundedRectangleGeometry().ok()?;
    visual.SetClip(&c.CreateGeometricClipWithGeometry(&clip).ok()?).ok()?;
    visual.SetIsVisible(false).ok()?;
    let frost = c.CreateSpriteVisual().ok()?;
    let tint = c.CreateColorBrushWithColor(Color { A: 0, R: 0, G: 0, B: 0 }).ok()?;
    let tint_visual = c.CreateSpriteVisual().ok()?;
    tint_visual.SetBrush(&tint).ok()?;
    let children = visual.Children().ok()?;
    children.InsertAtTop(&frost).ok()?;
    children.InsertAtTop(&tint_visual).ok()?;
    root.Children().ok()?.InsertAtTop(&visual).ok()?;
    Some(Pane {
        root: visual,
        clip,
        frost,
        tint_visual,
        tint,
        at: Cell::new([-1.0; 5]),
        color: Cell::new([0; 4]),
        look: Cell::new((-1.0, -1.0)),
        opacity: Cell::new(-1.0),
        alpha: Cell::new(1.0),
    })
}

//! A glass popup window that rises from the bar and fades away.

use windows::Foundation::IReference;
use windows::Foundation::Numerics::{Matrix3x2, Vector3};
use windows::UI::Composition::{Compositor, SpringVector3NaturalMotionAnimation};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_HOSTBACKDROPBRUSH, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, h, w};

use crate::bar::comp::{Gfx, Layer, duration, scalar_to, vector3_to};
use crate::sys::config::Edge;

pub const CLASS: windows::core::PCWSTR = w!("AtelierPopup");

const EXIT_TIMER: usize = 0xA7E1;
const ENTER_MS: u32 = 150;
const ENTER_CURVE: [f32; 4] = [0.2, 0.8, 0.2, 1.0];
const EXIT_MS: u32 = 110;
const EXIT_CURVE: [f32; 4] = [0.4, 0.0, 1.0, 1.0];
// The exit's last frame must be on screen before the window hides.
const EXIT_HIDE_MS: u32 = EXIT_MS + 40;
const _: () = assert!(EXIT_HIDE_MS >= EXIT_MS + 32, "two frames of slack at 60 Hz");
const RISE: f32 = 6.0;
const POP: f32 = 0.94;
const SINK: f32 = 3.0;
const SHRINK: f32 = 0.97;
const SPRING_RESPONSE: f32 = 0.35;
const SPRING_DAMPING: f32 = 0.78;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Tooltip,
    Preview,
    Menu,
}

pub struct Popup {
    pub hwnd: HWND,
    layer: Layer,
    kind: Kind,
    pub shown: bool,
    pub rect: RECT,
    leaving: bool,
    scale: f32,
    tint: D2D1_COLOR_F,
    from: (f32, f32),
    pad: (i32, i32),
    // Where along the bar it grows from, in screen pixels: its middle when None.
    pub anchor: Option<i32>,
}

impl Popup {
    pub fn new(gfx: &Gfx, kind: Kind, tint: D2D1_COLOR_F) -> Result<Popup> {
        let mut ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP;
        match kind {
            Kind::Tooltip | Kind::Preview => ex |= WS_EX_NOACTIVATE,
            Kind::Menu => {}
        }
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let hwnd = CreateWindowExW(ex, CLASS, w!("Atelier"), WS_POPUP, 0, 0, 1, 1, None, None, Some(instance.into()), None)?;
            _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &1i32 as *const i32 as _, 4);
            _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &1i32 as *const i32 as _, 4);
            let layer = Layer::new(gfx, hwnd, kind != Kind::Preview)?;
            layer.set_tint(tint)?;
            layer.root().SetOpacity(0.0)?;
            Ok(Popup {
                hwnd,
                layer,
                kind,
                tint,
                shown: false,
                rect: RECT::default(),
                leaving: false,
                scale: 1.0,
                from: (0.0, 1.0),
                pad: (0, 0),
                anchor: None,
            })
        }
    }

    pub fn show(&mut self, rect: RECT, radius: f32, scale: f32, edge: Edge) {
        let (w, h) = ((rect.right - rect.left).max(1), (rect.bottom - rect.top).max(1));
        let reach = if self.rises() { strip(scale) } else { 0 };
        let from = toward(edge);
        let pad = (if from.0 < 0.0 { reach } else { 0 }, if from.1 < 0.0 { reach } else { 0 });
        let (ww, wh) = (w + from.0.abs() as i32 * reach, h + from.1.abs() as i32 * reach);
        let mut flags = SWP_SHOWWINDOW;
        if self.kind != Kind::Menu {
            flags |= SWP_NOACTIVATE;
        }
        unsafe { _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), rect.left - pad.0, rect.top - pad.1, ww, wh, flags) };
        let (entering, interrupted) = (!self.shown, self.leaving);
        if interrupted {
            unsafe { _ = KillTimer(Some(self.hwnd), EXIT_TIMER) };
        }
        (self.rect, self.shown, self.leaving, self.scale, self.from, self.pad) = (rect, true, false, scale, from, pad);
        let (px, py) = (pad.0 as f32, pad.1 as f32);
        let mut center = Vector3::new(px + w as f32 * (1.0 + from.0) / 2.0, py + h as f32 * (1.0 + from.1) / 2.0, 0.0);
        if let Some(a) = self.anchor {
            match edge {
                Edge::Bottom | Edge::Top => center.x = px + (a - rect.left).clamp(0, w) as f32,
                Edge::Left | Edge::Right => center.y = py + (a - rect.top).clamp(0, h) as f32,
            }
        }
        let shown = self
            .layer
            .resize(ww as u32, wh as u32)
            .and_then(|_| self.layer.set_shape(px, py, w as f32, h as f32, radius))
            .and_then(|_| self.layer.root().SetCenterPoint(center))
            .and_then(|_| if entering { self.enter(!interrupted) } else { Ok(()) });
        if let Err(e) = shown {
            crate::bar::debug(&format!("popup show: {e}"));
            _ = self.rest(1.0);
        }
        if self.kind == Kind::Menu {
            unsafe { _ = SetForegroundWindow(self.hwnd) };
        }
    }

    // Its glass within the window's rect, in DIPs from the top left: cheap enough for every frame.
    pub fn shape(&self, w: f32, h: f32, radius: f32) {
        let (x, y, k) = (self.pad.0 as f32, self.pad.1 as f32, self.scale);
        _ = self.layer.set_shape(x, y, (w * k).round(), (h * k).round(), radius * k);
    }

    pub fn hide(&mut self) {
        if !self.shown {
            return;
        }
        self.shown = false;
        let timer = || unsafe { SetTimer(Some(self.hwnd), EXIT_TIMER, EXIT_HIDE_MS, None) } != 0;
        if self.exit().is_ok() && timer() {
            self.leaving = true;
        } else {
            self.hide_now();
        }
    }

    pub fn hide_now(&mut self) {
        unsafe { _ = KillTimer(Some(self.hwnd), EXIT_TIMER) };
        (self.shown, self.leaving) = (false, false);
        _ = self.rest(0.0);
        unsafe { _ = ShowWindow(self.hwnd, SW_HIDE) };
    }

    // Hidden: its surface back to a pixel, until it shows again.
    pub fn release(&self) {
        if !self.shown && !self.leaving {
            _ = self.layer.resize(1, 1);
        }
    }

    pub fn on_timer(&mut self, id: usize) -> bool {
        if id != EXIT_TIMER {
            return false;
        }
        unsafe { _ = KillTimer(Some(self.hwnd), EXIT_TIMER) };
        if self.leaving {
            self.hide_now();
        }
        true
    }

    pub fn set_tint(&mut self, tint: D2D1_COLOR_F) {
        self.tint = tint;
        let _ = self.layer.set_tint(tint);
    }

    // Pixels per DIP of its content.
    pub fn zoom(&self) -> f32 {
        self.scale
    }

    pub fn set_glass(&self, on: bool) {
        let _ = self.layer.set_frost(None, if on { 1.0 } else { 0.0 });
        let _ = self.layer.set_tint(if on { self.tint } else { D2D1_COLOR_F { a: 0.0, ..self.tint } });
    }

    pub fn draw(&self, dpi: f32, paint: impl FnOnce(&ID2D1DeviceContext)) {
        let (x, y) = (self.pad.0 as f32 / self.scale, self.pad.1 as f32 / self.scale);
        let drawn = self.layer.draw(dpi, None, |ctx| unsafe {
            let mut t = Matrix3x2::identity();
            ctx.GetTransform(&mut t);
            ctx.SetTransform(&(Matrix3x2::translation(x, y) * t));
            paint(ctx);
        });
        if let Err(e) = drawn {
            crate::bar::debug(&format!("popup draw: {e}"));
        }
    }

    pub fn dips(&self, lp: LPARAM) -> (f32, f32) {
        let (x, y) = ((lp.0 & 0xFFFF) as i16 as i32 - self.pad.0, ((lp.0 >> 16) & 0xFFFF) as i16 as i32 - self.pad.1);
        (x as f32 / self.scale, y as f32 / self.scale)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.shown && x >= self.rect.left && x < self.rect.right && y >= self.rect.top && y < self.rect.bottom
    }

    fn rises(&self) -> bool {
        self.kind != Kind::Preview
    }

    fn enter(&self, fresh: bool) -> Result<()> {
        let root = self.layer.root();
        let c = root.Compositor()?;
        if fresh {
            self.rest(0.0)?;
            if self.rises() {
                root.SetScale(Vector3::new(POP, POP, 1.0))?;
                root.SetOffset(self.nearer(RISE))?;
            }
        }
        root.StartAnimation(h!("Opacity"), &scalar_to(&c, 1.0, ENTER_MS, ENTER_CURVE)?)?;
        if self.rises() {
            root.StartAnimation(h!("Scale"), &spring_to(&c, Vector3::new(1.0, 1.0, 1.0))?)?;
            root.StartAnimation(h!("Offset"), &spring_to(&c, Vector3::new(0.0, 0.0, 0.0))?)?;
        }
        Ok(())
    }

    fn exit(&self) -> Result<()> {
        let root = self.layer.root();
        let c = root.Compositor()?;
        root.StartAnimation(h!("Opacity"), &scalar_to(&c, 0.0, EXIT_MS, EXIT_CURVE)?)?;
        if self.rises() {
            root.StartAnimation(h!("Scale"), &vector3_to(&c, Vector3::new(SHRINK, SHRINK, 1.0), EXIT_MS, EXIT_CURVE)?)?;
            root.StartAnimation(h!("Offset"), &vector3_to(&c, self.nearer(SINK), EXIT_MS, EXIT_CURVE)?)?;
        }
        Ok(())
    }

    fn nearer(&self, dips: f32) -> Vector3 {
        Vector3::new(self.from.0 * dips * self.scale, self.from.1 * dips * self.scale, 0.0)
    }

    fn rest(&self, opacity: f32) -> Result<()> {
        let root = self.layer.root();
        for property in [h!("Opacity"), h!("Scale"), h!("Offset")] {
            root.StopAnimation(property)?;
        }
        root.SetOpacity(opacity)?;
        root.SetScale(Vector3::new(1.0, 1.0, 1.0))?;
        root.SetOffset(Vector3::new(0.0, 0.0, 0.0))
    }
}

fn toward(edge: Edge) -> (f32, f32) {
    let (x, y) = crate::bar::paint::inward(edge);
    (-x, -y)
}

fn strip(scale: f32) -> i32 {
    (RISE * scale).ceil() as i32
}

fn spring_period_ms() -> u32 {
    (SPRING_RESPONSE / std::f32::consts::TAU * 1000.0).round() as u32
}

fn spring_to(c: &Compositor, to: Vector3) -> Result<SpringVector3NaturalMotionAnimation> {
    let s = c.CreateSpringVector3Animation()?;
    s.SetDampingRatio(SPRING_DAMPING)?;
    s.SetPeriod(duration(spring_period_ms()))?;
    s.SetFinalValue(&IReference::<Vector3>::from(to))?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_reaches_below_every_pose() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            assert!(strip(scale) as f32 >= RISE * scale && RISE >= SINK);
            assert!(strip(scale) as f32 - RISE * scale < 1.0, "no more than needed");
        }
    }

    #[test]
    fn the_spring_settles_in_about_a_third_of_a_second() {
        let w = 1000.0 / spring_period_ms() as f32;
        let z = SPRING_DAMPING;
        let settled = -(0.02 * (1.0 - z * z).sqrt()).ln() / (z * w);
        assert!((0.25..0.35).contains(&settled), "settles in {settled} s");
        let overshoot = (-z * std::f32::consts::PI / (1.0 - z * z).sqrt()).exp();
        assert!(overshoot > 0.01 && overshoot < 0.03, "a touch of overshoot: {overshoot}");
    }
}

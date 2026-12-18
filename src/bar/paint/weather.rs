//! The weather widget: icons, the animated sky, conditions.

use super::*;

pub(in crate::bar) const SUN: &str = "M12 7.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9zM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4";

pub(in crate::bar) const MOON: &str = "M19.5 14.5A7.8 7.8 0 1 1 9.5 4.5a6.3 6.3 0 0 0 10 10z";

pub(in crate::bar) const CLOUD: &str = "M7 18.5h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 7 11a3.75 3.75 0 0 0 0 7.5z";

pub(in crate::bar) const CLOUD_SUN: &str = "M8.5 3.5V5M3.5 8.5H5M5 5l1 1M12 5l-1 1M5.6 11.3a3 3 0 1 1 5.4-2.8M9 19.5h8.5a3.5 3.5 0 0 0 .4-6.98A4.8 4.8 0 0 0 9 13a3.25 3.25 0 0 0 0 6.5z";

pub(in crate::bar) const FOG: &str = "M4 8.5h16M6.5 12.5h11M4 16.5h16";

pub(in crate::bar) const RAIN: &str =
    "M7 14.5h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 7 7a3.75 3.75 0 0 0 0 7.5zM8.5 17.5l-1 2.5M12.5 17.5l-1 2.5M16.5 17.5l-1 2.5";

pub(in crate::bar) const SNOW: &str =
    "M7 14.5h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 7 7a3.75 3.75 0 0 0 0 7.5zM8.5 18.5h.01M12 20.5h.01M15.5 18.5h.01";

pub(in crate::bar) const CLOUD_HI: &str = "M7 14.5h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 7 7a3.75 3.75 0 0 0 0 7.5z";

pub(in crate::bar) const BOLT_LOW: &str = "M12.5 15l-2 3.5h3L11.5 22";

pub(in crate::bar) const STORM: &str = "M7 14.5h10a4 4 0 0 0 .5-7.97A5.5 5.5 0 0 0 7 7a3.75 3.75 0 0 0 0 7.5zM12.5 15l-2 3.5h3L11.5 22";

impl Painter {
    pub(in crate::bar) fn weather(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, r: D2D_RECT_F, v: bool, m: &Model) {
        let w = m.live.weather.as_ref();
        let (code, day) = (w.and_then(|w| w.code), w.is_none_or(|w| w.day));
        let temp = w.and_then(|w| w.temp).map_or("--".to_owned(), |t| format!("{}°", t.round() as i32));
        let c = center(&r);
        let t = m.styles.weather_animate.then_some(m.live.anim);
        match m.styles.weather {
            WeatherStyle::Icon => self.sky_icon(ctx, brush, code, day, c, 22.0, t),
            WeatherStyle::Temp => self.text(ctx, brush, &temp, &self.fonts.big, r, DWRITE_TEXT_ALIGNMENT_CENTER, WHITE),
            WeatherStyle::Full | WeatherStyle::Scene if v => {
                if m.styles.weather == WeatherStyle::Scene {
                    self.sky(ctx, inset(r, 3.0), code, day, t);
                }
                self.sky_icon(ctx, brush, code, day, Vector2::new(c.x, r.top + 16.0), 20.0, t);
                self.text(
                    ctx,
                    brush,
                    &temp,
                    &self.fonts.device,
                    rect(r.left, r.top + 30.0, r.right - r.left, 18.0),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                    WHITE,
                );
            }
            WeatherStyle::Full => {
                self.sky_icon(ctx, brush, code, day, Vector2::new(r.left + 20.0, c.y), 22.0, t);
                self.text(
                    ctx,
                    brush,
                    &temp,
                    &self.fonts.big,
                    rect(r.left + 34.0, r.top, r.right - r.left - 36.0, r.bottom - r.top),
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                    WHITE,
                );
            }
            WeatherStyle::Scene => {
                let sky = D2D_RECT_F { left: r.left + 3.0, top: r.top + 5.0, right: r.right - 3.0, bottom: r.bottom - 5.0 };
                self.sky(ctx, sky, code, day, t);
                self.sky_icon(ctx, brush, code, day, Vector2::new(sky.left + 22.0, c.y), 24.0, t);
                self.text(
                    ctx,
                    brush,
                    &temp,
                    &self.fonts.big,
                    rect(sky.left + 40.0, sky.top, sky.right - sky.left - 46.0, sky.bottom - sky.top),
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                    WHITE,
                );
            }
        }
    }

    pub(in crate::bar) fn sky(&mut self, ctx: &ID2D1DeviceContext, r: D2D_RECT_F, code: Option<u8>, day: bool, t: Option<f32>) {
        let (top, bottom) = match (code, day) {
            (_, false) => (rgba(0.07, 0.09, 0.24, 1.0), rgba(0.20, 0.21, 0.42, 1.0)),
            (Some(0 | 1), true) => (rgba(0.30, 0.58, 0.98, 1.0), rgba(0.60, 0.80, 1.0, 1.0)),
            (Some(71..=77 | 85 | 86), true) => (rgba(0.56, 0.65, 0.80, 1.0), rgba(0.84, 0.88, 0.95, 1.0)),
            (Some(51..=67 | 80..=82 | 95..=99), true) => (rgba(0.25, 0.30, 0.40, 1.0), rgba(0.44, 0.49, 0.58, 1.0)),
            _ => (rgba(0.42, 0.53, 0.68, 1.0), rgba(0.66, 0.73, 0.83, 1.0)),
        };
        let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: top }, D2D1_GRADIENT_STOP { position: 1.0, color: bottom }];
        unsafe {
            let Ok(stops) = ID2D1RenderTarget::CreateGradientStopCollection(ctx, &stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else {
                return;
            };
            let line =
                D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2::new(0.0, r.top), endPoint: Vector2::new(0.0, r.bottom) };
            let Ok(g) = ctx.CreateLinearGradientBrush(&line, None, &stops) else { return };
            ctx.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: 10.0, radiusY: 10.0 }, &g);
            if !day && matches!(code, Some(0 | 1 | 2) | None) {
                let Ok(b) = ctx.CreateSolidColorBrush(&WHITE, None) else { return };
                for (i, (fx, fy)) in [(0.55f32, 0.25f32), (0.72, 0.55), (0.88, 0.3), (0.62, 0.78)].into_iter().enumerate() {
                    let a = t.map_or(0.7, |t| 0.45 + 0.4 * (t * 1.7 + i as f32 * 2.1).sin().abs());
                    b.SetColor(&with_alpha(WHITE, a));
                    let p = Vector2::new(r.left + fx * (r.right - r.left), r.top + fy * (r.bottom - r.top));
                    ctx.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 0.9, radiusY: 0.9 }, &b);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::bar) fn sky_icon(
        &mut self,
        ctx: &ID2D1DeviceContext,
        brush: &ID2D1SolidColorBrush,
        code: Option<u8>,
        day: bool,
        c: Vector2,
        size: f32,
        t: Option<f32>,
    ) {
        let still = weather_glyph(code, day);
        let Some(t) = t else { return self.glyph(ctx, brush, still, c, size, Ink::Stroke(1.8), WHITE) };
        let k = size / 24.0;
        let (x0, y0) = (c.x - size / 2.0, c.y - size / 2.0);
        let drift = Matrix3x2::translation((t * 0.8).sin() * 1.2 * k, 0.0) * self.base;
        match code {
            Some(0) if day => {
                let turn = Matrix3x2::rotation_around((t * 12.0) % 360.0, c) * self.base;
                self.path_in(ctx, brush, turn, SUN, 24.0, x0, y0, size, Ink::Stroke(1.8), WHITE);
            }
            Some(51..=67 | 80..=82 | 71..=77 | 85 | 86 | 95..=99) => {
                self.path_in(ctx, brush, drift, CLOUD_HI, 24.0, x0, y0, size, Ink::Stroke(1.8), WHITE);
                match code {
                    Some(95..=99) => {
                        let f = t % 3.6;
                        let a = if f < 0.12 || (0.22..0.3).contains(&f) { 1.0 } else { 0.35 };
                        self.path(ctx, brush, BOLT_LOW, 24.0, x0, y0, size, Ink::Stroke(1.8), with_alpha(rgba(1.0, 0.9, 0.45, 1.0), a));
                    }
                    Some(71..=77 | 85 | 86) => {
                        for i in 0..3 {
                            let ph = (t * 0.45 + i as f32 * 0.33) % 1.0;
                            let x = [8.5, 12.0, 15.5][i] + (t * 2.0 + i as f32).sin() * 0.8;
                            let p = Vector2::new(x0 + x * k, y0 + (16.0 + ph * 6.0) * k);
                            unsafe {
                                brush.SetColor(&with_alpha(WHITE, 1.0 - ph));
                                ctx.FillEllipse(&D2D1_ELLIPSE { point: p, radiusX: 0.95 * k, radiusY: 0.95 * k }, brush);
                            }
                        }
                    }
                    _ => {
                        for i in 0..3 {
                            let ph = (t * 1.4 + i as f32 * 0.37) % 1.0;
                            let x = [8.5, 12.5, 16.5][i];
                            fill(
                                ctx,
                                brush,
                                rect(x0 + (x - 0.6) * k, y0 + (16.0 + ph * 5.5) * k, 1.3 * k, 2.8 * k),
                                0.6 * k,
                                with_alpha(WHITE, 1.0 - ph),
                            );
                        }
                    }
                }
            }
            Some(1 | 2 | 3 | 45 | 48) => self.path_in(ctx, brush, drift, still, 24.0, x0, y0, size, Ink::Stroke(1.8), WHITE),
            _ => {
                let rock = Matrix3x2::rotation_around(6.0 * (t * 0.7).sin(), c) * self.base;
                self.path_in(ctx, brush, rock, still, 24.0, x0, y0, size, Ink::Stroke(1.8), WHITE);
            }
        }
    }
}

pub fn conditions(code: Option<u8>) -> &'static str {
    t(match code {
        Some(0) => "Ciel dégagé",
        Some(1 | 2) => "Peu nuageux",
        Some(3) => "Couvert",
        Some(45 | 48) => "Brouillard",
        Some(51..=57) => "Bruine",
        Some(61..=67) => "Pluie",
        Some(71..=77) => "Neige",
        Some(80..=82) => "Averses",
        Some(85 | 86) => "Averses de neige",
        Some(95..=99) => "Orage",
        _ => "Météo",
    })
}

pub(in crate::bar) fn weather_glyph(code: Option<u8>, day: bool) -> &'static str {
    match code {
        Some(0) => {
            if day {
                SUN
            } else {
                MOON
            }
        }
        Some(1 | 2) => {
            if day {
                CLOUD_SUN
            } else {
                MOON
            }
        }
        Some(3) => CLOUD,
        Some(45 | 48) => FOG,
        Some(51..=67 | 80..=82) => RAIN,
        Some(71..=77 | 85 | 86) => SNOW,
        Some(95..=99) => STORM,
        _ => CLOUD,
    }
}

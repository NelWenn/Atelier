//! The usage widget: CPU, memory, GPU, disk and network.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Metric {
    GpuTemp,
    Cpu,
    Ram,
    Gpu,
    Disk,
    Net,
}

impl Metric {
    pub(in crate::bar) fn parse(v: &str) -> Option<Metric> {
        Some(match v {
            "gpu_temp" => Metric::GpuTemp,
            "cpu" => Metric::Cpu,
            "ram" => Metric::Ram,
            "gpu" => Metric::Gpu,
            "disk" => Metric::Disk,
            "net" => Metric::Net,
            _ => return None,
        })
    }

    pub(in crate::bar) fn label(self) -> &'static str {
        match self {
            Metric::GpuTemp | Metric::Gpu => "GPU",
            Metric::Cpu => "CPU",
            Metric::Ram => "RAM",
            Metric::Disk => t("Disque"),
            Metric::Net => t("Réseau"),
        }
    }

    pub fn level(self, v: f32) -> f32 {
        match self {
            Metric::Net => ((v.max(1.0).log10() - 3.0) / 5.0).clamp(0.0, 1.0),
            _ => (v / 100.0).clamp(0.0, 1.0),
        }
    }

    pub(in crate::bar) fn value(self, v: Option<f32>, short: bool) -> String {
        let Some(v) = v else { return "--".into() };
        match (self, short) {
            (Metric::GpuTemp, false) => format!("{}{}°C", v.round() as i32, nbsp()),
            (Metric::GpuTemp, true) => format!("{}°", v.round() as i32),
            (Metric::Net, _) => rate(v, short),
            (_, false) => percent(v),
            (_, true) => format!("{}%", v.round() as i32),
        }
    }

    pub fn text(self, v: Option<f32>) -> String {
        format!("{} {}", self.label(), self.value(v, false))
    }

    pub(in crate::bar) fn text_w(self) -> f32 {
        match self {
            Metric::Disk => 76.0,
            Metric::Net => 86.0,
            Metric::GpuTemp => 66.0,
            _ => 60.0,
        }
    }
}

impl Painter {
    pub(super) unsafe fn usage(&mut self, ctx: &ID2D1DeviceContext, brush: &ID2D1SolidColorBrush, s: &Spot, e: &Elem, m: &Model) {
        let pushed = self.push(ctx, e.show.get());
        let b = cell(s, m);
        let c = center(&b);
        let key = Hover::Elem(Key::Usage);
        unsafe { ctx.SetTransform(&self.lift(m, &key, c, e.show.get(), 1.0, 0.0)) };
        let colors = [GREEN, self.accent, BLUE];
        let slots = m.styles.metrics.iter().zip(m.gauges).zip(m.live.metrics).zip(colors);
        match m.styles.usage {
            UsageStyle::Rings => {
                for ((((metric, level), raw), color), r) in slots.zip([18.0, 12.8, 7.6]) {
                    if metric.is_some() {
                        self.ring(ctx, brush, c, r, raw.map(|_| level), color, 3.8);
                    }
                }
            }
            UsageStyle::Bars => {
                let n = m.styles.metrics.iter().flatten().count() as f32;
                let mut x = c.x - (n - 1.0) * 6.0;
                for (((metric, level), raw), color) in slots {
                    if metric.is_none() {
                        continue;
                    }
                    let track = rect(x - 3.0, c.y - 14.0, 6.0, 28.0);
                    self.fill_of(ctx, brush, track, 3.0, with_alpha(color, 0.22));
                    if raw.is_some() && level > 0.0 {
                        let h = (28.0 * level).max(6.0);
                        self.fill_of(ctx, brush, rect(track.left, track.bottom - h, 6.0, h), 3.0, color);
                    }
                    x += 12.0;
                }
            }
            UsageStyle::Column if !m.edge.vertical() => {
                let n = m.styles.metrics.iter().flatten().count() as f32;
                let mut y = c.y - n * 13.0 / 2.0;
                for (((metric, _), raw), color) in slots {
                    let Some(metric) = metric else { continue };
                    self.fill_of(ctx, brush, rect(b.left + 6.0, y + 4.5, 4.0, 4.0), 2.0, color);
                    self.text(
                        ctx,
                        brush,
                        &metric.text(raw),
                        &self.fonts.value,
                        rect(b.left + 13.0, y, b.right - b.left - 15.0, 13.0),
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        WHITE,
                    );
                    y += 13.0;
                }
            }
            UsageStyle::Text | UsageStyle::Column => {
                let v = m.edge.vertical();
                let mut at = if v { b.top + 4.0 } else { b.left + 5.0 };
                for (((metric, _), raw), _) in slots {
                    let Some(metric) = metric else { continue };
                    if v {
                        let row = rect(b.left, at, b.right - b.left, 26.0);
                        self.lines(
                            ctx,
                            brush,
                            row,
                            (metric.label(), &self.fonts.tiny, SECONDARY),
                            (&metric.value(raw, true), &self.fonts.value, WHITE),
                            6.0,
                        );
                        at += 26.0;
                    } else {
                        let w = metric.text_w();
                        self.text(
                            ctx,
                            brush,
                            &metric.text(raw),
                            &self.fonts.value,
                            rect(at, b.top, w, b.bottom - b.top),
                            DWRITE_TEXT_ALIGNMENT_CENTER,
                            WHITE,
                        );
                        at += w;
                    }
                }
            }
        }
        unsafe { ctx.SetTransform(&self.base) };
        self.pop(ctx, pushed);
    }
}

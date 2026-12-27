//! Text formats, text measuring, and Segoe Fluent Icons glyphs.

use super::*;
pub(crate) const G_CHECK: &str = "\u{E73E}";
pub(crate) const G_CHEVRON: &str = "\u{E70D}";
pub(crate) const G_ADD: &str = "\u{E710}";
pub(crate) const G_GEAR: &str = "\u{E713}";
pub(crate) const G_CLOSE: &str = "\u{E711}";
pub(crate) const G_OPEN: &str = "\u{2197}";
pub(crate) const G_FIND: &str = "\u{E721}";
pub(crate) const G_UNDO: &str = "\u{E7A7}";
pub(crate) const G_RESET: &str = "\u{E72C}";
pub(crate) const G_REDO: &str = "\u{E7A6}";
pub(crate) const G_MINIMIZE: &str = "\u{E921}";
pub(crate) const G_MAXIMIZE: &str = "\u{E922}";
pub(crate) const G_RESTORE: &str = "\u{E923}";
pub(crate) const G_CLOSE_WINDOW: &str = "\u{E8BB}";

pub(crate) struct Fonts {
    pub(crate) dw: IDWriteFactory,
    pub(crate) brand: IDWriteTextFormat,
    pub(crate) center: IDWriteTextFormat,
    pub(crate) caption: IDWriteTextFormat,
    pub(crate) caption_end: IDWriteTextFormat,
    pub(crate) h1: IDWriteTextFormat,
    pub(crate) title: IDWriteTextFormat,
    pub(crate) about: IDWriteTextFormat,
    pub(crate) line: IDWriteTextFormat,
    pub(crate) detail: IDWriteTextFormat,
    pub(crate) detail_end: IDWriteTextFormat,
    pub(crate) note: IDWriteTextFormat,
    pub(crate) line_sm: IDWriteTextFormat,
    pub(crate) strong_sm: IDWriteTextFormat,
    pub(crate) small: IDWriteTextFormat,
    pub(crate) chip: IDWriteTextFormat,
    pub(crate) badge: IDWriteTextFormat,
    pub(crate) label: IDWriteTextFormat,
    pub(crate) glyph_sm: IDWriteTextFormat,
    pub(crate) icon: IDWriteTextFormat,
    pub(crate) glyph: IDWriteTextFormat,
    pub(crate) glyph_lg: IDWriteTextFormat,
    pub(crate) widths: RefCell<HashMap<(u64, usize), f32>>,
}

thread_local! {
    static WIDE: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

// One reused UTF-16 buffer: not re-entrant.
pub(crate) fn wide<R>(s: &str, f: impl FnOnce(&[u16]) -> R) -> R {
    WIDE.with(|b| {
        let mut b = b.borrow_mut();
        b.clear();
        b.extend(s.encode_utf16());
        f(&b)
    })
}

impl Fonts {
    pub(crate) fn new() -> Result<Self> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let locale = crate::sys::i18n::locale();
            let format = |family: PCWSTR, size: f32, weight: DWRITE_FONT_WEIGHT| {
                dw.CreateTextFormat(
                    family,
                    None::<&IDWriteFontCollection>,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    PCWSTR(locale.as_ptr()),
                )
            };
            let trimmed = |format: &IDWriteTextFormat| -> Result<()> {
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let sign = dw.CreateEllipsisTrimmingSign(format)?;
                let trim = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 };
                format.SetTrimming(&trim, &sign)
            };
            let one_line = |format: IDWriteTextFormat| -> Result<IDWriteTextFormat> {
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                trimmed(&format)?;
                Ok(format)
            };
            let centred = |format: IDWriteTextFormat| -> Result<IDWriteTextFormat> {
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                one_line(format)
            };
            let top = |format: IDWriteTextFormat| -> Result<IDWriteTextFormat> {
                trimmed(&format)?;
                Ok(format)
            };
            let (display, text, icons) = (w!("Segoe UI Variable Display"), w!("Segoe UI Variable Text"), w!("Segoe Fluent Icons"));
            Ok(Self {
                brand: one_line(format(display, 14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?,
                center: centred(format(text, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                caption: one_line(format(text, 11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?,
                caption_end: {
                    let f = one_line(format(text, 12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?;
                    f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
                    f
                },
                h1: top(format(display, 22.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?,
                title: one_line(format(display, 15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?,
                about: top(format(text, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                line: one_line(format(text, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                detail: one_line(format(text, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                detail_end: {
                    let f = one_line(format(text, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?)?;
                    f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_TRAILING)?;
                    f
                },
                note: format(text, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?,
                line_sm: one_line(format(text, 13.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                strong_sm: one_line(format(text, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?,
                small: centred(format(text, 11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?,
                chip: centred(format(text, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                badge: centred(format(icons, 8.0, DWRITE_FONT_WEIGHT_BOLD)?)?,
                label: centred(format(text, 12.0, DWRITE_FONT_WEIGHT_SEMI_BOLD)?)?,
                glyph_sm: centred(format(icons, 10.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                icon: centred(format(icons, 12.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                glyph: centred(format(icons, 16.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                glyph_lg: centred(format(icons, 20.0, DWRITE_FONT_WEIGHT_NORMAL)?)?,
                widths: RefCell::new(HashMap::new()),
                dw,
            })
        }
    }

    pub(crate) fn layout(&self, s: &str, format: &IDWriteTextFormat, w: f32, h: f32) -> Option<IDWriteTextLayout> {
        wide(s, |s| unsafe { self.dw.CreateTextLayout(s, format, w.max(1.0), h.max(1.0)).ok() })
    }

    pub(crate) fn width(&self, s: &str, format: &IDWriteTextFormat) -> f32 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut h);
        let key = (h.finish(), format.as_raw() as usize);
        if let Some(&w) = self.widths.borrow().get(&key) {
            return w;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        let w = self
            .layout(s, format, 10_000.0, 100.0)
            .map_or(0.0, |l| unsafe { l.GetMetrics(&mut m).map_or(0.0, |_| m.widthIncludingTrailingWhitespace) });
        let mut widths = self.widths.borrow_mut();
        if widths.len() > 512 {
            widths.clear();
        }
        widths.insert(key, w);
        w
    }
}

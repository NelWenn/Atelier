//! A minimal SVG path parser for the glyphs.

use windows::Foundation::Numerics::Vector2;
use windows::Win32::Foundation::E_INVALIDARG;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::core::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Quad(f32, f32, f32, f32),
    Arc { rx: f32, ry: f32, rot: f32, large: bool, sweep: bool, x: f32, y: f32 },
    Close,
}

pub fn parse(d: &str) -> Option<Vec<Seg>> {
    let b = d.as_bytes();
    let (mut i, mut out) = (0, Vec::new());
    let (mut cx, mut cy, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut ctrl: Option<(f32, f32)> = None;
    let mut cmd = 0u8;
    let mut after_close = false;
    loop {
        skip(b, &mut i);
        let Some(&c) = b.get(i) else { break };
        if c.is_ascii_alphabetic() {
            cmd = c;
            i += 1;
        } else if cmd == 0 {
            return None;
        }
        if cmd.eq_ignore_ascii_case(&b'z') {
            out.push(Seg::Close);
            (cx, cy, ctrl, after_close) = (sx, sy, None, true);
            continue;
        }
        let up = cmd.to_ascii_uppercase();
        let (ox, oy) = if cmd.is_ascii_lowercase() { (cx, cy) } else { (0.0, 0.0) };
        if after_close && up != b'M' {
            out.push(Seg::Move(cx, cy));
        }
        after_close = false;
        let mut n = || num(b, &mut i);
        let seg = match up {
            b'M' => {
                let (x, y) = (n()? + ox, n()? + oy);
                (sx, sy) = (x, y);
                cmd = if cmd == b'm' { b'l' } else { b'L' };
                Seg::Move(x, y)
            }
            b'L' => Seg::Line(n()? + ox, n()? + oy),
            b'H' => Seg::Line(n()? + ox, cy),
            b'V' => Seg::Line(cx, n()? + oy),
            b'C' => Seg::Cubic(n()? + ox, n()? + oy, n()? + ox, n()? + oy, n()? + ox, n()? + oy),
            b'S' => {
                let (x1, y1) = ctrl.map_or((cx, cy), |(px, py)| (2.0 * cx - px, 2.0 * cy - py));
                Seg::Cubic(x1, y1, n()? + ox, n()? + oy, n()? + ox, n()? + oy)
            }
            b'Q' => Seg::Quad(n()? + ox, n()? + oy, n()? + ox, n()? + oy),
            b'A' => {
                let (rx, ry, rot) = (n()?.abs(), n()?.abs(), n()?);
                let (large, sweep) = (flag(b, &mut i)?, flag(b, &mut i)?);
                let (x, y) = (num(b, &mut i)? + ox, num(b, &mut i)? + oy);
                if rx == 0.0 || ry == 0.0 { Seg::Line(x, y) } else { Seg::Arc { rx, ry, rot, large, sweep, x, y } }
            }
            _ => return None,
        };
        ctrl = match seg {
            Seg::Cubic(_, _, x2, y2, ..) => Some((x2, y2)),
            _ => None,
        };
        (cx, cy) = match seg {
            Seg::Move(x, y) | Seg::Line(x, y) | Seg::Cubic(.., x, y) | Seg::Quad(.., x, y) | Seg::Arc { x, y, .. } => (x, y),
            Seg::Close => (cx, cy),
        };
        out.push(seg);
    }
    Some(out)
}

fn skip(b: &[u8], i: &mut usize) {
    while b.get(*i).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
        *i += 1;
    }
}

fn num(b: &[u8], i: &mut usize) -> Option<f32> {
    skip(b, i);
    let start = *i;
    if matches!(b.get(*i), Some(b'+' | b'-')) {
        *i += 1;
    }
    let (mut dot, mut digits) = (false, false);
    while let Some(&c) = b.get(*i) {
        match c {
            b'0'..=b'9' => digits = true,
            b'.' if !dot => dot = true,
            b'e' | b'E' if digits => {
                *i += 1;
                if matches!(b.get(*i), Some(b'+' | b'-')) {
                    *i += 1;
                }
                while b.get(*i).is_some_and(u8::is_ascii_digit) {
                    *i += 1;
                }
                break;
            }
            _ => break,
        }
        *i += 1;
    }
    if !digits {
        return None;
    }
    std::str::from_utf8(&b[start..*i]).ok()?.parse().ok()
}

fn flag(b: &[u8], i: &mut usize) -> Option<bool> {
    skip(b, i);
    let f = match b.get(*i)? {
        b'0' => false,
        b'1' => true,
        _ => return None,
    };
    *i += 1;
    Some(f)
}

pub fn geometry(factory: &ID2D1Factory, d: &str) -> Result<ID2D1PathGeometry> {
    let segs = parse(d).ok_or_else(|| Error::from(E_INVALIDARG))?;
    let v = Vector2::new;
    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        let mut open = false;
        for s in segs {
            match s {
                Seg::Move(x, y) => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                }
                Seg::Line(x, y) => sink.AddLine(v(x, y)),
                Seg::Cubic(x1, y1, x2, y2, x, y) => {
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(x2, y2), point3: v(x, y) })
                }
                Seg::Quad(x1, y1, x, y) => sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(x1, y1), point2: v(x, y) }),
                Seg::Arc { rx, ry, rot, large, sweep, x, y } => sink.AddArc(&D2D1_ARC_SEGMENT {
                    point: v(x, y),
                    size: D2D_SIZE_F { width: rx, height: ry },
                    rotationAngle: rot,
                    sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                    arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                }),
                Seg::Close => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                }
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(geo)
    }
}

#[cfg(test)]
mod tests {
    use super::{Seg::*, parse};

    #[test]
    fn relative_lines_and_implicit_repeats() {
        assert_eq!(
            parse("M5 8l4 4-4 4M11 16h8").unwrap(),
            vec![Move(5.0, 8.0), Line(9.0, 12.0), Line(5.0, 16.0), Move(11.0, 16.0), Line(19.0, 16.0)]
        );
    }

    #[test]
    fn compact_numbers() {
        assert_eq!(parse("M1.5.5l-1-.5").unwrap(), vec![Move(1.5, 0.5), Line(0.5, 0.0)]);
        assert_eq!(parse("m1e1 2E-1").unwrap(), vec![Move(10.0, 0.2)]);
    }

    #[test]
    fn arcs_close_and_restart() {
        let s = parse("M12 3a9 9 0 1 0 0 18zl1 0").unwrap();
        assert_eq!(s[1], Arc { rx: 9.0, ry: 9.0, rot: 0.0, large: true, sweep: false, x: 12.0, y: 21.0 });
        assert_eq!(&s[2..], &[Close, Move(12.0, 3.0), Line(13.0, 3.0)]);
    }

    #[test]
    fn smooth_cubic_reflects_control_point() {
        let s = parse("M0 0C1 1 2 1 3 0S5 -1 6 0").unwrap();
        assert_eq!(s[2], Cubic(4.0, -1.0, 5.0, -1.0, 6.0, 0.0));
    }

    #[test]
    fn malformed() {
        assert!(parse("5 5").is_none());
        assert!(parse("M1").is_none());
        assert!(parse("M1 1 X").is_none());
        assert!(parse("M0 0A1 1 0 2 0 1 1").is_none());
    }
}

//! The launcher's calculator: arithmetic with percentages and functions, unit conversions, number bases.

use super::i18n::english;

#[derive(Clone, PartialEq, Debug)]
pub struct Answer {
    pub shown: String,
    // Without the thousands' spaces.
    pub copied: String,
}

// None unless the whole text is a calculation.
pub fn answer(text: &str) -> Option<Answer> {
    let text = text.trim().to_lowercase();
    let text = text.strip_suffix('=').unwrap_or(&text).trim();
    if !text.contains(|c: char| c.is_ascii_digit() || c == '(') {
        return None;
    }
    converted(text).or_else(|| {
        let tokens = tokens(text.trim_end_matches(['+', '-', '*', '/', '×', '÷', '^', '(', ' ']))?;
        let bare = match tokens.as_slice() {
            [_] | [Token::Op('-' | '+'), Token::Num(_)] | [Token::Num(_), Token::Op('%' | '°')] => true,
            _ => false,
        };
        (!bare).then(|| value(tokens)).flatten().map(|v| said(v, 12, ""))
    })
}

#[derive(Clone, PartialEq, Debug)]
enum Token {
    Num(f64),
    Op(char),
    Word(String),
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let c: Vec<char> = text.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            ch if ch.is_whitespace() => i += 1,
            '0' if matches!(c.get(i + 1), Some('x' | 'b')) && c.get(i + 2).is_some_and(char::is_ascii_hexdigit) => {
                let radix = if c[i + 1] == 'x' { 16 } else { 2 };
                let digits: String = c[i + 2..].iter().take_while(|d| d.is_digit(radix)).collect();
                out.push(Token::Num(i64::from_str_radix(&digits, radix).ok()? as f64));
                i += 2 + digits.len();
            }
            ch if ch.is_ascii_digit() || (matches!(ch, '.' | ',') && digit(i + 1)) => {
                let mut number = String::new();
                loop {
                    match c.get(i) {
                        Some(&d) if d.is_ascii_digit() || (matches!(d, '.' | ',') && digit(i + 1)) => number.push(d),
                        // 10 000: a space before exactly three digits groups them.
                        Some(s) if s.is_whitespace() && (1..=3).all(|k| digit(i + k)) && !digit(i + 4) => {}
                        _ => break,
                    }
                    i += 1;
                }
                out.push(Token::Num(number_of(&number)?));
            }
            ch if ch.is_alphabetic() => {
                let word: String = c[i..].iter().take_while(|w| w.is_alphabetic()).collect();
                i += word.chars().count();
                out.push(match word.as_str() {
                    "x" | "fois" | "times" | "de" | "of" => Token::Op('*'),
                    "plus" => Token::Op('+'),
                    "moins" | "minus" => Token::Op('-'),
                    "mod" => Token::Op('m'),
                    _ => Token::Word(word),
                });
            }
            ch => {
                out.push(Token::Op(match ch {
                    '×' | '·' => '*',
                    '÷' | ':' => '/',
                    '−' | '–' => '-',
                    '+' | '-' | '*' | '/' | '^' | '%' | '!' | '(' | ')' | '°' | '√' => ch,
                    _ => return None,
                }));
                i += 1;
            }
        }
    }
    Some(out)
}

// A single comma or point is the decimal one; with both, the last is.
fn number_of(s: &str) -> Option<f64> {
    let marks = s.matches(['.', ',']).count();
    let mixed = s.contains('.') && s.contains(',');
    let decimal = if marks == 1 || mixed { s.rfind(['.', ',']) } else { None };
    let plain: String =
        s.char_indices().filter_map(|(i, c)| if c.is_ascii_digit() { Some(c) } else { (Some(i) == decimal).then_some('.') }).collect();
    plain.parse().ok()
}

fn value(tokens: Vec<Token>) -> Option<f64> {
    let mut p = Parser { tokens, at: 0, depth: 0 };
    let v = p.sum()?;
    (p.at == p.tokens.len() && v.is_finite()).then_some(v)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    depth: u8,
}

impl Parser {
    fn op(&self) -> Option<char> {
        match self.tokens.get(self.at) {
            Some(Token::Op(c)) => Some(*c),
            _ => None,
        }
    }

    fn eat(&mut self, want: char) -> bool {
        let hit = self.op() == Some(want);
        self.at += usize::from(hit);
        hit
    }

    // 200 + 10 % adds a tenth of 200.
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        while let Some(sign @ ('+' | '-')) = self.op() {
            self.at += 1;
            let from = self.at;
            let mut by = self.product()?;
            if self.at == from + 2 && self.tokens[from + 1] == Token::Op('%') {
                by *= v;
            }
            v = if sign == '+' { v + by } else { v - by };
        }
        Some(v)
    }

    fn product(&mut self) -> Option<f64> {
        let mut v = self.signed()?;
        loop {
            if self.eat('*') {
                v *= self.signed()?;
            } else if self.eat('/') {
                v /= self.signed()?;
            } else if self.eat('m') {
                v %= self.signed()?;
            } else if matches!(self.tokens.get(self.at), Some(Token::Op('(' | '√') | Token::Word(_)))
                && matches!(self.tokens.get(self.at - 1), Some(Token::Num(_) | Token::Op(')')))
            {
                v *= self.power()?;
            } else {
                return Some(v);
            }
        }
    }

    fn signed(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 60 {
            return None;
        }
        let v = if self.eat('-') {
            -self.signed()?
        } else if self.eat('+') {
            self.signed()?
        } else {
            self.power()?
        };
        self.depth -= 1;
        Some(v)
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.marked()?;
        if self.eat('^') { Some(base.powf(self.signed()?)) } else { Some(base) }
    }

    fn marked(&mut self) -> Option<f64> {
        let mut v = self.atom()?;
        loop {
            if self.eat('!') {
                if v.fract() != 0.0 || !(0.0..=170.0).contains(&v) {
                    return None;
                }
                v = (1..=v as u32).map(f64::from).product();
            } else if self.eat('°') {
                v = v.to_radians();
            } else if self.op() == Some('%') {
                self.at += 1;
                // 10 % 3 is a remainder.
                if matches!(self.tokens.get(self.at), Some(Token::Num(_) | Token::Op('('))) {
                    v %= self.atom()?;
                } else {
                    v /= 100.0;
                }
            } else {
                return Some(v);
            }
        }
    }

    fn atom(&mut self) -> Option<f64> {
        let token = self.tokens.get(self.at)?.clone();
        self.at += 1;
        match token {
            Token::Num(n) => Some(n),
            Token::Op('(') => {
                self.depth += 1;
                let v = if self.depth > 60 { None } else { self.sum() }?;
                self.depth -= 1;
                // Still being typed: the end closes it.
                (self.eat(')') || self.at == self.tokens.len()).then_some(v)
            }
            Token::Op('√') => Some(self.atom()?.sqrt()),
            Token::Op(_) => None,
            Token::Word(w) => {
                let f: fn(f64) -> f64 = match w.as_str() {
                    "pi" | "π" => return Some(std::f64::consts::PI),
                    "e" => return Some(std::f64::consts::E),
                    "sqrt" | "racine" => f64::sqrt,
                    "sin" => f64::sin,
                    "cos" => f64::cos,
                    "tan" => f64::tan,
                    "asin" => f64::asin,
                    "acos" => f64::acos,
                    "atan" => f64::atan,
                    "ln" => f64::ln,
                    "log" => f64::log10,
                    "exp" => f64::exp,
                    "abs" => f64::abs,
                    "round" | "arrondi" => f64::round,
                    "floor" => f64::floor,
                    "ceil" => f64::ceil,
                    _ => return None,
                };
                Some(f(self.atom()?))
            }
        }
    }
}

// What it measures, its size in that measure's base unit, what is added for the base, its symbol and names.
type Unit = (u8, f64, f64, &'static str, &'static str);

const UNITS: &[Unit] = &[
    (0, 0.001, 0.0, "mm", "mm|millimetre|millimetres"),
    (0, 0.01, 0.0, "cm", "cm|centimetre|centimetres|centimeters"),
    (0, 1.0, 0.0, "m", "m|metre|metres|meter|meters"),
    (0, 1000.0, 0.0, "km", "km|kilometre|kilometres|kilometers"),
    (0, 0.0254, 0.0, "in", "in|inch|inches|pouce|pouces"),
    (0, 0.3048, 0.0, "ft", "ft|foot|feet|pied|pieds"),
    (0, 0.9144, 0.0, "yd", "yd|yard|yards"),
    (0, 1609.344, 0.0, "mi", "mi|mile|miles"),
    (1, 1e-6, 0.0, "mg", "mg|milligrammes"),
    (1, 0.001, 0.0, "g", "g|gramme|grammes|gram|grams"),
    (1, 1.0, 0.0, "kg", "kg|kilo|kilos|kilogrammes"),
    (1, 1000.0, 0.0, "t", "t|tonne|tonnes"),
    (1, 0.028349523125, 0.0, "oz", "oz|once|onces|ounce|ounces"),
    (1, 0.45359237, 0.0, "lb", "lb|lbs|livre|livres|pound|pounds"),
    (2, 0.001, 0.0, "ml", "ml|millilitres"),
    (2, 0.01, 0.0, "cl", "cl|centilitres"),
    (2, 1.0, 0.0, "l", "l|litre|litres|liter|liters"),
    (2, 1000.0, 0.0, "m³", "m3|m³"),
    (2, 3.785411784, 0.0, "gal", "gal|gallon|gallons"),
    (2, 0.2365882365, 0.0, "cup", "cup|cups|tasse|tasses"),
    (3, 1.0, 0.0, "m/s", "m/s"),
    (3, 1.0 / 3.6, 0.0, "km/h", "km/h|kmh|kph"),
    (3, 0.44704, 0.0, "mph", "mph"),
    (3, 0.514444, 0.0, "kn", "kn|noeud|noeuds|knots"),
    (4, 0.125, 0.0, "bit", "bit|bits"),
    (4, 1.0, 0.0, "o", "o|octet|octets|b|byte|bytes"),
    (4, 1e3, 0.0, "ko", "ko|kb"),
    (4, 1e6, 0.0, "Mo", "mo|mb"),
    (4, 1e9, 0.0, "Go", "go|gb"),
    (4, 1e12, 0.0, "To", "to|tb"),
    (4, 1024.0, 0.0, "Kio", "kio|kib"),
    (4, 1048576.0, 0.0, "Mio", "mio|mib"),
    (4, 1073741824.0, 0.0, "Gio", "gio|gib"),
    (4, 1099511627776.0, 0.0, "Tio", "tio|tib"),
    (5, 0.001, 0.0, "ms", "ms|millisecondes"),
    (5, 1.0, 0.0, "s", "s|sec|seconde|secondes|second|seconds"),
    (5, 60.0, 0.0, "min", "min|minute|minutes"),
    (5, 3600.0, 0.0, "h", "h|heure|heures|hour|hours"),
    (5, 86400.0, 0.0, "j", "j|jour|jours|day|days"),
    (5, 604800.0, 0.0, "sem.", "semaine|semaines|week|weeks"),
    (5, 31557600.0, 0.0, "ans", "an|ans|année|années|year|years"),
    (6, 1.0, 0.0, "m²", "m2|m²"),
    (6, 10000.0, 0.0, "ha", "ha|hectare|hectares"),
    (6, 1e6, 0.0, "km²", "km2|km²"),
    (6, 0.09290304, 0.0, "ft²", "ft2|ft²|sqft"),
    (6, 4046.8564224, 0.0, "ac", "acre|acres"),
    (7, 1.0, 273.15, "°C", "°c|c|celsius"),
    (7, 5.0 / 9.0, 459.67 * 5.0 / 9.0, "°F", "°f|f|fahrenheit"),
    (7, 1.0, 0.0, "K", "k|kelvin"),
];

// "12 km en miles", "255 en hex".
fn converted(text: &str) -> Option<Answer> {
    [" en ", " to ", " vers ", " in ", "->", "→"].iter().find_map(|word| {
        let at = text.rfind(word)?;
        let (from, to) = (text[..at].trim(), text[at + word.len()..].trim());
        let based = |s: String| Some(Answer { shown: s.clone(), copied: s });
        let whole = || tokens(from).and_then(value).filter(|v| v.fract() == 0.0 && v.abs() < 9e15).map(|v| v as i64);
        match to {
            "hex" | "hexa" | "hexadecimal" | "hexadécimal" => return based(format!("0x{:X}", whole()?)),
            "bin" | "binaire" | "binary" => return based(format!("0b{:b}", whole()?)),
            "dec" | "decimal" | "décimal" => return based(whole()?.to_string()),
            _ => {}
        }
        let to = UNITS.iter().find(|u| u.4.split('|').any(|n| n == to))?;
        // The longest name that ends the text, not cut out of a longer word.
        let (unit, name) = UNITS
            .iter()
            .filter(|u| u.0 == to.0)
            .flat_map(|u| u.4.split('|').map(move |n| (u, n)))
            .filter(|(_, n)| from.strip_suffix(n).is_some_and(|rest| !rest.ends_with(char::is_alphabetic)))
            .max_by_key(|(_, n)| n.len())?;
        let v = value(tokens(from.strip_suffix(name)?)?)?;
        let base = v * unit.1 + unit.2;
        Some(said((base - to.2) / to.1, 7, to.3))
    })
}

fn said(v: f64, digits: i32, unit: &str) -> Answer {
    let (shown, copied) = (written(v, digits, true), written(v, digits, false));
    let shown = if unit.is_empty() { shown } else { format!("{shown} {unit}") };
    Answer { shown, copied }
}

fn written(v: f64, digits: i32, grouped: bool) -> String {
    let size = if v == 0.0 { 0 } else { v.abs().log10().floor() as i32 };
    if !(-7..15).contains(&size) {
        return format!("{v:.6e}");
    }
    let mut s = format!("{:.*}", (digits - 1 - size).clamp(0, 12) as usize, v);
    if s.contains('.') {
        s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
    }
    let (whole, part) = s.split_once('.').unwrap_or((&s, ""));
    let (sign, whole) = whole.strip_prefix('-').map_or(("", whole), |w| ("-", w));
    let sign = if whole == "0" && part.is_empty() { "" } else { sign };
    let mut out = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if grouped && i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(if english() { ',' } else { '\u{202F}' });
        }
        out.push(c);
    }
    if !part.is_empty() {
        out.push(if english() { '.' } else { ',' });
        out.push_str(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculations_read_as_people_type_them() {
        let a = |s: &str| answer(s).map(|a| a.copied);
        for (typed, says) in [
            ("2+3*4", "14"),
            ("(2+3)*4", "20"),
            ("(2+3", "5"),
            ("12*3+", "36"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("3x4", "12"),
            ("2(3+4)", "14"),
            ("200 + 10%", "220"),
            ("200 - 10 %", "180"),
            ("15% de 80", "12"),
            ("10 % 3", "1"),
            ("0,1+0,2", "0,3"),
            ("10 000 * 2", "20000"),
            ("1,234.5 * 2", "2469"),
            ("5!", "120"),
            ("sqrt(16)^2", "16"),
            ("sin(30°)", "0,5"),
            ("2pi", "6,28318530718"),
            ("0xff + 1", "256"),
            ("12 km en m", "12000"),
            ("100 km/h en mph", "62,13712"),
            ("20 c en f", "68"),
            ("2 to en go", "2000"),
            ("255 en hex", "0xFF"),
        ] {
            assert_eq!(a(typed).map(|s| s.replace('.', ",")).as_deref(), Some(says), "{typed}");
        }
        for typed in ["", "2026", "-5", "7 zip", "7-zip", "50%", "1/0", "e", "photo", "2 km en kg", "((((", "1 2"] {
            assert_eq!(a(typed), None, "{typed}");
        }
        assert!(a(&"(".repeat(500)).is_none() && a(&format!("{}1", "-".repeat(5000))).is_none());
        assert_eq!(answer("1000*1000").map(|a| a.shown.chars().count()), Some(9));
    }
}

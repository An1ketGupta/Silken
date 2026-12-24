//! Sums and unit conversions, worked out on the PC.

pub struct Answer {
    /// With thousands separators and any unit.
    pub shown: String,
    /// Just the number, for pasting elsewhere.
    pub copy: String,
}

/// Returns nothing unless `q` is clearly a sum or a conversion.
pub fn answer(q: &str) -> Option<Answer> {
    let q = q.trim().trim_start_matches('=').trim_end_matches('=').trim();
    if q.is_empty() || q.len() > 200 { return None }
    if let Some((v, unit)) = convert(&q.to_lowercase()) { return Some(Answer { shown: format!("{} {unit}", show(v, true)), copy: show(v, false) }) }
    let mut p = Parser::new(&q.to_lowercase())?;
    let v = p.sum()?;
    (p.at == p.tokens.len() && p.worked && v.is_finite()).then(|| Answer { shown: show(v, true), copy: show(v, false) })
}

fn show(v: f64, group: bool) -> String {
    if v != 0. && (v.abs() >= 1e15 || v.abs() < 1e-6) { return format!("{:.8e}", v).replace(".00000000e", "e") }
    // Twelve significant digits hide rounding noise such as 0.30000000000000004.
    let whole = if v.abs() >= 1. { v.abs().log10().floor() as i32 + 1 } else { 0 };
    let s = format!("{:.*}", (12 - whole).clamp(0, 10) as usize, v);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    let s = if s == "-0" { "0" } else { s };
    if !group { return s.into() }
    let (sign, rest) = s.strip_prefix('-').map_or(("", s), |r| ("-", r));
    let (int, frac) = rest.split_once('.').map_or((rest, None), |(a, b)| (a, Some(b)));
    let mut out = String::from(sign);
    for (i, c) in int.chars().enumerate() { if i > 0 && (int.len() - i).is_multiple_of(3) { out.push(',') } out.push(c) }
    if let Some(f) = frac { out.push('.'); out.push_str(f) }
    out
}

#[derive(Clone, Debug, PartialEq)]
enum Token { Num(f64), Op(char), Word(String) }

struct Parser { tokens: Vec<Token>, at: usize, worked: bool }

impl Parser {
    fn new(s: &str) -> Option<Self> {
        let c: Vec<char> = s.chars().collect();
        let (mut tokens, mut i) = (vec![], 0);
        while i < c.len() {
            match c[i] {
                ' ' | '\u{a0}' => i += 1,
                '0'..='9' | '.' => {
                    let start = i;
                    while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' || c[i] == ',') { i += 1 }
                    tokens.push(Token::Num(number(&c[start..i].iter().collect::<String>())?));
                }
                '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')' | '!' => { tokens.push(Token::Op(c[i])); i += 1 }
                '×' => { tokens.push(Token::Op('*')); i += 1 }
                '÷' => { tokens.push(Token::Op('/')); i += 1 }
                '−' => { tokens.push(Token::Op('-')); i += 1 }
                '√' => { tokens.push(Token::Word("sqrt".into())); i += 1 }
                'a'..='z' | 'π' => {
                    let start = i;
                    while i < c.len() && c[i].is_alphabetic() { i += 1 }
                    let w: String = c[start..i].iter().collect();
                    tokens.push(match w.as_str() { "x" => Token::Op('*'), "of" => Token::Op('*'), "mod" => Token::Op('m'), _ => Token::Word(w) });
                }
                _ => return None,
            }
        }
        Some(Self { tokens, at: 0, worked: false })
    }
    fn next_is(&mut self, ops: &str) -> Option<char> {
        match self.tokens.get(self.at) { Some(Token::Op(o)) if ops.contains(*o) => { self.at += 1; Some(*o) } _ => None }
    }
    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?.0;
        while let Some(o) = self.next_is("+-") {
            self.worked = true;
            let (r, percent) = self.product()?;
            // "100 + 10%" means ten percent of the hundred.
            let r = if percent { v * r } else { r };
            v = if o == '+' { v + r } else { v - r };
        }
        Some(v)
    }
    /// The value, and whether it is a bare percentage.
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut percent) = self.signed()?;
        while let Some(o) = self.next_is("*/m") {
            (self.worked, percent) = (true, false);
            let r = self.signed()?.0;
            v = match o { '*' => v * r, '/' => v / r, _ => v.rem_euclid(r) };
        }
        Some((v, percent))
    }
    fn signed(&mut self) -> Option<(f64, bool)> {
        if self.next_is("-").is_some() { return self.signed().map(|(v, p)| (-v, p)) }
        if self.next_is("+").is_some() { return self.signed() }
        let v = self.postfix()?;
        if self.next_is("^").is_some() { self.worked = true; return Some((v.0.powf(self.signed()?.0), false)) }
        Some(v)
    }
    fn postfix(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut percent) = (self.atom()?, false);
        while let Some(o) = self.next_is("%!") {
            self.worked = true;
            if o == '%' { (v, percent) = (v / 100., true); continue }
            if v < 0. || v.fract() != 0. || v > 170. { return None }
            v = (1..=v as u32).map(f64::from).product();
        }
        Some((v, percent))
    }
    fn atom(&mut self) -> Option<f64> {
        let t = self.tokens.get(self.at)?.clone();
        self.at += 1;
        match t {
            Token::Num(n) => Some(n),
            Token::Op('(') => { let v = self.sum()?; self.next_is(")").map(|_| v) }
            Token::Op(_) => None,
            Token::Word(w) => {
                match w.as_str() { "pi" | "π" => { self.worked = true; return Some(std::f64::consts::PI) } "e" => return Some(std::f64::consts::E), _ => {} }
                let f: fn(f64) -> f64 = match w.as_str() {
                    "sqrt" => f64::sqrt, "cbrt" => f64::cbrt, "abs" => f64::abs, "round" => f64::round, "floor" => f64::floor, "ceil" => f64::ceil,
                    "ln" => f64::ln, "log" => f64::log10, "exp" => f64::exp,
                    // Angles are in degrees, as on most pocket calculators.
                    "sin" => |x| x.to_radians().sin(), "cos" => |x| x.to_radians().cos(), "tan" => |x| x.to_radians().tan(),
                    _ => return None,
                };
                self.worked = true;
                Some(f(self.postfix()?.0))
            }
        }
    }
}

/// "1,234.5" and "1,5" both work. A comma before exactly three digits separates thousands.
fn number(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split(',').collect();
    let grouped = parts.len() > 1 && parts[1..].iter().enumerate().all(|(i, p)| { let whole = if i + 2 == parts.len() { p.split('.').next().unwrap() } else { p }; whole.len() == 3 });
    let s = if grouped { s.replace(',', "") } else if parts.len() == 2 && !s.contains('.') { s.replace(',', ".") } else if parts.len() == 1 { s.into() } else { return None };
    s.parse().ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Of { Length, Mass, Volume, Area, Speed, Time, Data, Energy, Power, Pressure, Angle, Heat }

/// Names (the first is shown), kind, size in the base unit, and an offset for temperatures.
type Unit = (&'static [&'static str], Of, f64, f64);
const UNITS: &[Unit] = &[
    (&["m", "metre", "metres", "meter", "meters"], Of::Length, 1., 0.),
    (&["km", "kilometre", "kilometres", "kilometer", "kilometers", "kms"], Of::Length, 1000., 0.),
    (&["cm", "centimetre", "centimetres", "centimeter", "centimeters"], Of::Length, 0.01, 0.),
    (&["mm", "millimetre", "millimetres", "millimeter", "millimeters"], Of::Length, 0.001, 0.),
    (&["µm", "um", "micron", "microns"], Of::Length, 1e-6, 0.),
    (&["in", "inch", "inches", "\""], Of::Length, 0.0254, 0.),
    (&["ft", "foot", "feet", "'"], Of::Length, 0.3048, 0.),
    (&["yd", "yard", "yards"], Of::Length, 0.9144, 0.),
    (&["miles", "mile", "mi"], Of::Length, 1609.344, 0.),
    (&["nautical miles", "nautical mile", "nmi"], Of::Length, 1852., 0.),
    (&["kg", "kilogram", "kilograms", "kilo", "kilos", "kgs"], Of::Mass, 1., 0.),
    (&["g", "gram", "grams"], Of::Mass, 0.001, 0.),
    (&["mg", "milligram", "milligrams"], Of::Mass, 1e-6, 0.),
    (&["tonnes", "tonne", "t"], Of::Mass, 1000., 0.),
    (&["lb", "lbs", "pound", "pounds"], Of::Mass, 0.45359237, 0.),
    (&["oz", "ounce", "ounces"], Of::Mass, 0.028349523125, 0.),
    (&["st", "stone", "stones"], Of::Mass, 6.35029318, 0.),
    (&["L", "l", "litre", "litres", "liter", "liters"], Of::Volume, 1., 0.),
    (&["ml", "millilitre", "millilitres", "milliliter", "milliliters", "cc"], Of::Volume, 0.001, 0.),
    (&["m³", "cubic metres", "cubic meters", "cubic metre", "cubic meter"], Of::Volume, 1000., 0.),
    (&["US gallons", "us gallons", "gallon", "gallons", "gal", "us gallon"], Of::Volume, 3.785411784, 0.),
    (&["UK gallons", "uk gallons", "uk gallon", "imperial gallons"], Of::Volume, 4.54609, 0.),
    (&["US pints", "us pints", "pint", "pints", "pt"], Of::Volume, 0.473176473, 0.),
    (&["UK pints", "uk pints", "uk pint"], Of::Volume, 0.56826125, 0.),
    (&["US cups", "us cups", "cup", "cups"], Of::Volume, 0.2365882365, 0.),
    (&["US fl oz", "us fl oz", "fl oz", "floz", "fluid ounces", "fluid ounce"], Of::Volume, 0.0295735295625, 0.),
    (&["tbsp", "tablespoon", "tablespoons"], Of::Volume, 0.01478676478125, 0.),
    (&["tsp", "teaspoon", "teaspoons"], Of::Volume, 0.00492892159375, 0.),
    (&["m²", "sqm", "sq m", "square metres", "square meters", "square metre", "square meter"], Of::Area, 1., 0.),
    (&["km²", "sq km", "sqkm", "square kilometres", "square kilometers"], Of::Area, 1e6, 0.),
    (&["cm²", "sq cm", "square centimetres", "square centimeters"], Of::Area, 1e-4, 0.),
    (&["sq ft", "sqft", "ft²", "square feet", "square foot"], Of::Area, 0.09290304, 0.),
    (&["sq in", "in²", "square inches", "square inch"], Of::Area, 0.00064516, 0.),
    (&["sq yd", "yd²", "square yards", "square yard"], Of::Area, 0.83612736, 0.),
    (&["sq mi", "square miles", "square mile"], Of::Area, 2589988.110336, 0.),
    (&["acres", "acre"], Of::Area, 4046.8564224, 0.),
    (&["hectares", "hectare", "ha"], Of::Area, 10000., 0.),
    (&["m/s", "mps", "metres per second", "meters per second"], Of::Speed, 1., 0.),
    (&["km/h", "kmh", "kph", "kmph", "kilometres per hour", "kilometers per hour"], Of::Speed, 1. / 3.6, 0.),
    (&["mph", "miles per hour"], Of::Speed, 0.44704, 0.),
    (&["knots", "knot", "kn"], Of::Speed, 1852. / 3600., 0.),
    (&["ms", "millisecond", "milliseconds"], Of::Time, 0.001, 0.),
    (&["seconds", "second", "s", "sec", "secs"], Of::Time, 1., 0.),
    (&["minutes", "minute", "min", "mins"], Of::Time, 60., 0.),
    (&["hours", "hour", "h", "hr", "hrs"], Of::Time, 3600., 0.),
    (&["days", "day", "d"], Of::Time, 86400., 0.),
    (&["weeks", "week", "wk"], Of::Time, 604800., 0.),
    (&["years", "year", "yr", "yrs"], Of::Time, 31_557_600., 0.),
    (&["bytes", "byte", "b"], Of::Data, 1., 0.),
    (&["KB", "kb", "kilobyte", "kilobytes"], Of::Data, 1e3, 0.),
    (&["MB", "mb", "megabyte", "megabytes"], Of::Data, 1e6, 0.),
    (&["GB", "gb", "gigabyte", "gigabytes"], Of::Data, 1e9, 0.),
    (&["TB", "tb", "terabyte", "terabytes"], Of::Data, 1e12, 0.),
    (&["KiB", "kib"], Of::Data, 1024., 0.),
    (&["MiB", "mib"], Of::Data, 1048576., 0.),
    (&["GiB", "gib"], Of::Data, 1073741824., 0.),
    (&["TiB", "tib"], Of::Data, 1099511627776., 0.),
    (&["bits", "bit"], Of::Data, 0.125, 0.),
    (&["megabits", "megabit", "mbit"], Of::Data, 125_000., 0.),
    (&["gigabits", "gigabit", "gbit"], Of::Data, 125_000_000., 0.),
    (&["J", "j", "joule", "joules"], Of::Energy, 1., 0.),
    (&["kJ", "kj", "kilojoule", "kilojoules"], Of::Energy, 1000., 0.),
    (&["kcal", "calories", "calorie", "cal", "kilocalories"], Of::Energy, 4184., 0.),
    (&["Wh", "wh", "watt hours"], Of::Energy, 3600., 0.),
    (&["kWh", "kwh", "kilowatt hours"], Of::Energy, 3.6e6, 0.),
    (&["W", "w", "watt", "watts"], Of::Power, 1., 0.),
    (&["kW", "kw", "kilowatt", "kilowatts"], Of::Power, 1000., 0.),
    (&["hp", "horsepower"], Of::Power, 745.69987158227, 0.),
    (&["Pa", "pa", "pascal", "pascals"], Of::Pressure, 1., 0.),
    (&["kPa", "kpa"], Of::Pressure, 1000., 0.),
    (&["bar", "bars"], Of::Pressure, 1e5, 0.),
    (&["psi"], Of::Pressure, 6894.757293168, 0.),
    (&["atm", "atmospheres"], Of::Pressure, 101325., 0.),
    (&["degrees", "degree", "deg"], Of::Angle, std::f64::consts::PI / 180., 0.),
    (&["radians", "radian", "rad"], Of::Angle, 1., 0.),
    (&["°C", "°c", "c", "celsius", "degrees c", "degrees celsius"], Of::Heat, 1., 273.15),
    (&["°F", "°f", "f", "fahrenheit", "degrees f", "degrees fahrenheit"], Of::Heat, 5. / 9., 459.67 * 5. / 9.),
    (&["K", "k", "kelvin"], Of::Heat, 1., 0.),
];

fn unit(name: &str) -> Option<&'static Unit> {
    let n = name.trim().replace("m2", "m²").replace("m3", "m³").replace("ft2", "ft²").replace("in2", "in²");
    UNITS.iter().find(|u| u.0.contains(&n.as_str()))
}

/// "10 km to miles", "5 ft 10 in to cm", "72 f in c".
fn convert(q: &str) -> Option<(f64, &'static str)> {
    for by in [" to ", " in ", " as ", "->", "="] {
        let Some((left, right)) = q.rsplit_once(by) else { continue };
        let Some(to) = unit(right) else { continue };
        let Some((base, kind)) = quantity(left) else { continue };
        let v = (base - to.3) / to.2;
        if kind == to.1 && v.is_finite() { return Some((v, to.0[0])) }
    }
    None
}

/// The amount in base units. Several parts, such as feet and inches, are added up.
fn quantity(s: &str) -> Option<(f64, Of)> {
    let s = s.trim().replace("m2", "m²").replace("m3", "m³").replace("ft2", "ft²").replace("in2", "in²");
    let is_sum = |c: char| c.is_ascii_digit() || ".,+-*/() ^".contains(c);
    let (mut rest, mut total) = (s.as_str(), None);
    while !rest.is_empty() {
        let n = rest.find(|c| !is_sum(c))?;
        let m = rest[n..].find(|c: char| c.is_ascii_digit()).map_or(rest.len(), |m| n + m);
        let (amount, u) = (rest[..n].trim(), unit(&rest[n..m])?);
        let mut p = Parser::new(amount)?;
        let v = if p.tokens.is_empty() { 1. } else { p.sum()? };
        if p.at != p.tokens.len() { return None }
        let v = v * u.2 + u.3;
        total = match total { None => Some((v, u.1)), Some((t, k)) if k == u.1 && k != Of::Heat => Some((t + v, k)), _ => return None };
        rest = rest[m..].trim();
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    fn is(q: &str) -> String { answer(q).map_or("-".into(), |a| a.shown) }
    #[test]
    fn sums() {
        for (q, a) in [
            ("2+2", "4"), ("0.1+0.2", "0.3"), ("2+3*4", "14"), ("(2+3)*4", "20"), ("2^3^2", "512"), ("-2^2", "-4"), ("7/2", "3.5"), ("1,234 * 2", "2,468"), ("1,5+1", "2.5"),
            ("100 + 10%", "110"), ("100 - 25%", "75"), ("20% of 150", "30"), ("50%", "0.5"), ("sqrt 16 + 1", "5"), ("sqrt(9)*2", "6"), ("5!", "120"), ("10 mod 3", "1"), ("12 x 12", "144"), ("6 ÷ 4", "1.5"),
            ("sin(30)", "0.5"), ("2*pi", "6.2831853072"), ("1000000*3", "3,000,000"), ("=1+1", "2"), ("1+1=", "2"), ("-5+2", "-3"), ("1/3", "0.3333333333"), ("10^20", "1e20"), ("0.5-0.5", "0"),
        ] { assert_eq!(is(q), a, "{q}") }
    }
    #[test]
    fn conversions() {
        for (q, a) in [
            ("10 km to miles", "6.2137119224 miles"), ("1 mile in km", "1.609344 km"), ("72 f to c", "22.2222222222 °C"), ("-40 c in f", "-40 °F"), ("5 ft 10 in to cm", "177.8 cm"), ("5'10\" to cm", "177.8 cm"),
            ("10 in in cm", "25.4 cm"), ("2.5 kg to lb", "5.5115565546 lb"), ("1 gb to mb", "1,000 MB"), ("1 gib to mib", "1,024 MiB"), ("100 km/h to mph", "62.1371192237 mph"), ("(2+3) m to cm", "500 cm"),
            ("90 min to hours", "1.5 hours"), ("km to m", "1,000 m"), ("10 m2 to sq ft", "107.639104167 sq ft"), ("0 k to c", "-273.15 °C"), ("180 degrees to radians", "3.1415926536 radians"),
        ] { assert_eq!(is(q), a, "{q}") }
    }
    #[test]
    fn copies_a_plain_number() { assert_eq!(answer("1000*1000 + 0.5").unwrap().copy, "1000000.5") }
    #[test]
    fn ordinary_searches_are_not_sums() {
        for q in ["", "2024", "chrome", "e", "7-zip", "10 km to kg", "2+", "(2+3", "1/0", "sqrt", "notes in work", "3 c + f", "1.2.3+1", "171!", "how to cook", "-", "5 5", "c++", "x", "1,2,3+1"] { assert_eq!(is(q), "-", "{q}") }
    }
    #[test]
    fn hostile_input_is_harmless() {
        for q in ["(".repeat(5000), "-".repeat(199), "(".repeat(200), "9".repeat(199) + "!", "√".repeat(60), "9^9^9^9".into()] { let _ = answer(&q); }
    }
}

//! Reads the outlines of drawings, written as in SVG: M, L, C, Q and Z with places on the page, not distances.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step { Move([f32; 2]), Line([f32; 2]), Curve([[f32; 2]; 3]), Close }

/// Whatever comes after something it doesn't know is left out.
pub fn read(s: &str) -> Vec<Step> {
    let spaced: String = s.chars().flat_map(|c| if c.is_ascii_alphabetic() { [' ', c, ' '] } else if c == ',' { [' '; 3] } else { ['\0', c, '\0'] }).filter(|c| *c != '\0').collect();
    let (mut all, mut how, mut words) = (vec![], ' ', spaced.split_whitespace().peekable());
    let mut last = [0.; 2];
    while let Some(w) = words.peek() {
        if let Some(c) = w.chars().next().filter(char::is_ascii_alphabetic) {
            how = c;
            words.next();
            if c == 'Z' { all.push(Step::Close); }
            continue;
        }
        let mut place = || -> Option<[f32; 2]> { Some([words.next()?.parse().ok()?, words.next()?.parse().ok()?]) };
        let step = match how {
            'M' => place().map(Step::Move),
            'L' => place().map(Step::Line),
            'C' => (|| Some(Step::Curve([place()?, place()?, place()?])))(),
            // The same curve with two points in place of one.
            'Q' => (|| { let (a, b) = (place()?, place()?); let near = |p: [f32; 2]| [0, 1].map(|i| p[i] + (a[i] - p[i]) * 2. / 3.); Some(Step::Curve([near(last), near(b), b])) })(),
            _ => None,
        };
        let Some(step) = step else { break };
        last = match step { Step::Move(p) | Step::Line(p) | Step::Curve([_, _, p]) => p, Step::Close => last };
        all.push(step);
        // More places after the first one are lines.
        if how == 'M' { how = 'L' }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_is_drawn() {
        assert_eq!(read("M1 2 L3,-4 5 6Z"), [Step::Move([1., 2.]), Step::Line([3., -4.]), Step::Line([5., 6.]), Step::Close]);
        assert_eq!(read("M0 0 C1 1 2 2 3 3 Q6 3 6 9"), [Step::Move([0.; 2]), Step::Curve([[1., 1.], [2., 2.], [3., 3.]]), Step::Curve([[5., 3.], [6., 5.], [6., 9.]])]);
        assert_eq!(read("M0 0 1 1"), [Step::Move([0.; 2]), Step::Line([1.; 2])]);
    }
    #[test]
    fn stops_at_what_it_does_not_know() {
        assert_eq!(read("M1 1 A5 5 9 9 L2 2"), [Step::Move([1.; 2])]);
        assert!(read("").is_empty() && read("C1 1 2").is_empty() && read("7 7").is_empty());
    }
}

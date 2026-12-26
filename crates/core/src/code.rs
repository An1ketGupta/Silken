//! Finds a sign-in code in the text of a notification. It stays on this PC and is never stored.

/// Words that say a number is a code.
const YES: [&str; 14] = ["code", "codes", "passcode", "otp", "pin", "verification", "2fa", "token", "código", "codigo", "codice", "kode", "kod", "einmalcode"];
/// Words for numbers that are something else.
const NO: [&str; 13] = ["order", "discount", "promo", "coupon", "voucher", "zip", "postal", "postcode", "tracking", "parcel", "error", "area", "exit"];

/// Digits only, 4 to 8 of them.
pub fn find(text: &str) -> Option<String> {
    let c: Vec<char> = text.chars().collect();
    let lower: Vec<char> = c.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    // Whole words with where they start.
    let (mut words, mut i): (Vec<(usize, String)>, _) = (vec![], 0);
    while i < lower.len() {
        let from = i;
        while i < lower.len() && lower[i].is_alphanumeric() { i += 1 }
        if i > from { words.push((from, lower[from..i].iter().collect())) } else { i += 1 }
    }
    if words.iter().any(|w| NO.contains(&w.1.as_str())) { return None }
    let says: Vec<usize> = words.iter().filter(|w| YES.contains(&w.1.as_str())).map(|w| w.0).collect();
    if says.is_empty() { return None }

    let digits: Vec<(usize, &str)> = words.iter().filter(|w| w.1.chars().all(|c| c.is_ascii_digit())).map(|w| (w.0, w.1.as_str())).collect();
    let at = |i: isize| usize::try_from(i).ok().and_then(|i| c.get(i)).copied().unwrap_or(' ');
    // Part of an amount, a time, a date or a longer number.
    let joined = |i: isize, next: isize| match at(i) { '$' | '€' | '£' | '¥' | '₹' | '%' | '*' | '+' => true, '.' | ',' | ':' | '/' | '-' => at(i + next).is_ascii_digit(), _ => false };
    let free = |from: usize, len: usize| !joined(from as isize - 1, -1) && !joined((from + len) as isize, 1);
    let mut found: Vec<(usize, String)> = digits.iter().filter(|d| (4..=8).contains(&d.1.len()) && free(d.0, d.1.len())).map(|d| (d.0, d.1.into())).collect();
    // Written as two halves: 482 913.
    for (n, p) in digits.windows(2).enumerate() {
        let (a, b) = (p[0], p[1]);
        let half = |x: usize, y: usize| digits.get(x).zip(digits.get(y)).is_some_and(|(p, q)| p.0 + p.1.len() + 1 == q.0);
        let alone = !(n > 0 && half(n - 1, n)) && !half(n + 1, n + 2);
        if a.1.len() == 3 && b.1.len() == 3 && half(n, n + 1) && matches!(at((a.0 + 3) as isize), ' ' | '-') && alone && !joined(a.0 as isize - 1, -1) && !joined((b.0 + 3) as isize, 1) { found.push((a.0, format!("{}{}", a.1, b.1))) }
    }
    // The one nearest to the word, and of those equally near the most usual length.
    found.into_iter().min_by_key(|f| (says.iter().map(|s| s.abs_diff(f.0)).min(), f.1.len().abs_diff(6))).map(|f| f.1)
}

#[cfg(test)]
mod tests {
    use super::find;
    #[test]
    fn finds_codes_as_they_are_really_written() {
        for (t, code) in [
            ("Your verification code is 482913", "482913"), ("482913 is your code. Don't share it.", "482913"), ("G-482913 is your verification code.", "482913"),
            ("Your code: 482 913", "482913"), ("OTP 4829. Valid for 10 min.", "4829"), ("Use 48291307 as your one-time passcode", "48291307"), ("Dein Einmalcode lautet 482-913", "482913"),
            ("Tu código es 482913", "482913"), ("Signing in at 10:42 on 12/26/2026. Code 771204", "771204"),
        ] { assert_eq!(find(t).as_deref(), Some(code), "{t}") }
    }
    #[test]
    fn other_numbers_are_left_alone() {
        for t in ["", "See you at six?", "Meeting 482913", "Your order 48291 has shipped, code inside", "Code review at 10:30", "Code freeze on 12/26/2026", "Your pin costs $4829", "Call 555-123-4567 with your code", "The code has 12 digits", "Card *4829 PIN changed", "Promo code 20261", "Pay 1,2345 with a code"] { assert_eq!(find(t), None, "{t}") }
    }
}

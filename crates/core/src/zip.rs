//! Packs files into a ZIP archive: https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT, with the compression of RFC 1951.
//! Only what a few files to send along need: nothing over 4 GB, and no passwords.
use std::io::{self, Read, Seek, SeekFrom, Write};

/// What is compressed at once.
const BLOCK: usize = 1 << 18;
/// A match is never further back or longer.
const FAR: usize = 32 * 1024;
const LONG: usize = 258;

struct Entry { name: String, crc: u32, packed: u32, size: u32, at: u32, how: u16, time: u32 }

pub struct Zip<W: Write + Seek> { out: W, all: Vec<Entry> }

fn table() -> &'static [u32; 256] {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })))
}
fn crc(was: u32, b: &[u8]) -> u32 { let t = table(); !b.iter().fold(!was, |c, b| t[((c ^ *b as u32) & 255) as usize] ^ (c >> 8)) }
fn full() -> io::Error { io::Error::other("too large for a ZIP archive") }

/// Pictures, films and archives are as small as they get.
fn worth_it(name: &str) -> bool {
    let end = name.rsplit_once('.').map_or(String::new(), |n| n.1.to_lowercase());
    !["jpg", "jpeg", "png", "gif", "webp", "heic", "avif", "jxr", "mp4", "mov", "mkv", "webm", "avi", "mp3", "m4a", "ogg", "opus", "flac", "zip", "7z", "rar", "gz", "xz", "zst", "docx", "xlsx", "pptx", "msix", "jar", "apk"].contains(&end.as_str())
}

impl<W: Write + Seek> Zip<W> {
    pub fn new(out: W) -> Self { Self { out, all: vec![] } }
    fn header(&mut self, e: &Entry) -> io::Result<()> {
        let mut b = 0x0403_4B50u32.to_le_bytes().to_vec();
        // Version 2.0, and a name in UTF-8.
        for n in [20, 0x800, e.how] { b.extend(n.to_le_bytes()) }
        for n in [e.time, e.crc, e.packed, e.size] { b.extend(n.to_le_bytes()) }
        for n in [e.name.len() as u16, 0] { b.extend(n.to_le_bytes()) }
        b.extend(e.name.as_bytes());
        self.out.write_all(&b)
    }
    /// `name` is the path inside, with "/" between its parts, and `time` as [`dos`] has it. A folder ends in "/" and has nothing in it.
    pub fn add(&mut self, name: &str, time: u32, mut from: impl Read) -> io::Result<()> {
        // Two files of the same name can come from different folders.
        let mut name = name.to_string();
        if self.all.iter().any(|e| e.name.eq_ignore_ascii_case(&name)) {
            let (stem, end) = match name.rfind('.').filter(|d| !name[*d..].contains('/')) { Some(d) => name.split_at(d), None => (name.as_str(), "") };
            name = (2..).map(|n| format!("{stem} ({n}){end}")).find(|n| !self.all.iter().any(|e| e.name.eq_ignore_ascii_case(n))).unwrap_or_default();
        }
        if name.len() > 0xFFFF || self.all.len() >= 0xFFFF { return Err(full()) }
        let small = |n: u64| u32::try_from(n).ok().filter(|n| *n < u32::MAX).ok_or_else(full);
        let mut e = Entry { at: small(self.out.stream_position()?)?, how: if worth_it(&name) && !name.ends_with('/') { 8 } else { 0 }, name, crc: 0, packed: 0, size: 0, time };
        self.header(&e)?;
        let start = self.out.stream_position()?;
        let (mut b, mut size, mut bits) = (vec![0; BLOCK], 0u64, Bits::default());
        loop {
            let mut n = 0;
            while n < b.len() { match from.read(&mut b[n..]) { Ok(0) => break, Ok(k) => n += k, Err(x) if x.kind() == io::ErrorKind::Interrupted => {} Err(x) => return Err(x) } }
            if n == 0 { break }
            size += n as u64;
            small(size)?;
            e.crc = crc(e.crc, &b[..n]);
            if e.how == 8 { deflate(&b[..n], &mut bits); self.out.write_all(&std::mem::take(&mut bits.out))? } else { self.out.write_all(&b[..n])? }
        }
        // An empty last block.
        if e.how == 8 { bits.put(1, 1); bits.put(1, 2); bits.put(0, 7); bits.end(); self.out.write_all(&bits.out)? }
        let end = self.out.stream_position()?;
        (e.size, e.packed) = (small(size)?, small(end - start)?);
        self.out.seek(SeekFrom::Start(e.at as u64))?;
        self.header(&e)?;
        self.out.seek(SeekFrom::Start(end))?;
        self.all.push(e);
        Ok(())
    }
    pub fn finish(mut self) -> io::Result<W> {
        let from = u32::try_from(self.out.stream_position()?).map_err(|_| full())?;
        let mut b = vec![];
        for e in &self.all {
            b.extend(0x0201_4B50u32.to_le_bytes());
            for n in [20, 20, 0x800, e.how] { b.extend(n.to_le_bytes()) }
            for n in [e.time, e.crc, e.packed, e.size] { b.extend(n.to_le_bytes()) }
            for n in [e.name.len() as u16, 0, 0, 0, 0] { b.extend(n.to_le_bytes()) }
            for n in [if e.name.ends_with('/') { 0x10u32 } else { 0x20 }, e.at] { b.extend(n.to_le_bytes()) }
            b.extend(e.name.as_bytes());
        }
        let size = b.len() as u32;
        b.extend(0x0605_4B50u32.to_le_bytes());
        for n in [0, 0, self.all.len() as u16, self.all.len() as u16] { b.extend(n.to_le_bytes()) }
        for n in [size, from] { b.extend(n.to_le_bytes()) }
        b.extend([0; 2]);
        self.out.write_all(&b)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// A local time as archives have it: the time in the lower half, and the day in the upper one.
pub fn dos([year, month, day, hour, minute, second]: [u32; 6]) -> u32 { (year.clamp(1980, 2107) - 1980) << 25 | month.max(1) << 21 | day.max(1) << 16 | hour << 11 | minute << 5 | (second / 2) }

/// Bits from the lowest up, as RFC 1951 packs them.
#[derive(Default)]
struct Bits { out: Vec<u8>, have: u64, n: u32 }
impl Bits {
    fn put(&mut self, v: u32, n: u32) { self.have |= (v as u64) << self.n; self.n += n; while self.n >= 8 { self.out.push(self.have as u8); self.have >>= 8; self.n -= 8 } }
    /// A Huffman code, whose highest bit comes first.
    fn code(&mut self, v: u32, n: u32) { self.put(v.reverse_bits() >> (32 - n), n) }
    fn end(&mut self) { if self.n > 0 { self.out.push(self.have as u8); (self.have, self.n) = (0, 0) } }
    /// A letter or a length, by the fixed table.
    fn letter(&mut self, v: u32) { match v { ..144 => self.code(0x30 + v, 8), 144..256 => self.code(0x190 + v - 144, 9), 256..280 => self.code(v - 256, 7), _ => self.code(0xC0 + v - 280, 8) } }
}
/// The code for a length from 3 or a distance from 1, how many bits follow, and those. `step` codes share each number of bits.
fn split(n: u32, step: u32) -> (u32, u32, u32) {
    if n < 2 * step { return (n, 0, 0) }
    let bits = n.ilog2() - step.ilog2();
    (bits * step + (n >> bits), bits, n & ((1 << bits) - 1))
}

/// One block that isn't the last. Looks for repeats only within it, and uses the fixed codes, which is quick and small enough.
fn deflate(b: &[u8], to: &mut Bits) {
    const HASH: usize = 1 << 15;
    let hash = |i: usize| ((u32::from_le_bytes([b[i], b[i + 1], b[i + 2], 0]).wrapping_mul(0x9E37_79B1)) >> 17) as usize;
    let (mut last, mut before) = (vec![u32::MAX; HASH], vec![u32::MAX; b.len()]);
    to.put(0, 1);
    to.put(1, 2);
    let mut i = 0;
    while i < b.len() {
        let mut best = (0, 0);
        if i + 3 <= b.len() {
            let most = LONG.min(b.len() - i);
            let mut at = last[hash(i)];
            for _ in 0..24 {
                if at == u32::MAX || i - at as usize > FAR { break }
                let n = b[at as usize..].iter().zip(&b[i..i + most]).take_while(|(x, y)| x == y).count();
                if n > best.0 { best = (n, i - at as usize); if n == most { break } }
                at = before[at as usize];
            }
        }
        let step = if best.0 >= 4 || best.0 == 3 && best.1 < 4096 { best.0 } else { 1 };
        if step == 1 { to.letter(b[i] as u32) } else {
            // The longest length has a code of its own.
            if step == LONG { to.letter(285) } else { let (code, bits, more) = split(step as u32 - 3, 4); to.letter(257 + code); to.put(more, bits) }
            let (code, bits, more) = split(best.1 as u32 - 1, 2);
            to.code(code, 5);
            to.put(more, bits);
        }
        let end = (i + step).min(b.len().saturating_sub(2)).max(i);
        for (k, was) in before.iter_mut().enumerate().take(end).skip(i) { let h = hash(k); *was = last[h]; last[h] = k as u32 }
        i += step;
    }
    to.letter(256);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// The other way round, straight from RFC 1951.
    fn inflate(b: &[u8]) -> Vec<u8> {
        let (mut at, mut out) = (0usize, vec![]);
        let mut bit = || { let v = b[at / 8] >> (at % 8) & 1; at += 1; v as u32 };
        loop {
            let last = bit();
            assert_eq!(bit() | bit() << 1, 1, "fixed codes");
            loop {
                let mut c = (0..7).fold(0, |c, _| c << 1 | bit());
                let v = if c < 0x18 { 256 + c } else {
                    c = c << 1 | bit();
                    if (0x30..0xC0).contains(&c) { c - 0x30 } else if (0xC0..0xC8).contains(&c) { c - 0xC0 + 280 } else { (c << 1 | bit()) - 0x190 + 144 }
                };
                if v < 256 { out.push(v as u8); continue }
                if v == 256 { break }
                let n = if v == 285 { 258 } else { let c = v - 257; let bits = if c < 8 { 0 } else { c / 4 - 1 }; let more = (0..bits).fold(0, |m, i| m | bit() << i); (if c < 8 { c } else { (4 + c % 4) << bits }) + more + 3 };
                let c = (0..5).fold(0, |c, _| c << 1 | bit());
                let bits = if c < 4 { 0 } else { c / 2 - 1 };
                let more = (0..bits).fold(0, |m, i| m | bit() << i);
                let far = ((if c < 4 { c } else { (2 + c % 2) << bits }) + more + 1) as usize;
                for _ in 0..n { out.push(out[out.len() - far]) }
            }
            if last == 1 { return out }
        }
    }
    fn noise(n: usize) -> Vec<u8> { let mut x = 1u32; (0..n).map(|_| { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x as u8 }).collect() }

    #[test]
    fn what_goes_in_comes_out() {
        for b in [vec![], b"a".to_vec(), b"abcabcabcabcabc".to_vec(), vec![7; 1000], (0..=255).collect(), noise(5000), [noise(33_000), noise(33_000)].concat(), "The quick brown fox. ".repeat(20_000).into_bytes()] {
            let mut z = Zip::new(Cursor::new(vec![]));
            z.add("a.txt", 0, &b[..]).unwrap();
            let file = z.finish().unwrap().into_inner();
            let n = u32::from_le_bytes(file[18..22].try_into().unwrap()) as usize;
            let start = 30 + 5;
            assert!(inflate(&file[start..start + n]) == b, "{} bytes", b.len());
            assert_eq!(u32::from_le_bytes(file[14..18].try_into().unwrap()), crc(0, &b));
        }
        assert_eq!(crc(0, b"123456789"), 0xCBF4_3926);
    }
    #[test]
    fn text_gets_small_and_pictures_stay() {
        let text = "Lorem ipsum dolor sit amet, consetetur. ".repeat(500);
        let size = |name: &str| { let mut z = Zip::new(Cursor::new(vec![])); z.add(name, 0, text.as_bytes()).unwrap(); z.finish().unwrap().into_inner().len() };
        assert!(size("a.txt") * 20 < text.len() && size("a.PNG") > text.len());
    }
    #[test]
    fn the_same_name_twice_gets_a_number() {
        let mut z = Zip::new(Cursor::new(vec![]));
        for n in ["a.txt", "A.txt", "b.c/x", "b.c/x"] { z.add(n, 0, &b""[..]).unwrap() }
        assert_eq!(z.all.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["a.txt", "A (2).txt", "b.c/x", "b.c/x (2)"]);
    }
    #[test]
    fn times_fit() { assert_eq!(dos([2026, 12, 28, 13, 5, 40]), 46 << 25 | 12 << 21 | 28 << 16 | 13 << 11 | 5 << 5 | 20) }
}

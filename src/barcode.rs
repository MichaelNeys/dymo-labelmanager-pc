//! Barcodes and QR codes.
use qrcodegen::{QrCode, QrCodeEcc};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// The sets of characters that may be used.
    Code128(&'static [Set]),
    Gs1_128,
    Code39,
    Code39Mod43,
    Code39Library(Direction),
    Interleaved,
    Itf14,
    UpcA,
    UpcE,
    Ean8,
    Ean13,
    Codabar,
    CodabarLibrary(Direction),
    Postnet,
}
use Direction::*;
use Set::*;

/// The sets of Code 128: A has capitals and control characters, B capitals and small letters, C pairs of digits.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Set {
    A,
    B,
    C,
}

/// The end at which a library checksum starts counting.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Direction {
    LeftToRight,
    RightToLeft,
}

/// The names are stored in label files.
pub const TYPES: [(&str, Kind); 19] = [
    ("Code 128 (auto)", Kind::Code128(&[B, C, A])),
    ("Code 128 A", Kind::Code128(&[A])),
    ("Code 128 B", Kind::Code128(&[B])),
    ("Code 128 C", Kind::Code128(&[C])),
    ("UCC/EAN-128", Kind::Gs1_128),
    ("Code 39", Kind::Code39),
    ("Code 39 with Mod 43 checksum", Kind::Code39Mod43),
    ("Code 39 Library (L-R)", Kind::Code39Library(LeftToRight)),
    ("Code 39 Library (R-L)", Kind::Code39Library(RightToLeft)),
    ("Interleaved 2 of 5", Kind::Interleaved),
    ("ITF-14", Kind::Itf14),
    ("UPC-A", Kind::UpcA),
    ("UPC-E", Kind::UpcE),
    ("EAN-8", Kind::Ean8),
    ("EAN-13", Kind::Ean13),
    ("Codabar", Kind::Codabar),
    ("Codabar Library (L-R)", Kind::CodabarLibrary(LeftToRight)),
    ("Codabar Library (R-L)", Kind::CodabarLibrary(RightToLeft)),
    ("POSTNET", Kind::Postnet),
];

#[derive(PartialEq, Debug)]
pub enum Bars {
    /// Widths, in modules, of alternating bars and spaces, starting with a bar.
    Widths(Vec<usize>),
    /// Equal bars at equal distances; true for a tall one.
    Heights(Vec<bool>),
}

/// Uses the smallest code the text fits in, with the best error correction at that size.
pub fn encode_qr(text: &str) -> Result<QrCode, String> {
    QrCode::encode_text(text, QrCodeEcc::Low).map_err(|_| "The text is too long for a QR code.".into())
}

/// Widths of alternating bars and spaces for each symbol value.
#[rustfmt::skip]
const WIDTHS: [&str; 107] = [
    "212222", "222122", "222221", "121223", "121322", "131222", "122213", "122312", "132212", "221213",
    "221312", "231212", "112232", "122132", "122231", "113222", "123122", "123221", "223211", "221132",
    "221231", "213212", "223112", "312131", "311222", "321122", "321221", "312212", "322112", "322211",
    "212123", "212321", "232121", "111323", "131123", "131321", "112313", "132113", "132311", "211313",
    "231113", "231311", "112133", "112331", "132131", "113123", "113321", "133121", "313121", "211331",
    "231131", "213113", "213311", "213131", "311123", "311321", "331121", "312113", "312311", "332111",
    "314111", "221411", "431111", "111224", "111422", "121124", "121421", "141122", "141221", "112214",
    "112412", "122114", "122411", "142112", "142211", "241211", "221114", "413111", "241112", "134111",
    "111242", "121142", "121241", "114212", "124112", "124211", "411212", "421112", "421211", "212141",
    "214121", "412121", "111143", "111341", "131141", "114113", "114311", "411113", "411311", "113141",
    "114131", "311141", "411131", "211412", "211214", "211232", "2331112",
];
const FNC1: usize = 102;
const STOP: usize = 106;

/// Widths of each digit in the left half of an EAN-13 code, starting with a space.
#[rustfmt::skip]
const EAN_WIDTHS: [[usize; 4]; 10] = [
    [3, 2, 1, 1], [2, 2, 2, 1], [2, 1, 2, 2], [1, 4, 1, 1], [1, 1, 3, 2],
    [1, 2, 3, 1], [1, 1, 1, 4], [1, 3, 1, 2], [1, 2, 1, 3], [3, 1, 1, 2],
];
/// The first digit is not drawn; it decides which of the next six are mirrored (G).
const EAN_PARITY: [&[u8; 6]; 10] = [
    b"LLLLLL", b"LLGLGG", b"LLGGLG", b"LLGGGL", b"LGLLGG", b"LGGLLG", b"LGGGLL", b"LGLGLG", b"LGLGGL", b"LGGLGL",
];

/// The same for the check digit of UPC-E.
const UPC_E_PARITY: [&[u8; 6]; 10] = [
    b"GGGLLL", b"GGLGLL", b"GGLLGL", b"GGLLLG", b"GLGGLL", b"GLLGGL", b"GLLLGG", b"GLGLGL", b"GLGLLG", b"GLLGLG",
];

/// Wide bars and spaces are this many times as wide as narrow ones, in the codes that have only two widths.
const WIDE: usize = 3;

/// The position is the value of the character in the checksum. A set bit is a wide bar or space.
const CODE_39: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%";
#[rustfmt::skip]
const CODE_39_WIDE: [u16; 43] = [
    0x034, 0x121, 0x061, 0x160, 0x031, 0x130, 0x070, 0x025, 0x124, 0x064,
    0x109, 0x049, 0x148, 0x019, 0x118, 0x058, 0x00D, 0x10C, 0x04C, 0x01C,
    0x103, 0x043, 0x142, 0x013, 0x112, 0x052, 0x007, 0x106, 0x046, 0x016,
    0x181, 0x0C1, 0x1C0, 0x091, 0x190, 0x0D0, 0x085, 0x184, 0x0C4, 0x0A8,
    0x0A2, 0x08A, 0x02A,
];
const CODE_39_EDGE: u16 = 0x094;

const CODABAR: &str = "0123456789-$:/.+ABCD";
#[rustfmt::skip]
const CODABAR_WIDE: [u16; 20] = [
    0x03, 0x06, 0x09, 0x60, 0x12, 0x42, 0x21, 0x24, 0x30, 0x48,
    0x0C, 0x18, 0x45, 0x51, 0x54, 0x15, 0x1A, 0x29, 0x0B, 0x0E,
];

const INTERLEAVED_WIDE: [u16; 10] = [0x06, 0x11, 0x09, 0x18, 0x05, 0x14, 0x0C, 0x03, 0x12, 0x0A];

/// A set bit is a tall bar.
const POSTNET: [u16; 10] = [0x18, 0x03, 0x05, 0x06, 0x09, 0x0A, 0x0C, 0x11, 0x12, 0x14];

/// Returns the bars and the readable text that goes with them.
pub fn encode(kind: Kind, text: &str) -> Result<(Bars, String), String> {
    let (widths, readable) = match kind {
        Kind::Code128(sets) => (encode_128(&text.bytes().map(Some).collect::<Vec<_>>(), sets, text)?, text.into()),
        Kind::Gs1_128 => (encode_128(&gs1(text)?, &[C, B], text)?, text.into()),
        Kind::Code39 | Kind::Code39Mod43 => {
            // Code 39 has no small letters.
            let mut text = text.to_uppercase();
            let values = values(&text, CODE_39, "Code 39 has only letters without accents, digits, spaces and - . $ / + %")?;
            if kind == Kind::Code39Mod43 {
                text.push(CODE_39.as_bytes()[values.iter().sum::<usize>() % 43] as char);
            }
            (encode_39(&text)?, text)
        }
        Kind::Code39Library(direction) => {
            let digits = library(text, direction)?;
            (encode_39(&digits)?, digits)
        }
        Kind::Interleaved => {
            only_digits(text)?;
            if text.len() % 2 == 1 {
                return Err("Interleaved 2 of 5 needs an even number of digits: put a 0 in front.".into());
            }
            (interleaved(text), text.into())
        }
        Kind::Itf14 => {
            let digits = with_check_digit(text, 14)?;
            (interleaved(&digits), digits)
        }
        Kind::UpcA => {
            let digits = with_check_digit(text, 12)?;
            // UPC-A is EAN-13 with a leading zero.
            (encode_ean(&format!("0{digits}")), digits)
        }
        Kind::UpcE => upc_e(text)?,
        Kind::Ean8 => {
            let digits = with_check_digit(text, 8)?;
            (encode_ean(&digits), digits)
        }
        Kind::Ean13 => {
            let digits = with_check_digit(text, 13)?;
            (encode_ean(&digits), digits)
        }
        Kind::Codabar => {
            let text = text.to_uppercase();
            let edge = |c: Option<char>| c.is_some_and(|c| ('A'..='D').contains(&c));
            let own_edges = text.len() > 2 && edge(text.chars().next()) && edge(text.chars().last());
            let inside = if own_edges { &text[1..text.len() - 1] } else { &text };
            values(inside, &CODABAR[..16], "Codabar has only digits and - $ : / . +, and A to D as first and last character")?;
            (encode_codabar(&if own_edges { text.clone() } else { format!("A{text}A") })?, inside.into())
        }
        Kind::CodabarLibrary(direction) => {
            let digits = library(text, direction)?;
            (encode_codabar(&format!("A{digits}A"))?, digits)
        }
        Kind::Postnet => {
            let digits: Vec<usize> = text.bytes().filter(u8::is_ascii_digit).map(|b| (b - b'0') as usize).collect();
            if !matches!(digits.len(), 5 | 9 | 11) || text.chars().any(|c| !c.is_ascii_digit() && c != '-' && c != ' ') {
                return Err("POSTNET needs an American postal code of 5, 9 or 11 digits.".into());
            }
            let check = (10 - digits.iter().sum::<usize>() % 10) % 10;
            let mut bars = vec![true];
            for digit in digits.into_iter().chain([check]) {
                bars.extend((0..5).rev().map(|bit| POSTNET[digit] >> bit & 1 == 1));
            }
            bars.push(true);
            return Ok((Bars::Heights(bars), text.into()));
        }
    };
    Ok((Bars::Widths(widths), readable))
}

fn only_digits(text: &str) -> Result<(), String> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Err("This barcode can only contain digits.".into());
    }
    Ok(())
}

/// The position of each character in `allowed`.
fn values(text: &str, allowed: &str, problem: &str) -> Result<Vec<usize>, String> {
    text.chars().map(|c| allowed.find(c).ok_or(format!("The barcode cannot contain \"{c}\". {problem}."))).collect()
}

fn check_digit(body: &str) -> u32 {
    let sum: u32 = body.bytes().rev().enumerate().map(|(i, b)| (b - b'0') as u32 * if i % 2 == 0 { 3 } else { 1 }).sum();
    (10 - sum % 10) % 10
}

/// Adds the check digit when it is left out, and verifies it otherwise.
fn with_check_digit(text: &str, len: usize) -> Result<String, String> {
    if !text.bytes().all(|b| b.is_ascii_digit()) || !(len - 1..=len).contains(&text.len()) {
        return Err(format!("This barcode needs {} digits, or {len} with the check digit.", len - 1));
    }
    let (body, check) = text.split_at(len - 1);
    let expected = check_digit(body).to_string();
    if !check.is_empty() && check != expected {
        return Err(format!("The check digit is wrong: the last digit should be {expected}. Is there a typing mistake?"));
    }
    Ok(format!("{body}{expected}"))
}

/// Adds the checksum used by libraries: every other digit is doubled, starting with the first one
/// in the given direction.
fn library(text: &str, direction: Direction) -> Result<String, String> {
    only_digits(text)?;
    let double = |(i, b): (usize, u8)| {
        let n = (b - b'0') as usize * if i % 2 == 0 { 2 } else { 1 };
        n / 10 + n % 10
    };
    let sum: usize = match direction {
        LeftToRight => text.bytes().enumerate().map(double).sum(),
        RightToLeft => text.bytes().rev().enumerate().map(double).sum(),
    };
    Ok(format!("{text}{}", (10 - sum % 10) % 10))
}

/// Widths of a character with two widths, of which the wide ones are set bits.
fn two_widths(pattern: u16, elements: usize) -> impl Iterator<Item = usize> {
    (0..elements).rev().map(move |bit| if pattern >> bit & 1 == 1 { WIDE } else { 1 })
}

fn encode_39(text: &str) -> Result<Vec<usize>, String> {
    let characters = values(text, CODE_39, "It is not in Code 39")?.into_iter().map(|v| CODE_39_WIDE[v]);
    Ok(join([CODE_39_EDGE].into_iter().chain(characters).chain([CODE_39_EDGE]), 9))
}

fn encode_codabar(text: &str) -> Result<Vec<usize>, String> {
    let characters = values(text, CODABAR, "It is not in Codabar")?;
    Ok(join(characters.into_iter().map(|v| CODABAR_WIDE[v]), 7))
}

/// Puts a narrow space between the characters.
fn join(patterns: impl Iterator<Item = u16>, elements: usize) -> Vec<usize> {
    let mut bars: Vec<usize> = patterns.flat_map(|p| two_widths(p, elements).chain([1])).collect();
    bars.pop();
    bars
}

/// Every two digits share five bars, for the first, and the five spaces between them, for the second.
fn interleaved(digits: &str) -> Vec<usize> {
    let mut bars = vec![1; 4];
    for pair in digits.as_bytes().chunks(2) {
        let [bar, space] = [pair[0], pair[1]].map(|b| two_widths(INTERLEAVED_WIDE[(b - b'0') as usize], 5));
        bars.extend(bar.zip(space).flat_map(|(b, s)| [b, s]));
    }
    bars.extend([WIDE, 1, 1]);
    bars
}

/// The left half of EAN and UPC codes.
fn ean_left(digits: &[usize], parity: &[u8]) -> Vec<usize> {
    let mut bars = vec![1; 3];
    for (&digit, side) in digits.iter().zip(parity) {
        let mut widths = EAN_WIDTHS[digit];
        if *side == b'G' {
            widths.reverse();
        }
        bars.extend(widths);
    }
    bars
}

/// EAN-13, or EAN-8 when there are eight digits.
fn encode_ean(digits: &str) -> Vec<usize> {
    let digits: Vec<usize> = digits.bytes().map(|b| (b - b'0') as usize).collect();
    let (mut bars, right) = if digits.len() == 8 {
        (ean_left(&digits[..4], b"LLLL"), &digits[4..])
    } else {
        (ean_left(&digits[1..7], EAN_PARITY[digits[0]]), &digits[7..])
    };
    bars.extend([1; 5]);
    // The same widths, now starting with a bar.
    bars.extend(right.iter().flat_map(|&digit| EAN_WIDTHS[digit]));
    bars.extend([1; 3]);
    bars
}

/// UPC-E is a UPC-A code of which zeros are left out.
fn upc_e(text: &str) -> Result<(Vec<usize>, String), String> {
    let problem = "UPC-E needs 6 digits, or 7 or 8 with a 0 or 1 in front and the check digit at the end.";
    let all = if text.len() == 6 { format!("0{text}") } else { text.to_string() };
    if !all.bytes().all(|b| b.is_ascii_digit()) || !matches!(all.len(), 7 | 8) || !all.starts_with(['0', '1']) {
        return Err(problem.into());
    }
    let (system, d) = (&all[..1], &all[1..7]);
    let full = match &d[5..] {
        "0" | "1" | "2" => format!("{system}{}{}0000{}", &d[..2], &d[5..], &d[2..5]),
        "3" => format!("{system}{}00000{}", &d[..3], &d[3..5]),
        "4" => format!("{system}{}00000{}", &d[..4], &d[4..5]),
        _ => format!("{system}{}0000{}", &d[..5], &d[5..]),
    };
    let full = with_check_digit(&format!("{full}{}", &all[7..]), 12)?;
    let check = (full.as_bytes()[11] - b'0') as usize;
    let mut parity = *UPC_E_PARITY[check];
    if system == "1" {
        parity = parity.map(|side| if side == b'G' { b'L' } else { b'G' });
    }
    let digits: Vec<usize> = d.bytes().map(|b| (b - b'0') as usize).collect();
    let mut bars = ean_left(&digits, &parity);
    bars.extend([1; 6]);
    Ok((bars, format!("{system}{d}{check}")))
}

/// Turns `(01)09501101530003(10)ABC` into characters, with None for the FNC1 sign.
fn gs1(text: &str) -> Result<Vec<Option<u8>>, String> {
    let problem = "UCC/EAN-128 needs a code in brackets before each part, such as (01)09501101530003(10)ABC.";
    let mut data = Vec::new();
    // It starts with FNC1, which also ends a part without a fixed length.
    let mut open = true;
    for part in text.strip_prefix('(').ok_or(problem)?.split('(') {
        let (id, value) = part.split_once(')').ok_or(problem)?;
        if !(2..=4).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_digit()) || value.is_empty() {
            return Err(problem.into());
        }
        if open {
            data.push(None);
        }
        let fixed = match id[..2].parse::<u8>().map_err(|_| problem)? {
            0 => Some(20),
            1..=3 => Some(16),
            4 => Some(18),
            11..=19 => Some(8),
            20 => Some(4),
            31..=36 => Some(10),
            41 => Some(16),
            _ => None,
        };
        if let Some(length) = fixed.filter(|length| id.len() + value.chars().count() != *length) {
            return Err(format!("The part after ({id}) must have {} digits.", length - id.len()));
        }
        if fixed.is_some() {
            only_digits(value).map_err(|_| format!("The part after ({id}) can only contain digits."))?;
        }
        if matches!(id, "00" | "01" | "02") {
            with_check_digit(value, value.len()).map_err(|e| format!("({id}): {e}"))?;
        }
        open = fixed.is_none();
        data.extend(id.bytes().chain(value.bytes()).map(Some));
    }
    Ok(data)
}

impl Set {
    /// The symbol for the start of `data`, and how many characters it takes.
    fn symbol(self, data: &[Option<u8>]) -> Option<(usize, usize)> {
        let digit = |b: &Option<u8>| b.filter(u8::is_ascii_digit).map(|b| (b - b'0') as usize);
        match (self, *data.first()?) {
            (_, None) => Some((FNC1, 1)),
            (A, Some(b @ 0..32)) => Some((b as usize + 64, 1)),
            (A, Some(b @ 32..96)) | (B, Some(b @ 32..128)) => Some((b as usize - 32, 1)),
            (C, _) => Some((digit(&data[0])? * 10 + digit(data.get(1)?)?, 2)),
            _ => None,
        }
    }
}

/// Finds the shortest code that uses only the given sets.
fn encode_128(data: &[Option<u8>], sets: &[Set], text: &str) -> Result<Vec<usize>, String> {
    if let Some(c) = text.chars().find(|c| !(' '..='~').contains(c)) {
        return Err(format!("A barcode cannot contain \"{c}\": use plain letters, digits and symbols."));
    }
    // For each position: the least symbols from there when it is written in each set, if possible.
    let mut costs = vec![vec![Some(0); sets.len()]; data.len() + 1];
    // Changing to another set takes a symbol.
    let next = |costs: &[Option<usize>], set: usize| {
        let options = costs.iter().enumerate().filter_map(|(i, c)| Some(((*c)? + (i != set) as usize, i != set, i)));
        options.min().map(|(cost, _, i)| (cost, i))
    };
    for at in (0..data.len()).rev() {
        for (i, set) in sets.iter().enumerate() {
            costs[at][i] = set.symbol(&data[at..]).and_then(|(_, n)| Some(next(&costs[at + n], i)?.0 + 1));
        }
    }
    let best = costs[0].iter().enumerate().filter_map(|(i, c)| Some(((*c)?, i))).min();
    let (_, mut set) = best.ok_or(match sets {
        [A] => "Code 128 A has no small letters: use capitals, or choose auto.",
        [C] => "Code 128 C needs an even number of digits, and nothing else.",
        _ => "This text does not fit in the barcode.",
    })?;
    let number = |set: Set, a, b, c| match set {
        A => a,
        B => b,
        C => c,
    };
    let mut codes = vec![number(sets[set], 103, 104, 105)];
    let mut at = 0;
    while at < data.len() {
        let (_, to) = next(&costs[at], set).expect("a way through was found");
        if to != set {
            codes.push(number(sets[to], 101, 100, 99));
            set = to;
        }
        let (symbol, n) = sets[set].symbol(&data[at..]).expect("a way through was found");
        codes.push(symbol);
        at += n;
    }
    let checksum = codes.iter().enumerate().map(|(i, code)| i.max(1) * code).sum::<usize>() % 103;
    codes.extend([checksum, STOP]);
    Ok(codes.iter().flat_map(|&c| WIDTHS[c].bytes().map(|w| (w - b'0') as usize)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTO: Kind = TYPES[0].1;

    fn widths(kind: Kind, text: &str) -> Vec<usize> {
        match encode(kind, text).unwrap().0 {
            Bars::Widths(widths) => widths,
            Bars::Heights(_) => panic!("not a barcode with widths"),
        }
    }

    fn readable(kind: Kind, text: &str) -> String {
        encode(kind, text).unwrap().1
    }

    #[test]
    fn code_128() {
        // "Wikipedia" is the published example; its check symbol is 88.
        let bars = widths(AUTO, "Wikipedia");
        let check: String = bars[60..66].iter().map(|w| w.to_string()).collect();
        assert_eq!(check, WIDTHS[88]);
        let symbols = |kind, text| (widths(kind, text).iter().sum::<usize>() - 13) / 11;
        assert_eq!(symbols(AUTO, "Wikipedia"), 11);
        assert_eq!(symbols(AUTO, "123456"), 5);
        assert_eq!(symbols(AUTO, "AB12345678"), 9, "changes to C halfway");
        assert_eq!(symbols(Kind::Code128(&[B]), "123456"), 8);
        assert_eq!(symbols(Kind::Code128(&[A]), "AB12"), 6);
        for (kind, bad) in [(AUTO, "café"), (Kind::Code128(&[A]), "a"), (Kind::Code128(&[C]), "123"), (Kind::Code128(&[C]), "AB")] {
            assert!(encode(kind, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn gs1_128() {
        let data = gs1("(01)09501101530003(10)AB(17)250101").unwrap();
        let text: String = data.iter().map(|b| b.map_or('#', char::from)).collect();
        assert_eq!(text, "#010950110153000310AB#17250101");
        for bad in ["0109501101530003", "(01)123", "(01)09501101530004", "(01", "(x)1", "(10)", ""] {
            assert!(encode(Kind::Gs1_128, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn product_codes() {
        let (bars, digits) = encode(Kind::Ean13, "400638133393").unwrap();
        assert_eq!(digits, "4006381333931");
        assert_eq!(encode(Kind::Ean13, "4006381333931").unwrap().0, bars);
        assert_eq!(widths(Kind::Ean13, "4006381333931").iter().sum::<usize>(), 95);
        assert_eq!(readable(Kind::UpcA, "03600029145"), "036000291452");
        assert_eq!(widths(Kind::UpcA, "036000291452"), widths(Kind::Ean13, "0036000291452"));
        assert_eq!(readable(Kind::Ean8, "9638507"), "96385074");
        assert_eq!(widths(Kind::Ean8, "9638507").iter().sum::<usize>(), 67);
        assert_eq!(readable(Kind::Itf14, "1540014128876"), "15400141288763");
        for text in ["123456", "0123456", "01234565"] {
            assert_eq!(readable(Kind::UpcE, text), "01234565");
            assert_eq!(widths(Kind::UpcE, text).iter().sum::<usize>(), 51);
        }
        for bad in ["4006381333932", "40063813339", "40063813339a", ""] {
            assert!(encode(Kind::Ean13, bad).is_err(), "{bad}");
        }
        for bad in ["01234566", "2123456", "12345", "12345é", ""] {
            assert!(encode(Kind::UpcE, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn checksums() {
        assert_eq!(readable(Kind::Code39Mod43, "code39"), "CODE39W");
        // The published example of this checksum.
        assert_eq!(readable(Kind::CodabarLibrary(RightToLeft), "7992739871"), "79927398713");
        // 7 doubled is 14, so 5, and 9: 14, against 7 and 9 doubled, so 9: 16.
        assert_eq!(readable(Kind::Code39Library(LeftToRight), "79"), "796");
        assert_eq!(readable(Kind::Code39Library(RightToLeft), "79"), "794");
    }

    #[test]
    fn two_width_codes() {
        // Each character is 6 narrow and 3 wide parts and a space.
        assert_eq!(widths(Kind::Code39, "AB").iter().sum::<usize>(), 4 * 16 - 1);
        assert_eq!(widths(Kind::Codabar, "12"), widths(Kind::Codabar, "a12a"));
        assert_ne!(widths(Kind::Codabar, "12"), widths(Kind::Codabar, "B12C"));
        assert_eq!(widths(Kind::Interleaved, "12"), [1, 1, 1, 1, 3, 1, 1, 3, 1, 1, 1, 1, 3, 3, 3, 1, 1]);
        for (kind, bad) in [(Kind::Code39, "a*"), (Kind::Codabar, "1A2"), (Kind::Codabar, "é"), (Kind::Interleaved, "123")] {
            assert!(encode(kind, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn postnet() {
        // The published example: 55555-1237 has check digit 2.
        let Bars::Heights(bars) = encode(Kind::Postnet, "55555-1237").unwrap().0 else { panic!() };
        let bars: String = bars.iter().map(|&tall| if tall { '|' } else { '.' }).collect();
        assert_eq!(bars, format!("|{}...||..|.|..||.|...|..|.||", ".|.|.".repeat(5)));
        assert!(encode(Kind::Postnet, "1234").is_err() && encode(Kind::Postnet, "1234a").is_err());
    }
}

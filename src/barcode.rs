//! Code 128, EAN-13 and UPC-A barcodes, and QR codes.
use qrcodegen::{QrCode, QrCodeEcc};

/// The position is the type stored in label files.
pub const TYPES: [&str; 4] = ["Code 128", "QR code", "EAN-13", "UPC-A"];
pub const QR: usize = 1;
const EAN_13: usize = 2;
const UPC_A: usize = 3;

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
const START_B: usize = 104;
const START_C: usize = 105;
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

/// Returns the widths, in modules, of alternating bars and spaces, starting with a bar,
/// and the text to show below them.
pub fn encode(kind: usize, text: &str) -> Result<(Vec<usize>, String), String> {
    match kind {
        EAN_13 => {
            let digits = with_check_digit(text, 13)?;
            Ok((encode_ean(&digits), digits))
        }
        UPC_A => {
            let digits = with_check_digit(text, 12)?;
            // UPC-A is EAN-13 with a leading zero.
            Ok((encode_ean(&format!("0{digits}")), digits))
        }
        _ => Ok((encode_128(text)?, text.into())),
    }
}

/// Adds the check digit when it is left out, and verifies it otherwise.
fn with_check_digit(text: &str, len: usize) -> Result<String, String> {
    if !text.bytes().all(|b| b.is_ascii_digit()) || !(len - 1..=len).contains(&text.len()) {
        return Err(format!("This barcode needs {} digits, or {len} with the check digit.", len - 1));
    }
    let (body, check) = text.split_at(len - 1);
    let sum: u32 = body.bytes().rev().enumerate().map(|(i, b)| (b - b'0') as u32 * if i % 2 == 0 { 3 } else { 1 }).sum();
    let expected = ((10 - sum % 10) % 10).to_string();
    if !check.is_empty() && check != expected {
        return Err(format!("The check digit is wrong: the last digit should be {expected}. Is there a typing mistake?"));
    }
    Ok(format!("{body}{expected}"))
}

fn encode_ean(digits: &str) -> Vec<usize> {
    let digits: Vec<usize> = digits.bytes().map(|b| (b - b'0') as usize).collect();
    let mut bars = vec![1; 3];
    for (&digit, side) in digits[1..7].iter().zip(EAN_PARITY[digits[0]]) {
        let mut widths = EAN_WIDTHS[digit];
        if *side == b'G' {
            widths.reverse();
        }
        bars.extend(widths);
    }
    bars.extend([1; 5]);
    // The same widths, now starting with a bar.
    bars.extend(digits[7..].iter().flat_map(|&digit| EAN_WIDTHS[digit]));
    bars.extend([1; 3]);
    bars
}

fn encode_128(text: &str) -> Result<Vec<usize>, String> {
    if let Some(c) = text.chars().find(|c| !(' '..='~').contains(c)) {
        return Err(format!("A barcode cannot contain \"{c}\": use plain letters, digits and symbols."));
    }
    let bytes = text.as_bytes();
    // Set C packs two digits in a symbol, which halves the length of plain numbers.
    let mut codes = if bytes.len().is_multiple_of(2) && bytes.iter().all(u8::is_ascii_digit) {
        let pairs = bytes.chunks(2).map(|p| ((p[0] - b'0') * 10 + p[1] - b'0') as usize);
        std::iter::once(START_C).chain(pairs).collect::<Vec<_>>()
    } else {
        std::iter::once(START_B).chain(bytes.iter().map(|b| (b - b' ') as usize)).collect()
    };
    let checksum = codes.iter().enumerate().map(|(i, code)| i.max(1) * code).sum::<usize>() % 103;
    codes.extend([checksum, STOP]);
    Ok(codes.iter().flat_map(|&c| WIDTHS[c].bytes().map(|w| (w - b'0') as usize)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_barcode() {
        // "Wikipedia" is the published example; its check symbol is 88.
        let bars = encode_128("Wikipedia").unwrap();
        let check: String = bars[60..66].iter().map(|w| w.to_string()).collect();
        assert_eq!(check, WIDTHS[88]);
        assert_eq!(bars.iter().sum::<usize>(), 11 * 11 + 13);
        assert_eq!(encode_128("123456").unwrap().iter().sum::<usize>(), 5 * 11 + 13);
        assert!(encode_128("café").is_err());
    }

    #[test]
    fn product_codes() {
        let (bars, digits) = encode(EAN_13, "400638133393").unwrap();
        assert_eq!(digits, "4006381333931");
        assert_eq!(bars.iter().sum::<usize>(), 95);
        assert_eq!(encode(EAN_13, "4006381333931").unwrap().0, bars);
        assert_eq!(encode(UPC_A, "03600029145").unwrap().1, "036000291452");
        assert_eq!(encode(UPC_A, "036000291452").unwrap().0, encode(EAN_13, "0036000291452").unwrap().0);
        for bad in ["4006381333932", "40063813339", "40063813339a", ""] {
            assert!(encode(EAN_13, bad).is_err(), "{bad}");
        }
    }
}

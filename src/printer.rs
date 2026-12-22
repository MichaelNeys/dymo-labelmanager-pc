//! Wire protocol of the DYMO LabelMANAGER PC, recovered from lmpc.dll and lmpcmon.dll:
//!   ESC A      request status; bits 0-1 of the first reply byte are the loaded tape size
//!   ESC B n    skip n bytes at the start of every line
//!   ESC C n    tape colour (adjusts print heat)
//!   ESC D n    bytes per line
//!   SYN data   print one line across the tape, most significant bit at the bottom edge
use crate::label::{MARGIN, Raster, Tape};
use rusb::{Context, UsbContext};
use std::time::Duration;

const ESC: u8 = 0x1b;
const SYN: u8 = 0x16;
const HEAD: usize = 96;
/// Dots between the print head and the cutter.
const CUTTER: usize = 55;

fn blank(out: &mut Vec<u8>, lines: usize) {
    if lines > 0 {
        out.extend([ESC, b'D', 0]);
        out.extend(std::iter::repeat_n(SYN, lines));
    }
}

/// Packs one line; the tape runs centred under the head, so narrower tapes are offset.
fn pack(height: usize, ink: impl Fn(usize) -> bool) -> [u8; HEAD / 8] {
    let offset = (HEAD - height) / 2;
    let mut line = [0; HEAD / 8];
    for y in (0..height).filter(|&y| ink(y)) {
        let bit = offset + height - 1 - y;
        line[bit / 8] |= 0x80 >> (bit % 8);
    }
    line
}

fn line(out: &mut Vec<u8>, data: &[u8]) {
    out.extend([ESC, b'D', data.len() as u8, SYN]);
    out.extend(data);
}

pub fn encode(label: &Raster, color: usize, copies: usize) -> Vec<u8> {
    let mut out = vec![ESC, b'B', 0, ESC, b'C', color as u8];
    for copy in 0..copies {
        if copy == 0 {
            // The rest of the left margin was fed past the head when the last job ended.
            blank(&mut out, MARGIN - CUTTER);
        } else {
            line(&mut out, &pack(label.height, |y| 0x99 & (0x80 >> (y % 8)) != 0));
            blank(&mut out, MARGIN);
        }
        let mut skipped = 0;
        for x in 0..label.width {
            let data = pack(label.height, |y| label.ink(x, y));
            match data.iter().rposition(|&b| b != 0) {
                None => skipped += 1,
                Some(last) => {
                    blank(&mut out, std::mem::take(&mut skipped));
                    line(&mut out, &data[..=last]);
                }
            }
        }
        blank(&mut out, skipped + MARGIN);
    }
    blank(&mut out, CUTTER);
    out
}

pub fn print(data: &[u8], tape: &Tape) -> Result<(), String> {
    let usb = |e: rusb::Error| match e {
        rusb::Error::Access => "No permission to use the printer. Install the udev rule (see README.md) and replug it.".into(),
        rusb::Error::Busy => "The printer is in use by another program.".into(),
        rusb::Error::Timeout => "The printer stopped responding. Check its power and the tape cassette.".into(),
        e => format!("USB error: {e}"),
    };
    let device = Context::new()
        .and_then(|c| c.devices())
        .map_err(usb)?
        .iter()
        .find(|d| d.device_descriptor().is_ok_and(|d| (d.vendor_id(), d.product_id()) == (0x0922, 0x0011)))
        .ok_or("No LabelMANAGER PC found. Is it plugged in and powered on?")?;
    let handle = device.open().map_err(usb)?;
    handle.set_auto_detach_kernel_driver(true).map_err(usb)?;
    handle.claim_interface(0).map_err(usb)?;

    let send = |mut data: &[u8]| {
        while !data.is_empty() {
            // Small chunks: the printer only accepts data as fast as it prints (10 mm/s).
            let chunk = &data[..data.len().min(64)];
            let sent = handle.write_interrupt(0x02, chunk, Duration::from_secs(10)).map_err(usb)?;
            data = &data[sent..];
        }
        Ok::<_, String>(())
    };

    send(&[ESC, b'A'])?;
    let mut status = [0; 8];
    // Like DYMO's driver, print anyway when the printer reports no status or no tape size.
    match handle.read_interrupt(0x81, &mut status, Duration::from_secs(2)) {
        Ok(_) | Err(rusb::Error::Timeout) => {}
        Err(e) => return Err(usb(e)),
    }
    let loaded = status[0] & 3;
    if loaded != 0 && loaded != tape.code {
        let size = ["", "6 mm", "19 or 24 mm", "9 or 12 mm"][loaded as usize];
        return Err(format!("The printer holds a {size} tape, but this label is for {}.", tape.name));
    }
    send(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Replays the byte stream the way the printer does.
    fn decode(data: &[u8]) -> Vec<[u8; 12]> {
        let (mut i, mut n, mut lines) = (0, 0, vec![]);
        while i < data.len() {
            if data[i] == SYN {
                let mut l = [0; 12];
                l[..n].copy_from_slice(&data[i + 1..i + 1 + n]);
                lines.push(l);
                i += 1 + n;
            } else {
                assert_eq!(data[i], ESC);
                if data[i + 1] == b'D' {
                    n = data[i + 2] as usize;
                }
                i += 3;
            }
        }
        lines
    }

    #[test]
    fn stream_matches_label() {
        // 12 mm tape: ink top-left and bottom-right, empty column between.
        let mut label = Raster { width: 3, height: 56, dots: vec![false; 3 * 56] };
        label.dots[0] = true;
        label.dots[55 * 3 + 2] = true;
        let lines = decode(&encode(&label, 0, 2));
        assert_eq!(lines.len(), 16 + 3 + 71 + 1 + 71 + 3 + 71 + 55);
        let at = |bit: usize| {
            let mut l = [0; 12];
            l[bit / 8] = 0x80 >> (bit % 8);
            l
        };
        for start in [16, 16 + 3 + 71 + 1 + 71] {
            assert_eq!(lines[start..start + 3], [at(75), [0; 12], at(20)]);
        }
        assert_ne!(lines[16 + 3 + 71], [0; 12]); // cut mark
        assert_eq!(lines.iter().filter(|l| **l != [0; 12]).count(), 5);
    }
}

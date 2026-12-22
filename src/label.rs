use crate::barcode;
use gdk_pixbuf::Pixbuf;
use std::path::{Path, PathBuf};

pub const DPI: f64 = 180.0;
/// Blank dots at each end of a label.
pub const MARGIN: usize = 71;
/// Longest label DYMO's driver accepts, in dots.
pub const MAX_LENGTH: usize = 10_000;

/// Dots per barcode module (0.28 mm), and the least for a QR code; one dot is too fine for most scanners.
const MODULE: f64 = 2.0;
/// Blank modules a scanner needs on each side of a barcode.
const QUIET: usize = 11;
/// The same for a QR code.
const QR_QUIET: usize = 4;
/// Height of the readable text below a barcode, in dots.
const CAPTION: f64 = 14.0;

pub struct Tape {
    pub name: &'static str,
    pub mm: f64,
    /// Printable height in dots.
    pub height: usize,
    /// Size reported by the printer for this tape.
    pub code: u8,
}

pub const TAPES: [Tape; 5] = [
    Tape { name: "6 mm", mm: 6.0, height: 32, code: 1 },
    Tape { name: "9 mm", mm: 9.0, height: 56, code: 3 },
    Tape { name: "12 mm", mm: 12.0, height: 56, code: 3 },
    Tape { name: "19 mm", mm: 19.0, height: 96, code: 2 },
    Tape { name: "24 mm", mm: 24.0, height: 96, code: 2 },
];

/// Name, tape colour, ink colour. The position is the printer's colour code.
pub const COLORS: [(&str, u32, u32); 13] = [
    ("Black on white", 0xffffff, 0x000000),
    ("Black on blue", 0x4a90d9, 0x000000),
    ("Black on red", 0xe0453a, 0x000000),
    ("Black on silver", 0xc0c0c0, 0x000000),
    ("Black on yellow", 0xffe138, 0x000000),
    ("Black on gold", 0xd4af37, 0x000000),
    ("Black on green", 0x4caf50, 0x000000),
    ("Black on fluorescent green", 0x8cff32, 0x000000),
    ("Black on fluorescent red", 0xff5a4f, 0x000000),
    ("White on clear", 0x9aa5ad, 0xffffff),
    ("White on black", 0x111111, 0xffffff),
    ("Blue on white", 0xffffff, 0x1b3fae),
    ("Red on white", 0xffffff, 0xc81e1e),
];

/// Name, line width, corner radius.
pub const BORDERS: [(&str, f64, f64); 4] =
    [("None", 0.0, 0.0), ("Thin", 1.0, 0.0), ("Thick", 3.0, 0.0), ("Rounded", 2.0, 10.0)];

pub const ALIGNS: [pango::Alignment; 3] =
    [pango::Alignment::Left, pango::Alignment::Center, pango::Alignment::Right];

#[derive(Clone)]
pub struct Label {
    pub text: String,
    pub font: String,
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub align: usize,
    pub border: usize,
    pub tape: usize,
    pub color: usize,
    /// Whole label including margins; None fits the contents.
    pub length_cm: Option<f64>,
    pub picture: Option<(PathBuf, Pixbuf)>,
    pub barcode: String,
    pub barcode_type: usize,
    /// Print the barcode's contents in readable form below it.
    pub barcode_text: bool,
}

impl Default for Label {
    fn default() -> Self {
        Label {
            text: String::new(),
            font: "Sans".into(),
            size: 19.0,
            bold: false,
            italic: false,
            underline: false,
            align: 0,
            border: 0,
            tape: 2,
            color: 0,
            length_cm: None,
            picture: None,
            barcode: String::new(),
            barcode_type: 0,
            barcode_text: true,
        }
    }
}

/// A barcode ready to draw.
enum Symbol {
    /// Widths of alternating bars and spaces, in modules, and the readable text.
    Bars(Vec<usize>, String),
    /// The code and its dots per module.
    Qr(qrcodegen::QrCode, f64),
}

pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub dots: Vec<bool>,
}

impl Raster {
    pub fn ink(&self, x: usize, y: usize) -> bool {
        self.dots[y * self.width + x]
    }
}

pub fn load_picture(path: &Path) -> Result<(PathBuf, Pixbuf), String> {
    let pixbuf = Pixbuf::from_file(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    Ok((path.into(), pixbuf))
}

fn to_surface(pixbuf: &Pixbuf) -> Result<cairo::ImageSurface, Box<dyn std::error::Error>> {
    let (width, height) = (pixbuf.width() as usize, pixbuf.height() as usize);
    let (channels, rowstride) = (pixbuf.n_channels() as usize, pixbuf.rowstride() as usize);
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width as i32, height as i32)?;
    let stride = surface.stride() as usize;
    let source = pixbuf.read_pixel_bytes();
    {
        let mut target = surface.data()?;
        for y in 0..height {
            for x in 0..width {
                let p = &source[y * rowstride + x * channels..][..channels];
                let alpha = if channels == 4 { p[3] as u32 } else { 255 };
                let [r, g, b] = [p[0], p[1], p[2]].map(|c| c as u32 * alpha / 255);
                let argb = alpha << 24 | r << 16 | g << 8 | b;
                target[y * stride + x * 4..][..4].copy_from_slice(&argb.to_ne_bytes());
            }
        }
    }
    Ok(surface)
}

impl Label {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.picture.is_none() && self.barcode.is_empty()
    }

    /// Draws the label exactly as it will be printed, one dot per pixel, without the margins.
    pub fn render(&self) -> Result<Raster, Box<dyn std::error::Error>> {
        let height = TAPES[self.tape].height;
        let fixed = self
            .length_cm
            .map(|cm| ((cm / 2.54 * DPI) as usize).clamp(2 * MARGIN + 20, MAX_LENGTH) - 2 * MARGIN);
        let (_, stroke, radius) = BORDERS[self.border];
        let pad = if stroke > 0.0 { stroke + 3.0 } else { 0.0 };
        let side = if stroke > 0.0 { stroke + 8.0 } else { 0.0 };
        let inner_h = height as f64 - 2.0 * pad;
        let inner_w = fixed.map_or(f64::INFINITY, |w| w as f64 - 2.0 * side);

        let symbol = if self.barcode.is_empty() {
            None
        } else if self.barcode_type == barcode::QR {
            let qr = barcode::encode_qr(&self.barcode)?;
            // Above and below, two blank modules must remain; unprintable tape counts as blank.
            let blank_h = if stroke > 0.0 { height as f64 - 2.0 * stroke } else { TAPES[self.tape].mm / 25.4 * DPI };
            let module = (inner_h / qr.size() as f64).min(blank_h / (qr.size() + 4) as f64).floor();
            if module < MODULE {
                return Err("The QR code does not fit: use a wider tape, less text or no border.".into());
            }
            Some(Symbol::Qr(qr, module))
        } else {
            let (bars, caption) = barcode::encode(self.barcode_type, &self.barcode)?;
            Some(Symbol::Bars(bars, caption))
        };
        let barcode_w = match &symbol {
            None => 0.0,
            Some(Symbol::Bars(bars, _)) => (bars.iter().sum::<usize>() + 2 * QUIET) as f64 * MODULE,
            Some(Symbol::Qr(qr, module)) => (qr.size() as usize + 2 * QR_QUIET) as f64 * module,
        };
        // Leave a picture at least some room next to it.
        let needed = barcode_w + if self.picture.is_some() { 10.0 } else { 0.0 };
        if symbol.is_some() && needed > inner_w.min((MAX_LENGTH - 2 * MARGIN) as f64 - 2.0 * side) {
            // Rounded up, so that entering the suggested length works.
            let cm = ((needed + 2.0 * side + 2.0 * MARGIN as f64) / DPI * 25.4).ceil() / 10.0;
            return Err(format!("The barcode does not fit: the label must be at least {cm:.1} cm long.").into());
        }

        let picture = self.picture.as_ref().map(|(_, p)| {
            let (w, h) = (p.width() as f64, p.height() as f64);
            (p, (inner_h / h).min((inner_w - barcode_w) / w))
        });
        let picture_w = picture.map_or(0.0, |(p, scale)| p.width() as f64 * scale);
        let gap = if picture.is_some() && !self.text.is_empty() { 8.0 } else { 0.0 };
        let before_text = picture_w + gap + barcode_w;

        let scratch = cairo::ImageSurface::create(cairo::Format::Rgb24, 1, 1)?;
        let layout = pangocairo::functions::create_layout(&cairo::Context::new(&scratch)?);
        let mut options = cairo::FontOptions::new()?;
        options.set_antialias(cairo::Antialias::None);
        options.set_hint_metrics(cairo::HintMetrics::On);
        pangocairo::functions::context_set_font_options(&layout.context(), Some(&options));
        layout.set_text(&self.text);
        layout.set_alignment(ALIGNS[self.align]);
        if self.underline {
            let attrs = pango::AttrList::new();
            attrs.insert(pango::AttrInt::new_underline(pango::Underline::Single));
            layout.set_attributes(Some(&attrs));
        }
        let mut font = pango::FontDescription::from_string(&self.font);
        font.set_weight(if self.bold { pango::Weight::Bold } else { pango::Weight::Normal });
        font.set_style(if self.italic { pango::Style::Italic } else { pango::Style::Normal });
        // Shrink the text until it fits, as the original program did.
        let mut size = self.size;
        let (text_w, text_h) = loop {
            font.set_absolute_size(size * DPI / 72.0 * pango::SCALE as f64);
            layout.set_font_description(Some(&font));
            let (w, h) = layout.pixel_size();
            let (w, h) = (w as f64, h as f64);
            if size <= 2.0 || (h <= inner_h && w <= inner_w - before_text) {
                break (w, h);
            }
            size -= 0.5;
        };

        let content_w = before_text + text_w;
        let width = fixed
            .unwrap_or((content_w + 2.0 * side).ceil() as usize)
            .clamp(1, MAX_LENGTH - 2 * MARGIN);
        let free = width as f64 - 2.0 * side - content_w;
        let x = side + free.max(0.0) * self.align as f64 / 2.0;

        let mut surface = cairo::ImageSurface::create(cairo::Format::Rgb24, width as i32, height as i32)?;
        {
            let cr = cairo::Context::new(&surface)?;
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.paint()?;
            if let Some((pixbuf, scale)) = picture {
                cr.save()?;
                cr.translate(x, (height as f64 - pixbuf.height() as f64 * scale) / 2.0);
                cr.scale(scale, scale);
                cr.set_source_surface(to_surface(pixbuf)?, 0.0, 0.0)?;
                cr.paint()?;
                cr.restore()?;
            }
            cr.set_source_rgb(0.0, 0.0, 0.0);
            cr.set_antialias(cairo::Antialias::None);
            let left = (x + picture_w + gap).round();
            match &symbol {
                None => {}
                Some(Symbol::Bars(bars, text)) => {
                    let mut bars_h = inner_h;
                    if self.barcode_text {
                        let caption = pangocairo::functions::create_layout(&cr);
                        pangocairo::functions::context_set_font_options(&caption.context(), Some(&options));
                        let mut font = pango::FontDescription::from_string(&self.font);
                        font.set_absolute_size(CAPTION * pango::SCALE as f64);
                        caption.set_font_description(Some(&font));
                        caption.set_text(text);
                        let (w, h) = caption.pixel_size();
                        bars_h -= h as f64;
                        cr.move_to(left + ((barcode_w - w as f64) / 2.0).round(), pad + bars_h);
                        pangocairo::functions::show_layout(&cr, &caption);
                    }
                    let mut bar_x = left + QUIET as f64 * MODULE;
                    for (i, &modules) in bars.iter().enumerate() {
                        let w = modules as f64 * MODULE;
                        if i % 2 == 0 {
                            cr.rectangle(bar_x, pad, w, bars_h);
                        }
                        bar_x += w;
                    }
                }
                Some(Symbol::Qr(qr, module)) => {
                    let qr_x = left + QR_QUIET as f64 * module;
                    let qr_y = ((height as f64 - qr.size() as f64 * module) / 2.0).floor();
                    for (row, col) in (0..qr.size()).flat_map(|row| (0..qr.size()).map(move |col| (row, col))) {
                        if qr.get_module(col, row) {
                            cr.rectangle(qr_x + col as f64 * module, qr_y + row as f64 * module, *module, *module);
                        }
                    }
                }
            }
            cr.fill()?;
            cr.move_to(x + before_text, ((height as f64 - text_h) / 2.0).round());
            pangocairo::functions::show_layout(&cr, &layout);
            if stroke > 0.0 {
                let (l, t) = (stroke / 2.0, stroke / 2.0);
                let (r, b) = (width as f64 - l, height as f64 - t);
                use std::f64::consts::{FRAC_PI_2, PI};
                cr.new_path();
                cr.arc(r - radius, t + radius, radius, -FRAC_PI_2, 0.0);
                cr.arc(r - radius, b - radius, radius, 0.0, FRAC_PI_2);
                cr.arc(l + radius, b - radius, radius, FRAC_PI_2, PI);
                cr.arc(l + radius, t + radius, radius, PI, PI + FRAC_PI_2);
                cr.close_path();
                cr.set_line_width(stroke);
                cr.stroke()?;
            }
        }
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().expect("no other references to the surface");
        // shortcut: pictures are cut to pure black/white at 50%, dither here if photos are needed
        let dots = (0..width * height)
            .map(|i| {
                let p = i / width * stride + i % width * 4;
                data[p..p + 3].iter().map(|&c| c as u32).sum::<u32>() < 3 * 128
            })
            .collect();
        Ok(Raster { width, height, dots })
    }

    pub fn save(&self, path: &Path) -> Result<(), glib::Error> {
        let k = glib::KeyFile::new();
        k.set_string("Label", "text", &self.text);
        k.set_string("Label", "font", &self.font);
        k.set_double("Label", "size", self.size);
        k.set_boolean("Label", "bold", self.bold);
        k.set_boolean("Label", "italic", self.italic);
        k.set_boolean("Label", "underline", self.underline);
        k.set_uint64("Label", "align", self.align as u64);
        k.set_uint64("Label", "border", self.border as u64);
        k.set_string("Label", "tape", TAPES[self.tape].name);
        k.set_uint64("Label", "color", self.color as u64);
        if let Some(cm) = self.length_cm {
            k.set_double("Label", "length_cm", cm);
        }
        if let Some((path, _)) = &self.picture {
            k.set_string("Label", "picture", &path.to_string_lossy());
        }
        k.set_string("Label", "barcode", &self.barcode);
        k.set_uint64("Label", "barcode_type", self.barcode_type as u64);
        k.set_boolean("Label", "barcode_text", self.barcode_text);
        k.save_to_file(path)
    }

    pub fn load(path: &Path) -> Result<Label, String> {
        let k = glib::KeyFile::new();
        let text = |e: glib::Error| format!("Cannot open {}: {e}", path.display());
        k.load_from_file(path, glib::KeyFileFlags::NONE).map_err(text)?;
        let index = |key, len| {
            let i = k.uint64("Label", key).map_err(text)? as usize;
            if i < len { Ok(i) } else { Err(format!("Invalid {key} in {}", path.display())) }
        };
        let tape = k.string("Label", "tape").map_err(text)?;
        Ok(Label {
            text: k.string("Label", "text").map_err(text)?.into(),
            font: k.string("Label", "font").map_err(text)?.into(),
            size: k.double("Label", "size").map_err(text)?.clamp(4.0, 60.0),
            bold: k.boolean("Label", "bold").map_err(text)?,
            italic: k.boolean("Label", "italic").map_err(text)?,
            underline: k.boolean("Label", "underline").map_err(text)?,
            align: index("align", ALIGNS.len())?,
            border: index("border", BORDERS.len())?,
            tape: TAPES.iter().position(|t| t.name == tape).ok_or("Unknown tape width")?,
            color: index("color", COLORS.len())?,
            length_cm: k.double("Label", "length_cm").ok(),
            picture: match k.string("Label", "picture") {
                Ok(p) => Some(load_picture(Path::new(p.as_str()))?),
                Err(_) => None,
            },
            // Absent in labels saved before barcodes existed.
            barcode: k.string("Label", "barcode").map(Into::into).unwrap_or_default(),
            barcode_type: match k.has_key("Label", "barcode_type") {
                Ok(true) => index("barcode_type", barcode::TYPES.len())?,
                _ => 0,
            },
            barcode_text: k.boolean("Label", "barcode_text").unwrap_or(true),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_and_round_trips() {
        let mut label = Label { text: "Tést\nline 2; \\n".into(), border: 1, ..Default::default() };
        let auto = label.render().unwrap();
        assert_eq!(auto.height, 56);
        assert!(auto.ink(0, 0) && auto.ink(auto.width - 1, 55), "border reaches the corners");

        // Long text in a fixed length shrinks instead of being cut off.
        label.border = 0;
        label.text = "2002 Annual Budget Projections".into();
        label.length_cm = Some(8.5);
        let fixed = label.render().unwrap();
        assert_eq!(fixed.width, 602 - 2 * MARGIN);
        assert!(fixed.dots.contains(&true));
        assert!((0..56).all(|y| !fixed.ink(fixed.width - 1, y)));

        // A picture wider than the label is scaled down to fit.
        let black = Pixbuf::new(gdk_pixbuf::Colorspace::Rgb, false, 8, 400, 20).unwrap();
        black.fill(0x000000ff);
        let picture = Label { picture: Some(("x.png".into(), black)), length_cm: Some(4.0), ..Default::default() };
        let raster = picture.render().unwrap();
        assert!(raster.ink(0, 28) && raster.ink(raster.width - 1, 28) && !raster.ink(0, 0));

        // Every printed row of the bars must reproduce the encoded widths.
        let mut coded = Label { barcode: "Ab-12".into(), border: 1, ..Default::default() };
        let raster = coded.render().unwrap();
        for y in [6, 25] {
            let row: Vec<bool> = (0..raster.width).map(|x| raster.ink(x, y)).collect();
            let runs: Vec<usize> = row.chunk_by(|a, b| a == b).map(|r| r.len()).collect();
            // Skip the border and quiet zone on both sides.
            let bars: Vec<usize> = runs[2..runs.len() - 2].iter().map(|n| n / 2).collect();
            assert_eq!(bars, barcode::encode(0, "Ab-12").unwrap().0);
        }
        coded.length_cm = Some(3.0);
        let error = coded.render().err().expect("a barcode is never cut off").to_string();
        let suggested = error.split(' ').find_map(|word| word.parse().ok());
        assert!(suggested.is_some());
        coded.length_cm = suggested;
        assert!(coded.render().is_ok());

        // A QR code is drawn module for module, centred, at the largest size that fits.
        let text = "https://example.com";
        let mut coded = Label { barcode: text.into(), barcode_type: barcode::QR, ..Default::default() };
        for (tape, module) in [(1, 2), (2, 2), (4, 3)] {
            coded.tape = tape;
            let (raster, qr) = (coded.render().unwrap(), barcode::encode_qr(text).unwrap());
            let size = qr.size() as usize;
            assert_eq!(raster.width, (size + 8) * module);
            let top = (raster.height - size * module) / 2;
            for (x, y) in (0..size * module).flat_map(|x| (0..size * module).map(move |y| (x, y))) {
                let expected = qr.get_module((x / module) as i32, (y / module) as i32);
                assert_eq!(raster.ink(x + 4 * module, y + top), expected);
            }
        }
        coded.tape = 0;
        assert!(coded.render().is_err(), "6 mm tape is too narrow for a QR code");
        label.barcode = "Zoë".into();
        label.barcode_type = barcode::QR;

        let path = std::env::temp_dir().join(format!("labelmanager-test-{}.label", std::process::id()));
        label.text = "Tést\nline 2; \\n ".into();
        label.save(&path).unwrap();
        let loaded = Label::load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((loaded.barcode.as_str(), loaded.barcode_type), ("Zoë", barcode::QR));
        assert_eq!((loaded.text, loaded.length_cm, loaded.tape), (label.text, Some(8.5), 2));
    }
}

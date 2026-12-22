use crate::barcode::{self, Bars, Kind};
use gdk_pixbuf::Pixbuf;
use std::path::{Path, PathBuf};
use unicode_segmentation::UnicodeSegmentation;

pub const DPI: f64 = 180.0;
/// Blank dots at each end of a label.
pub const MARGIN: usize = 71;
/// Longest label DYMO's driver accepts, in dots.
pub const MAX_LENGTH: usize = 10_000;

/// Name and dots per barcode module. One dot (0.14 mm) is too fine for most scanners.
pub const SIZES: [(&str, usize); 3] = [("Small", 2), ("Medium", 3), ("Large", 4)];
/// The least dots per module of a QR code.
const QR_MODULE: f64 = 2.0;
/// POSTNET has one size: the distance between bars and their width and heights, in dots.
const POSTNET: (f64, f64, f64, f64) = (8.0, 4.0, 23.0, 9.0);
/// Blank dots on each side of POSTNET.
const POSTNET_QUIET: f64 = 23.0;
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

pub struct Border {
    /// Stored in label files.
    pub name: &'static str,
    /// Line width in dots.
    width: f64,
    /// Corner radius.
    radius: f64,
    /// Lengths of a dash and of the space after it; 0 for a continuous line.
    dash: (f64, f64),
}

pub const BORDERS: [Border; 7] = [
    Border { name: "None", width: 0.0, radius: 0.0, dash: (0.0, 0.0) },
    Border { name: "Thin", width: 1.0, radius: 0.0, dash: (0.0, 0.0) },
    Border { name: "Thicker", width: 3.0, radius: 0.0, dash: (0.0, 0.0) },
    Border { name: "Fat", width: 5.0, radius: 0.0, dash: (0.0, 0.0) },
    Border { name: "Dashed", width: 2.0, radius: 0.0, dash: (10.0, 6.0) },
    Border { name: "Dotted", width: 3.0, radius: 0.0, dash: (3.0, 4.0) },
    Border { name: "Rounded", width: 2.0, radius: 10.0, dash: (0.0, 0.0) },
];
/// The borders of labels saved before borders were stored by name.
const OLD_BORDERS: [usize; 4] = [0, 1, 2, 6];

/// Where the readable text of a barcode goes. Stored in label files.
pub const CAPTIONS: [&str; 3] = ["None", "Above", "Below"];
const ABOVE: usize = 1;
const BELOW: usize = 2;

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
    /// Letters below each other, to read with the label held upright.
    pub vertical: bool,
    pub border: usize,
    pub tape: usize,
    pub color: usize,
    /// Whole label including margins; None fits the contents.
    pub length_cm: Option<f64>,
    pub picture: Option<(PathBuf, Pixbuf)>,
    pub barcode: String,
    pub barcode_type: usize,
    /// Where to print the barcode's contents in readable form, from `CAPTIONS`.
    pub barcode_text: usize,
    /// From `SIZES`.
    pub barcode_size: usize,
    /// Right of the text instead of left; on a vertical label below instead of above.
    pub barcode_right: bool,
    pub qr: String,
    pub qr_right: bool,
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
            vertical: false,
            border: 0,
            tape: 2,
            color: 0,
            length_cm: None,
            picture: None,
            barcode: String::new(),
            barcode_type: 0,
            barcode_text: BELOW,
            barcode_size: 0,
            barcode_right: false,
            qr: String::new(),
            qr_right: false,
        }
    }
}

/// A barcode ready to draw.
enum Symbol {
    /// The bars, their readable text and the dots per module.
    Bars(Bars, String, f64),
    /// The code and its dots per module.
    Qr(qrcodegen::QrCode, f64),
}

impl Symbol {
    /// Width in dots, with the blank space scanners need.
    fn width(&self) -> f64 {
        match self {
            Symbol::Bars(Bars::Widths(bars), _, module) => (bars.iter().sum::<usize>() + 2 * QUIET) as f64 * module,
            Symbol::Bars(Bars::Heights(bars), ..) => {
                (bars.len() - 1) as f64 * POSTNET.0 + POSTNET.1 + 2.0 * POSTNET_QUIET
            }
            Symbol::Qr(qr, module) => (qr.size() as usize + 2 * QR_QUIET) as f64 * module,
        }
    }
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

fn to_raster(mut surface: cairo::ImageSurface) -> Raster {
    surface.flush();
    let (width, height, stride) = (surface.width() as usize, surface.height() as usize, surface.stride() as usize);
    let data = surface.data().expect("no other references to the surface");
    // shortcut: pictures are cut to pure black/white at 50%, dither here if photos are needed
    let dots = (0..width * height)
        .map(|i| {
            let p = i / width * stride + i % width * 4;
            data[p..p + 3].iter().map(|&c| c as u32).sum::<u32>() < 3 * 128
        })
        .collect();
    Raster { width, height, dots }
}

impl Border {
    fn draw(&self, cr: &cairo::Context, width: f64, height: f64) -> Result<(), cairo::Error> {
        if self.width == 0.0 {
            return Ok(());
        }
        let (radius, l, t) = (self.radius, self.width / 2.0, self.width / 2.0);
        let (r, b) = (width - l, height - t);
        use std::f64::consts::{FRAC_PI_2, PI};
        cr.new_path();
        cr.arc(r - radius, t + radius, radius, -FRAC_PI_2, 0.0);
        cr.arc(r - radius, b - radius, radius, 0.0, FRAC_PI_2);
        cr.arc(l + radius, b - radius, radius, FRAC_PI_2, PI);
        cr.arc(l + radius, t + radius, radius, PI, PI + FRAC_PI_2);
        cr.close_path();
        cr.set_line_width(self.width);
        if self.dash.0 > 0.0 {
            cr.set_dash(&[self.dash.0, self.dash.1], 0.0);
        }
        cr.stroke()
    }

    /// A small empty label with this border.
    pub fn sample(&self) -> Result<Raster, cairo::Error> {
        let surface = cairo::ImageSurface::create(cairo::Format::Rgb24, 60, 22)?;
        {
            let cr = cairo::Context::new(&surface)?;
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.paint()?;
            cr.set_source_rgb(0.0, 0.0, 0.0);
            cr.set_antialias(cairo::Antialias::None);
            self.draw(&cr, 60.0, 22.0)?;
        }
        Ok(to_raster(surface))
    }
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

/// Takes the marks out of text such as `m^{2}` or `H_{2}O`. Also returns the marked parts, with
/// true for superscript.
// shortcut: a literal ^{...} cannot be printed, add an escape if someone needs it
fn scripts(text: &str) -> (String, Vec<(std::ops::Range<usize>, bool)>) {
    let (mut plain, mut parts, mut rest) = (String::new(), Vec::new(), text);
    while let Some(start) = rest.find("^{").into_iter().chain(rest.find("_{")).min() {
        let Some(length) = rest[start + 2..].find('}') else { break };
        plain.push_str(&rest[..start]);
        let from = plain.len();
        plain.push_str(&rest[start + 2..][..length]);
        parts.push((from..plain.len(), rest[start..].starts_with('^')));
        rest = &rest[start + 2 + length + 1..];
    }
    plain.push_str(rest);
    (plain, parts)
}

/// Puts every letter on its own line. Spaces and line ends become an empty line.
fn stack(text: &str, parts: &mut [(std::ops::Range<usize>, bool)]) -> String {
    let mut stacked = String::new();
    let old = parts.to_vec();
    for (at, letter) in text.trim_end().grapheme_indices(true) {
        if at > 0 {
            stacked.push('\n');
        }
        let from = stacked.len();
        if !letter.trim().is_empty() {
            stacked.push_str(letter);
        }
        for (part, (old, _)) in parts.iter_mut().zip(&old) {
            if old.start == at {
                part.0.start = from;
            }
            if old.contains(&at) {
                part.0.end = stacked.len();
            }
        }
    }
    stacked
}

impl Label {
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.picture.is_none() && self.barcode.is_empty() && self.qr.is_empty()
    }

    /// Draws the label exactly as it will be printed, one dot per pixel, without the margins.
    pub fn render(&self) -> Result<Raster, Box<dyn std::error::Error>> {
        let height = TAPES[self.tape].height;
        let fixed = self
            .length_cm
            .map(|cm| ((cm / 2.54 * DPI) as usize).clamp(2 * MARGIN + 20, MAX_LENGTH) - 2 * MARGIN);
        let stroke = BORDERS[self.border].width;
        let pad = if stroke > 0.0 { stroke + 3.0 } else { 0.0 };
        let side = if stroke > 0.0 { stroke + 8.0 } else { 0.0 };
        let inner_h = height as f64 - 2.0 * pad;
        let inner_w = fixed.map_or(f64::INFINITY, |w| w as f64 - 2.0 * side);

        // What goes left and right of the text.
        let mut symbols = [Vec::new(), Vec::new()];
        if !self.barcode.is_empty() {
            let (bars, caption) = barcode::encode(barcode::TYPES[self.barcode_type].1, &self.barcode)?;
            let module = SIZES[self.barcode_size].1 as f64;
            symbols[self.barcode_right as usize].push(Symbol::Bars(bars, caption, module));
        }
        if !self.qr.is_empty() {
            let qr = barcode::encode_qr(&self.qr)?;
            // Above and below, two blank modules must remain; unprintable tape counts as blank.
            let blank_h = if stroke > 0.0 { height as f64 - 2.0 * stroke } else { TAPES[self.tape].mm / 25.4 * DPI };
            let module = (inner_h / qr.size() as f64).min(blank_h / (qr.size() + 4) as f64).floor();
            if module < QR_MODULE {
                return Err("The QR code does not fit: use a wider tape, less text or no border.".into());
            }
            symbols[self.qr_right as usize].push(Symbol::Qr(qr, module));
        }
        let [left_w, right_w] = [0, 1].map(|i| symbols[i].iter().map(Symbol::width).sum::<f64>());
        let symbols_w = left_w + right_w;
        // Leave a picture at least some room next to it.
        let needed = symbols_w + if self.picture.is_some() { 10.0 } else { 0.0 };
        if symbols_w > 0.0 && needed > inner_w.min((MAX_LENGTH - 2 * MARGIN) as f64 - 2.0 * side) {
            // Rounded up, so that entering the suggested length works.
            let cm = ((needed + 2.0 * side + 2.0 * MARGIN as f64) / DPI * 25.4).ceil() / 10.0;
            let what = if self.barcode.is_empty() { "QR code" } else { "barcode" };
            return Err(format!("The {what} does not fit: the label must be at least {cm:.1} cm long.").into());
        }

        let picture = match &self.picture {
            Some((_, p)) if self.vertical => {
                Some(p.rotate_simple(gdk_pixbuf::PixbufRotation::Counterclockwise).ok_or("Not enough memory")?)
            }
            picture => picture.as_ref().map(|(_, p)| p.clone()),
        };
        let picture = picture.map(|p| {
            let (w, h) = (p.width() as f64, p.height() as f64);
            (p, (inner_h / h).min((inner_w - symbols_w) / w))
        });
        let picture_w = picture.as_ref().map_or(0.0, |(p, scale)| p.width() as f64 * scale);
        let gap = if picture.is_some() && !self.text.is_empty() { 8.0 } else { 0.0 };
        let before_text = picture_w + gap + left_w;

        let scratch = cairo::ImageSurface::create(cairo::Format::Rgb24, 1, 1)?;
        let layout = pangocairo::functions::create_layout(&cairo::Context::new(&scratch)?);
        let mut options = cairo::FontOptions::new()?;
        options.set_antialias(cairo::Antialias::None);
        options.set_hint_metrics(cairo::HintMetrics::On);
        pangocairo::functions::context_set_font_options(&layout.context(), Some(&options));
        let (mut text, mut parts) = scripts(&self.text);
        if self.vertical {
            text = stack(&text, &mut parts);
        }
        layout.set_text(&text);
        layout.set_alignment(if self.vertical { pango::Alignment::Center } else { ALIGNS[self.align] });
        let mut font = pango::FontDescription::from_string(&self.font);
        font.set_weight(if self.bold { pango::Weight::Bold } else { pango::Weight::Normal });
        font.set_style(if self.italic { pango::Style::Italic } else { pango::Style::Normal });
        // Shrink the text until it fits, as the original program did.
        let mut size = self.size;
        let (text_w, text_h) = loop {
            font.set_absolute_size(size * DPI / 72.0 * pango::SCALE as f64);
            layout.set_font_description(Some(&font));
            let attrs = pango::AttrList::new();
            if self.underline {
                attrs.insert(pango::AttrInt::new_underline(pango::Underline::Single));
            }
            for (range, above) in &parts {
                // Below each other, a raised letter would touch the one above it.
                let rise = if self.vertical { 0.0 } else if *above { 0.35 } else { -0.15 };
                let rise = size * DPI / 72.0 * pango::SCALE as f64 * rise;
                let mut rise = pango::AttrInt::new_rise(rise as i32);
                let mut scale = pango::AttrFloat::new_scale(0.65);
                rise.set_start_index(range.start as u32);
                rise.set_end_index(range.end as u32);
                scale.set_start_index(range.start as u32);
                scale.set_end_index(range.end as u32);
                attrs.insert(rise);
                attrs.insert(scale);
            }
            layout.set_attributes(Some(&attrs));
            let (w, h) = layout.pixel_size();
            let (w, h) = if self.vertical { (h as f64, w as f64) } else { (w as f64, h as f64) };
            if size <= 2.0 || (h <= inner_h && w <= inner_w - before_text - right_w) {
                break (w, h);
            }
            size -= 0.5;
        };

        let content_w = before_text + text_w + right_w;
        let width = fixed
            .unwrap_or((content_w + 2.0 * side).ceil() as usize)
            .clamp(1, MAX_LENGTH - 2 * MARGIN);
        let free = width as f64 - 2.0 * side - content_w;
        let x = side + free.max(0.0) * self.align as f64 / 2.0;

        let surface = cairo::ImageSurface::create(cairo::Format::Rgb24, width as i32, height as i32)?;
        {
            let cr = cairo::Context::new(&surface)?;
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.paint()?;
            if let Some((pixbuf, scale)) = &picture {
                cr.save()?;
                cr.translate(x, (height as f64 - pixbuf.height() as f64 * scale) / 2.0);
                cr.scale(*scale, *scale);
                cr.set_source_surface(to_surface(pixbuf)?, 0.0, 0.0)?;
                cr.paint()?;
                cr.restore()?;
            }
            cr.set_source_rgb(0.0, 0.0, 0.0);
            cr.set_antialias(cairo::Antialias::None);
            let starts = [x + picture_w + gap, x + before_text + text_w];
            for (symbols, start) in symbols.iter().zip(starts) {
                let mut left = start.round();
                for symbol in symbols {
                    self.draw_symbol(&cr, symbol, left, pad, height as f64, &options)?;
                    left += symbol.width();
                }
            }
            cr.save()?;
            if self.vertical {
                // The left end of the label becomes the top.
                cr.translate((x + before_text).round(), ((height as f64 + text_h) / 2.0).round());
                cr.rotate(-std::f64::consts::FRAC_PI_2);
                cr.move_to(0.0, 0.0);
            } else {
                cr.move_to(x + before_text, ((height as f64 - text_h) / 2.0).round());
            }
            pangocairo::functions::show_layout(&cr, &layout);
            cr.restore()?;
            BORDERS[self.border].draw(&cr, width as f64, height as f64)?;
        }
        Ok(to_raster(surface))
    }

    /// Draws a barcode or QR code from `left`, between `pad` and the same distance from the bottom.
    fn draw_symbol(
        &self,
        cr: &cairo::Context,
        symbol: &Symbol,
        left: f64,
        pad: f64,
        height: f64,
        options: &cairo::FontOptions,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match symbol {
            Symbol::Bars(bars, text, module) => {
                let (mut bars_y, mut bars_h) = (pad, height - 2.0 * pad);
                if self.barcode_text == ABOVE || self.barcode_text == BELOW {
                    let caption = pangocairo::functions::create_layout(cr);
                    pangocairo::functions::context_set_font_options(&caption.context(), Some(options));
                    let mut font = pango::FontDescription::from_string(&self.font);
                    font.set_absolute_size(CAPTION * pango::SCALE as f64);
                    caption.set_font_description(Some(&font));
                    caption.set_text(text);
                    let (w, h) = caption.pixel_size();
                    bars_h -= h as f64;
                    let mut text_y = pad + bars_h;
                    if self.barcode_text == ABOVE {
                        (text_y, bars_y) = (pad, pad + h as f64);
                    }
                    cr.move_to(left + ((symbol.width() - w as f64) / 2.0).round(), text_y);
                    pangocairo::functions::show_layout(cr, &caption);
                    cr.new_path();
                }
                match bars {
                    Bars::Widths(bars) => {
                        let mut bar_x = left + QUIET as f64 * module;
                        for (i, &modules) in bars.iter().enumerate() {
                            let w = modules as f64 * module;
                            if i % 2 == 0 {
                                cr.rectangle(bar_x, bars_y, w, bars_h);
                            }
                            bar_x += w;
                        }
                        // ITF-14 has a bar along the top and bottom, against scans of only a part.
                        if barcode::TYPES[self.barcode_type].1 == Kind::Itf14 {
                            for y in [bars_y, bars_y + bars_h - 2.0 * module] {
                                cr.rectangle(left, y, symbol.width(), 2.0 * module);
                            }
                        }
                    }
                    Bars::Heights(bars) => {
                        let (pitch, w, tall, short) = POSTNET;
                        if bars_h < tall {
                            return Err("POSTNET does not fit: use a wider tape, no readable text or no border.".into());
                        }
                        let bottom = bars_y + ((bars_h + tall) / 2.0).floor();
                        for (i, &is_tall) in bars.iter().enumerate() {
                            let h = if is_tall { tall } else { short };
                            cr.rectangle(left + POSTNET_QUIET + i as f64 * pitch, bottom - h, w, h);
                        }
                    }
                }
            }
            Symbol::Qr(qr, module) => {
                let qr_x = left + QR_QUIET as f64 * module;
                let qr_y = ((height - qr.size() as f64 * module) / 2.0).floor();
                for (row, col) in (0..qr.size()).flat_map(|row| (0..qr.size()).map(move |col| (row, col))) {
                    if qr.get_module(col, row) {
                        cr.rectangle(qr_x + col as f64 * module, qr_y + row as f64 * module, *module, *module);
                    }
                }
            }
        }
        cr.fill()?;
        Ok(())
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
        k.set_boolean("Label", "vertical", self.vertical);
        k.set_string("Label", "border_style", BORDERS[self.border].name);
        k.set_string("Label", "tape", TAPES[self.tape].name);
        k.set_uint64("Label", "color", self.color as u64);
        if let Some(cm) = self.length_cm {
            k.set_double("Label", "length_cm", cm);
        }
        if let Some((path, _)) = &self.picture {
            k.set_string("Label", "picture", &path.to_string_lossy());
        }
        k.set_string("Label", "barcode", &self.barcode);
        k.set_string("Label", "barcode_type", barcode::TYPES[self.barcode_type].0);
        k.set_string("Label", "barcode_text", CAPTIONS[self.barcode_text]);
        k.set_string("Label", "barcode_size", SIZES[self.barcode_size].0);
        k.set_boolean("Label", "barcode_right", self.barcode_right);
        k.set_string("Label", "qr", &self.qr);
        k.set_boolean("Label", "qr_right", self.qr_right);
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
        // Absent in labels saved before they existed.
        let mut barcode: String = k.string("Label", "barcode").map(Into::into).unwrap_or_default();
        let mut qr: String = k.string("Label", "qr").map(Into::into).unwrap_or_default();
        let kind = k.string("Label", "barcode_type").map(String::from).unwrap_or("0".into());
        // Older labels had the position in a list of four, in which the second was a QR code.
        let kind = match kind.as_str() {
            "0" => "Code 128 (auto)",
            "1" => {
                qr = std::mem::take(&mut barcode);
                "Code 128 (auto)"
            }
            "2" => "EAN-13",
            "3" => "UPC-A",
            name => name,
        };
        let barcode_type = barcode::TYPES.iter().position(|t| t.0 == kind).ok_or("Unknown barcode type")?;
        Ok(Label {
            text: k.string("Label", "text").map_err(text)?.into(),
            font: k.string("Label", "font").map_err(text)?.into(),
            size: k.double("Label", "size").map_err(text)?.clamp(4.0, 60.0),
            bold: k.boolean("Label", "bold").map_err(text)?,
            italic: k.boolean("Label", "italic").map_err(text)?,
            underline: k.boolean("Label", "underline").map_err(text)?,
            align: index("align", ALIGNS.len())?,
            // Absent in labels saved before vertical labels existed.
            vertical: k.boolean("Label", "vertical").unwrap_or(false),
            border: match k.string("Label", "border_style") {
                Ok(name) => BORDERS.iter().position(|b| b.name == name).ok_or("Unknown border")?,
                Err(_) => OLD_BORDERS[index("border", OLD_BORDERS.len())?],
            },
            tape: TAPES.iter().position(|t| t.name == tape).ok_or("Unknown tape width")?,
            color: index("color", COLORS.len())?,
            length_cm: k.double("Label", "length_cm").ok(),
            picture: match k.string("Label", "picture") {
                Ok(p) => Some(load_picture(Path::new(p.as_str()))?),
                Err(_) => None,
            },
            barcode,
            barcode_type,
            // Older labels only had true, for below, and false.
            barcode_text: match k.string("Label", "barcode_text").as_deref() {
                Ok("true") | Err(_) => BELOW,
                Ok("false") => 0,
                Ok(name) => CAPTIONS.iter().position(|c| *c == name).ok_or("Unknown barcode text position")?,
            },
            barcode_size: match k.string("Label", "barcode_size") {
                Ok(name) => SIZES.iter().position(|s| s.0 == name).ok_or("Unknown barcode size")?,
                Err(_) => 0,
            },
            barcode_right: k.boolean("Label", "barcode_right").unwrap_or(false),
            qr,
            qr_right: k.boolean("Label", "qr_right").unwrap_or(false),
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
            assert_eq!(Bars::Widths(bars), barcode::encode(barcode::TYPES[0].1, "Ab-12").unwrap().0);
        }
        coded.length_cm = Some(3.0);
        let error = coded.render().err().expect("a barcode is never cut off").to_string();
        let suggested = error.split(' ').find_map(|word| word.parse().ok());
        assert!(suggested.is_some());
        coded.length_cm = suggested;
        assert!(coded.render().is_ok());

        // A QR code is drawn module for module, centred, at the largest size that fits.
        let text = "https://example.com";
        let mut coded = Label { qr: text.into(), ..Default::default() };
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
        label.qr = "Zoë".into();

        let path = std::env::temp_dir().join(format!("labelmanager-test-{}.label", std::process::id()));
        label.text = "Tést\nline 2; \\n ".into();
        label.save(&path).unwrap();
        let loaded = Label::load(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(loaded.qr, "Zoë");
        assert_eq!((loaded.text, loaded.length_cm, loaded.tape), (label.text, Some(8.5), 2));
    }

    #[test]
    fn superscript_and_subscript() {
        let (plain, parts) = scripts("m^{2} H_{2}O ^{open");
        assert_eq!(plain, "m2 H2O ^{open");
        assert_eq!(parts, [(1..2, true), (4..5, false)]);

        // The lowest and highest dots move the right way.
        let ink = |text: &str| {
            let r = Label { text: text.into(), tape: 4, ..Default::default() }.render().unwrap();
            let rows: Vec<usize> = (0..r.height).filter(|&y| (0..r.width).any(|x| r.ink(x, y))).collect();
            (rows[0], rows[rows.len() - 1])
        };
        assert!(ink("x^{2}").0 < ink("x").0 && ink("x_{2}").1 > ink("x").1);
    }

    #[test]
    fn vertical_stacks_letters() {
        let (plain, mut parts) = scripts("a e\u{301}^{23}");
        assert_eq!(stack(&plain, &mut parts), "a\n\ne\u{301}\n2\n3");
        assert_eq!(parts, [(7..10, true)]);

        let mut label = Label { text: "L".into(), vertical: true, ..Default::default() };
        let one = label.render().unwrap();
        // The foot of the L is at the right, and its stem at the bottom edge of the tape.
        let columns: Vec<usize> =
            (0..one.width).map(|x| (0..one.height).filter(|&y| one.ink(x, y)).count()).collect();
        let foot = columns.iter().rposition(|&n| n > 0).unwrap();
        assert!(columns[foot] > 2 * columns[foot - 10]);
        label.text = "LLL".into();
        assert!(label.render().unwrap().width > 2 * one.width);
        // It shrinks to a fixed length, too.
        label.text = "A long vertical label".into();
        label.length_cm = Some(8.5);
        let fixed = label.render().unwrap();
        assert!((0..56).all(|y| !fixed.ink(fixed.width - 1, y)));
    }

    #[test]
    fn borders() {
        let path = std::env::temp_dir().join(format!("labelmanager-border-{}.label", std::process::id()));
        for (border, style) in BORDERS.iter().enumerate() {
            let label = Label { text: "x".into(), border, ..Default::default() };
            let raster = label.render().unwrap();
            let edge = (0..raster.width).filter(|&x| raster.ink(x, 0)).count();
            assert_eq!(edge > 0, border > 0);
            assert_eq!(edge < raster.width, border == 0 || style.dash.0 > 0.0 || style.radius > 0.0);
            label.save(&path).unwrap();
            assert_eq!(Label::load(&path).unwrap().border, border);
        }
        // Files from before borders had names.
        let file = std::fs::read_to_string(&path).unwrap().replace("border_style=Rounded", "border=3");
        std::fs::write(&path, file).unwrap();
        assert_eq!(BORDERS[Label::load(&path).unwrap().border].name, "Rounded");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn barcode_text_position() {
        let path = std::env::temp_dir().join(format!("labelmanager-caption-{}.label", std::process::id()));
        // The first bar of a barcode is two modules wide and as high as the bars.
        let bar = |barcode_text| {
            let r = Label { barcode: "Ab-12".into(), barcode_text, ..Default::default() }.render().unwrap();
            let x = QUIET * 2;
            let rows: Vec<usize> = (0..r.height).filter(|&y| r.ink(x, y)).collect();
            (rows[0], rows[rows.len() - 1])
        };
        assert_eq!(bar(0), (0, 55));
        let (above, below) = (bar(ABOVE), bar(BELOW));
        assert!(above.0 > 10 && above.1 == 55 && below.0 == 0 && below.1 < 45);

        for barcode_text in 0..CAPTIONS.len() {
            Label { barcode_text, ..Default::default() }.save(&path).unwrap();
            assert_eq!(Label::load(&path).unwrap().barcode_text, barcode_text);
        }
        let file = std::fs::read_to_string(&path).unwrap();
        for (old, new) in [("true", BELOW), ("false", 0)] {
            std::fs::write(&path, file.replace("barcode_text=Below", &format!("barcode_text={old}"))).unwrap();
            assert_eq!(Label::load(&path).unwrap().barcode_text, new);
        }
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn barcode_and_qr_code_sides() {
        let both = |barcode_right, qr_right, barcode_size| Label {
            text: "x".into(),
            barcode: "12".into(),
            barcode_right,
            barcode_size,
            qr: "12".into(),
            qr_right,
            ..Default::default()
        };
        let widths: Vec<usize> = [(false, false), (false, true), (true, false), (true, true)]
            .map(|(b, q)| both(b, q, 0).render().unwrap().width)
            .to_vec();
        assert!(widths.iter().all(|w| *w == widths[0]), "the order does not change the length");
        // The first ink is that of the barcode, the QR code or the text.
        let first = |label: Label| {
            let r = label.render().unwrap();
            (0..r.width).find(|&x| (0..r.height).any(|y| r.ink(x, y))).unwrap()
        };
        assert_eq!(first(both(false, true, 0)), 11 * 2);
        assert_eq!(first(both(false, true, 2)), 11 * 4);
        assert_eq!(first(both(true, false, 0)), 4 * 2);
        assert!(first(both(true, true, 0)) < 8);
    }

    #[test]
    fn every_barcode_type_is_drawn_and_saved() {
        let path = std::env::temp_dir().join(format!("labelmanager-types-{}.label", std::process::id()));
        for (barcode_type, (name, kind)) in barcode::TYPES.iter().enumerate() {
            let text = match kind {
                Kind::Gs1_128 => "(10)AB",
                Kind::Ean8 => "9638507",
                Kind::Ean13 => "400638133393",
                Kind::UpcA => "03600029145",
                Kind::UpcE => "123456",
                Kind::Itf14 => "1540014128876",
                Kind::Postnet => "55555",
                _ => "1234",
            };
            let label = Label { barcode: text.into(), barcode_type, barcode_size: 1, barcode_right: true, ..Default::default() };
            assert!(label.render().unwrap().dots.contains(&true), "{name}");
            label.save(&path).unwrap();
            let loaded = Label::load(&path).unwrap();
            assert_eq!((loaded.barcode_type, loaded.barcode_size, loaded.barcode_right), (barcode_type, 1, true));
        }
        // Labels from before QR codes were separate.
        let file = std::fs::read_to_string(&path).unwrap().replace("\nqr=", "\nold=");
        std::fs::write(&path, file.replace("barcode_type=POSTNET", "barcode_type=1")).unwrap();
        let old = Label::load(&path).unwrap();
        assert_eq!((old.qr.as_str(), old.barcode.as_str()), ("55555", ""));
        std::fs::write(&path, file.replace("barcode_type=POSTNET", "barcode_type=2")).unwrap();
        assert_eq!(barcode::TYPES[Label::load(&path).unwrap().barcode_type].1, Kind::Ean13);
        std::fs::remove_file(&path).unwrap();

        let postnet = barcode::TYPES.len() - 1;
        let narrow = Label { barcode: "55555".into(), barcode_type: postnet, tape: 0, ..Default::default() };
        assert!(narrow.render().is_err());
        assert!(Label { barcode_text: 0, ..narrow }.render().is_ok());
    }
}

mod barcode;
mod history;
mod label;
mod printer;
mod settings;

use gdk_pixbuf::Pixbuf;
use pango::prelude::*;
use history::History;
use label::{BORDERS, Barcode, CAPTIONS, COLORS, Content, DPI, Item, Label, MARGIN, Raster, SIZES, TAPES};
use slint::{CloseRequestResponse, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

slint::include_modules!();

/// What to do once the current label has been saved or discarded.
#[derive(Clone, Copy)]
enum Next {
    New,
    Open,
    Quit,
}

/// Everything that is saved with a label, to undo to.
type Step = (LabelState, Vec<Item>);

struct App {
    ui: MainWindow,
    fonts: Rc<VecModel<SharedString>>,
    /// The label as it is on disk, to know whether there are unsaved changes.
    saved: RefCell<Step>,
    path: RefCell<Option<PathBuf>>,
    /// Those left of the text come first.
    items: RefCell<Vec<Item>>,
    /// The item that is open in a window. Until that is closed, its changes are not in the history.
    editing: Cell<Option<usize>>,
    history: RefCell<History<Step>>,
    next: Cell<Next>,
    /// The dots shown in the preview, and their colour.
    preview: RefCell<Option<(Raster, u32)>>,
}

fn names(names: impl Iterator<Item = &'static str>) -> ModelRc<SharedString> {
    ModelRc::new(names.map(SharedString::from).collect::<VecModel<_>>())
}

/// Draws the dots of the raster in the ink colour, each `zoom` pixels wide, on a transparent background.
fn to_image(raster: &Raster, ink: u32, zoom: usize) -> slint::Image {
    // Graphics cards commonly refuse pictures wider than 16384 pixels.
    let zoom = zoom.clamp(1, (16384 / raster.width).max(1));
    let [_, r, g, b] = ink.to_be_bytes();
    let width = raster.width * zoom;
    let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(width as u32, (raster.height * zoom) as u32);
    for (i, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let dot = raster.ink(i % width / zoom, i / width / zoom);
        *pixel = Rgba8Pixel { r, g, b, a: if dot { 255 } else { 0 } };
    }
    slint::Image::from_rgba8(pixels)
}

impl App {
    fn label(&self) -> Label {
        let state = self.ui.get_label();
        Label {
            text: state.text.into(),
            font: self.fonts.row_data(state.font as usize).unwrap_or("Sans".into()).into(),
            size: state.size as f64,
            bold: state.bold,
            italic: state.italic,
            underline: state.underline,
            align: state.align as usize,
            vertical: state.vertical,
            border: state.border as usize,
            tape: state.tape as usize,
            color: state.color as usize,
            length_cm: state.fixed.then_some(state.length_mm as f64 / 10.0),
            items: self.items.borrow().clone(),
        }
    }

    fn show(&self, label: Label, path: Option<PathBuf>) {
        let font = self.fonts.iter().position(|f| f == label.font).unwrap_or_else(|| {
            // Keep the name of a font that is not installed here, so that saving does not lose it.
            self.fonts.push(label.font.as_str().into());
            self.fonts.row_count() - 1
        });
        let state = LabelState {
            text: label.text.into(),
            font: font as i32,
            size: label.size.round() as i32,
            bold: label.bold,
            italic: label.italic,
            underline: label.underline,
            align: label.align as i32,
            vertical: label.vertical,
            border: label.border as i32,
            tape: label.tape as i32,
            color: label.color as i32,
            fixed: label.length_cm.is_some(),
            length_mm: label.length_cm.map_or(85, |cm| (cm * 10.0).round().clamp(30.0, 1400.0) as i32),
        };
        let step = (state.clone(), label.items.clone());
        self.history.replace(History::new(step.clone()));
        self.items.replace(label.items);
        self.path.replace(path);
        self.saved.replace(step);
        self.ui.set_label(state);
        self.edited();
        self.ui.invoke_focus_text();
    }

    fn say(&self, message: &str, is_error: bool) {
        self.ui.set_status(message.into());
        self.ui.set_status_is_error(is_error);
    }

    fn edited(&self) {
        self.say("", false);
        self.update_title();
        self.record();
        let label = self.label();
        self.list_items(&label);
        self.ui.set_empty(label.is_empty());
        let raster = match label.render() {
            Ok(raster) => raster,
            Err(e) => return self.ui.set_problem(e.to_string().into()),
        };
        self.ui.set_problem("".into());

        let length = (raster.width + 2 * MARGIN) as f64;
        let [_, r, g, b] = COLORS[label.color].1.to_be_bytes();
        self.ui.set_tape_color(slint::Color::from_rgb_u8(r, g, b));
        self.ui.set_printed_width(raster.width as f32);
        self.ui.set_printed_height(raster.height as f32);
        self.preview.replace(Some((raster, COLORS[label.color].2)));
        self.ui.set_revision(self.ui.get_revision().wrapping_add(1));
        self.ui.set_label_dots(length as f32);
        self.ui.set_tape_dots((TAPES[label.tape].mm / 25.4 * DPI) as f32);
        self.ui.set_dimensions(format!("{:.0} × {} mm", length / DPI * 25.4, TAPES[label.tape].mm).into());
    }

    fn step(&self) -> Step {
        (self.ui.get_label(), self.items.borrow().clone())
    }

    fn record(&self) {
        if self.editing.get().is_some() {
            return;
        }
        let step = self.step();
        let mut history = self.history.borrow_mut();
        let before = history.current();
        if step != *before {
            let typing = step.1 == before.1 && LabelState { text: before.0.text.clone(), ..step.0.clone() } == before.0;
            history.record(step, typing);
        }
        self.ui.set_can_undo(history.can_undo());
        self.ui.set_can_redo(history.can_redo());
    }

    fn restore(&self, step: fn(&mut History<Step>) -> Option<Step>) {
        let step = step(&mut self.history.borrow_mut());
        if let Some((state, items)) = step {
            self.items.replace(items);
            let text = state.text.clone();
            let text_changed = text != self.ui.get_label().text;
            self.ui.set_label(state);
            self.edited();
            if text_changed {
                self.ui.invoke_select_text(text.len() as i32, text.len() as i32);
            }
        }
    }

    /// Shows the items in the list where they can be changed.
    fn list_items(&self, label: &Label) {
        let last = label.items.len().saturating_sub(1);
        let rows = label.items.iter().enumerate().map(|(i, item)| {
            let (kind, name) = match &item.content {
                Content::Barcode(barcode) => ("Barcode", barcode.data.clone()),
                Content::Qr(text) => ("QR code", text.clone()),
                Content::Picture(path, _) => {
                    ("Picture", path.file_name().unwrap_or_default().to_string_lossy().into_owned())
                }
            };
            let side = match (label.vertical, item.right) {
                (false, false) => "left",
                (false, true) => "right",
                (true, false) => "above",
                (true, true) => "below",
            };
            ItemRow {
                name: name.into(),
                detail: format!("{kind}, {side}").into(),
                can_go_up: i > 0 || item.right,
                can_go_down: i < last || !item.right,
            }
        });
        self.ui.set_items(ModelRc::new(rows.collect::<VecModel<_>>()));
    }

    /// Opens the window of an item.
    fn edit_item(&self, index: usize) {
        let Some(item) = self.items.borrow().get(index).cloned() else { return };
        let mut state = ItemState { side: item.right as i32, ..Default::default() };
        let window = match item.content {
            Content::Barcode(barcode) => {
                state.contents = barcode.data.into();
                state.r#type = barcode.kind as i32;
                state.text = barcode.caption as i32;
                state.size = barcode.size as i32;
                ItemWindow::Barcode
            }
            Content::Qr(text) => {
                state.contents = text.into();
                ItemWindow::Qr
            }
            Content::Picture(path, _) => {
                state.contents = path.to_string_lossy().as_ref().into();
                ItemWindow::Picture
            }
        };
        self.editing.set(Some(index));
        self.ui.set_item(state);
        self.ui.set_item_window(window);
    }

    /// Adds an item left of the text and opens its window. It is dropped again when it stays empty.
    fn add_item(&self, content: Content) {
        self.items.borrow_mut().push(Item { right: false, content });
        self.edit_item(self.items.borrow().len() - 1);
    }

    /// Takes over what was changed in the window of an item.
    fn item_changed(&self) {
        let Some(index) = self.editing.get() else { return };
        let state = self.ui.get_item();
        {
            let item = &mut self.items.borrow_mut()[index];
            item.right = state.side == 1;
            match &mut item.content {
                Content::Barcode(barcode) => {
                    *barcode = Barcode {
                        data: state.contents.into(),
                        kind: state.r#type as usize,
                        caption: state.text as usize,
                        size: state.size as usize,
                    }
                }
                Content::Qr(text) => *text = state.contents.into(),
                Content::Picture(..) => {}
            }
        }
        self.edited();
    }

    fn close_item(&self, keep: bool) {
        if keep {
            self.item_changed();
            self.items.borrow_mut().retain(|item| !item.content.is_empty());
        } else {
            self.items.replace(self.history.borrow().current().1.clone());
        }
        self.editing.set(None);
        self.ui.set_item_window(ItemWindow::None);
        self.sort_items();
        self.ui.invoke_focus_text();
    }

    fn sort_items(&self) {
        self.items.borrow_mut().sort_by_key(|item| item.right);
        self.edited();
    }

    /// Swaps an item with the one before or after it. The first and last on a side move to the other side of the text.
    fn move_item(&self, index: usize, down: bool) {
        {
            let mut items = self.items.borrow_mut();
            let right = items[index].right;
            let other = if down { index + 1 } else { index.wrapping_sub(1) };
            if items.get(other).is_some_and(|item| item.right == right) {
                items.swap(index, other);
            } else {
                items[index].right = down;
            }
        }
        self.edited();
    }

    fn remove_item(&self, index: usize) {
        self.items.borrow_mut().remove(index);
        self.edited();
    }

    fn draw_preview(&self, zoom: usize) -> slint::Image {
        let preview = self.preview.borrow();
        let Some((raster, ink)) = &*preview else { return Default::default() };
        to_image(raster, *ink, zoom)
    }

    fn update_title(&self) {
        let path = self.path.borrow();
        let name = path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy());
        self.ui.set_file_name(name.as_ref().into());
        self.ui.set_dirty(self.step() != *self.saved.borrow());
    }

    fn dialog(&self, title: &str) -> rfd::AsyncFileDialog {
        rfd::AsyncFileDialog::new().set_title(title).set_parent(&self.ui.window().window_handle())
    }

    /// Asks to save first when there are unsaved changes.
    async fn leave(&self, next: Next) {
        self.next.set(next);
        self.update_title();
        if self.ui.get_dirty() {
            self.ui.set_ask_save(true);
        } else {
            self.proceed().await;
        }
    }

    async fn save_answer(&self, answer: i32) {
        self.ui.set_ask_save(false);
        self.ui.invoke_focus_text();
        if answer == 1 || (answer == 2 && self.save(false).await) {
            self.proceed().await;
        }
    }

    async fn proceed(&self) {
        match self.next.get() {
            Next::New => self.show(Label::default(), None),
            Next::Open => self.open().await,
            Next::Quit => {
                let _ = self.ui.hide();
            }
        }
    }

    async fn open(&self) {
        let dialog = self.dialog("Open label").add_filter("Labels", &["label"]);
        if let Some(file) = dialog.pick_file().await {
            match Label::load(file.path()) {
                Ok(label) => self.show(label, Some(file.path().into())),
                Err(e) => self.say(&e, true),
            }
        }
    }

    async fn save(&self, ask_name: bool) -> bool {
        let known = self.path.borrow().clone();
        let path = match known {
            Some(path) if !ask_name => path,
            _ => match self.dialog("Save label").set_file_name("label.label").save_file().await {
                Some(file) => file.path().into(),
                None => return false,
            },
        };
        if let Err(e) = self.label().save(&path) {
            self.say(&format!("Could not save: {e}"), true);
            return false;
        }
        self.say(&format!("Saved {}", path.display()), false);
        self.path.replace(Some(path));
        self.saved.replace(self.step());
        self.update_title();
        true
    }

    /// Adds a picture, or replaces the one that is open in a window.
    async fn choose_picture(&self) {
        let extensions: Vec<_> = Pixbuf::formats().iter().flat_map(|f| f.extensions()).collect();
        let dialog = self.dialog("Choose picture").add_filter("Pictures", &extensions);
        let Some(file) = dialog.pick_file().await else { return };
        let (path, picture) = match label::load_picture(file.path()) {
            Ok(picture) => picture,
            Err(e) => return self.say(&e, true),
        };
        let name = path.to_string_lossy().as_ref().into();
        let content = Content::Picture(path, picture);
        if let Some(index) = self.editing.get() {
            self.items.borrow_mut()[index].content = content;
            self.ui.set_item(ItemState { contents: name, ..self.ui.get_item() });
            self.edited();
        } else {
            self.items.borrow_mut().push(Item { right: false, content });
            self.sort_items();
        }
    }

    fn print(&self, any_tape: bool) {
        let label = self.label();
        let raster = match label.render() {
            Ok(raster) => raster,
            Err(e) => return self.say(&e.to_string(), true),
        };
        let data = printer::encode(&raster, label.color, self.ui.get_copies() as usize);
        self.ui.set_printing(true);
        self.say("Printing…", false);
        let ui = self.ui.as_weak();
        std::thread::spawn(move || {
            let (error, loaded) = match printer::print(&data, &TAPES[label.tape], any_tape) {
                Ok(()) => Default::default(),
                Err(printer::Failure::WrongTape(size)) => ("Not printed: the tape size does not match.".into(), size),
                Err(printer::Failure::Other(error)) => (error, ""),
            };
            // Fails only when the window is already gone.
            let _ = ui.upgrade_in_event_loop(move |ui| {
                ui.invoke_printed(error.into());
                ui.set_wrong_tape(loaded.into());
            });
        });
    }

    fn printed(&self, error: &str) {
        self.ui.set_printing(false);
        self.say(if error.is_empty() { "Label sent to the printer." } else { error }, !error.is_empty());
    }

    fn save_settings(&self) {
        if let Err(e) = settings::save(&self.ui.get_settings(), &settings::path()) {
            self.say(&format!("Could not save the preferences: {e}"), true);
        }
    }

    /// The label text and the selected part of it, which is empty at the cursor when nothing is selected.
    fn selection(&self) -> (String, std::ops::Range<usize>) {
        let text = String::from(self.ui.get_label().text);
        let [a, b] = [self.ui.get_text_anchor(), self.ui.get_text_cursor()]
            .map(|at| text.floor_char_boundary(at.max(0) as usize));
        (text, a.min(b)..a.max(b))
    }

    fn set_text(&self, text: String, selected: std::ops::Range<usize>) {
        let mut state = self.ui.get_label();
        state.text = text.into();
        self.ui.set_label(state);
        self.ui.invoke_select_text(selected.start as i32, selected.end as i32);
    }

    fn insert_time(&self, format: fn(&Settings, &glib::DateTime) -> Result<String, glib::BoolError>) {
        if let Ok(time) = glib::DateTime::now_local().and_then(|now| format(&self.ui.get_settings(), &now)) {
            let (mut text, selected) = self.selection();
            let before = &text[..selected.start];
            let space = if before.is_empty() || before.ends_with(char::is_whitespace) { "" } else { " " };
            let new = format!("{space}{time}");
            let end = selected.start + new.len();
            text.replace_range(selected, &new);
            self.set_text(text, end..end);
        }
    }

    /// Marks the selected text as superscript (`^`) or subscript (`_`), or removes that mark.
    fn toggle_script(&self, mark: &str) {
        let (mut text, mut selected) = self.selection();
        let old = ["^", "_"].into_iter().find(|old| {
            text[..selected.start].ends_with(&format!("{old}{{")) && text[selected.end..].starts_with('}')
        });
        if old.is_some() {
            text.remove(selected.end);
            text.replace_range(selected.start - 2..selected.start, "");
            selected = selected.start - 2..selected.end - 2;
        }
        if old != Some(mark) {
            text.insert(selected.end, '}');
            text.insert_str(selected.start, &format!("{mark}{{"));
            selected = selected.start + 2..selected.end + 2;
        }
        self.set_text(text, selected);
    }
}

fn main() -> Result<(), slint::PlatformError> {
    // The "Same as system" date and month names follow the user's region.
    // SAFETY: no other threads are running yet.
    unsafe { libc::setlocale(libc::LC_TIME, c"".as_ptr()) };
    let ui = MainWindow::new()?;
    slint::set_xdg_app_id("be.neys.labelmanager")?;

    let mut fonts: Vec<SharedString> =
        pangocairo::FontMap::default().list_families().iter().map(|f| f.name().as_str().into()).collect();
    fonts.sort_by_key(|f| f.to_lowercase());
    fonts.dedup();
    let fonts = Rc::new(VecModel::from(fonts));
    ui.set_fonts(fonts.clone().into());
    ui.set_tapes(names(TAPES.iter().map(|t| t.name)));
    ui.set_colors(names(COLORS.iter().map(|c| c.0)));
    let borders = BORDERS.iter().map(|b| BorderChoice {
        name: b.name.into(),
        // Without a sample the name is still there to choose.
        sample: b.sample().map(|raster| to_image(&raster, 0, 1)).unwrap_or_default(),
    });
    ui.set_borders(ModelRc::new(borders.collect::<VecModel<_>>()));
    ui.set_captions(names(CAPTIONS.into_iter()));
    ui.set_barcode_types(names(barcode::TYPES.iter().map(|t| t.0)));
    ui.set_themes(names(settings::THEMES.into_iter()));
    ui.set_dates(names(settings::DATES.iter().map(|d| d.0)));
    ui.set_times(names(settings::TIMES.iter().map(|t| t.0)));
    ui.set_settings(settings::load(&settings::path()));
    ui.invoke_apply_theme();
    let postnet = barcode::TYPES.iter().position(|t| t.1 == barcode::Kind::Postnet);
    ui.set_postnet_type(postnet.expect("it is in the list") as i32);
    ui.set_barcode_sizes(names(SIZES.iter().map(|s| s.0)));

    let app = Rc::new(App {
        ui,
        fonts,
        saved: Default::default(),
        path: Default::default(),
        items: Default::default(),
        editing: Default::default(),
        history: RefCell::new(History::new(Default::default())),
        next: Cell::new(Next::New),
        preview: Default::default(),
    });

    macro_rules! on {
        ($event:ident, |$app:ident $(, $arg:ident)?| $body:expr) => {{
            let this = app.clone();
            app.ui.$event(move |$($arg)?| {
                let $app = this.clone();
                $body;
            });
        }};
        (async $event:ident, |$app:ident $(, $arg:ident)?| $body:expr) => {
            on!($event, |$app $(, $arg)?| slint::spawn_local(async move { $body; }).expect("the event loop is running"))
        };
    }
    let this = app.clone();
    app.ui.on_draw_preview(move |_, zoom| this.draw_preview(zoom.max(1) as usize));
    on!(on_edited, |app| app.edited());
    on!(on_print, |app, any_tape| app.print(any_tape));
    on!(on_printed, |app, error| app.printed(&error));
    on!(on_settings_changed, |app| app.save_settings());
    on!(on_insert_date, |app| app.insert_time(settings::date));
    on!(on_insert_time, |app| app.insert_time(settings::time));
    on!(on_superscript, |app| app.toggle_script("^"));
    on!(on_subscript, |app| app.toggle_script("_"));
    on!(on_add_barcode, |app| app.add_item(Content::Barcode(Barcode::default())));
    on!(on_add_qr, |app| app.add_item(Content::Qr(String::new())));
    on!(on_edit_item, |app, index| app.edit_item(index as usize));
    on!(on_item_up, |app, index| app.move_item(index as usize, false));
    on!(on_item_down, |app, index| app.move_item(index as usize, true));
    on!(on_remove_item, |app, index| app.remove_item(index as usize));
    on!(on_item_changed, |app| app.item_changed());
    on!(on_close_item, |app, keep| app.close_item(keep));
    on!(on_undo, |app| app.restore(History::undo));
    on!(on_redo, |app| app.restore(History::redo));
    on!(async on_exit, |app| app.leave(Next::Quit).await);
    on!(async on_new, |app| app.leave(Next::New).await);
    on!(async on_open, |app| app.leave(Next::Open).await);
    on!(async on_save, |app| app.save(false).await);
    on!(async on_save_as, |app| app.save(true).await);
    on!(async on_choose_picture, |app| app.choose_picture().await);
    on!(async on_save_answer, |app, answer| app.save_answer(answer).await);
    let this = app.clone();
    app.ui.window().on_close_requested(move || {
        if this.editing.get().is_some() {
            this.close_item(true);
        }
        this.update_title();
        if !this.ui.get_dirty() {
            return CloseRequestResponse::HideWindow;
        }
        this.next.set(Next::Quit);
        this.ui.set_show_preferences(false);
        this.ui.set_ask_save(true);
        CloseRequestResponse::KeepWindowShown
    });

    app.show(Label::default(), None);
    app.ui.run()
}

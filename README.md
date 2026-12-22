# LabelManager for Linux

Design and print labels on a DYMO LabelMANAGER PC (USB `0922:0011`), modelled on the Windows program DYMO shipped with it.

## Install

Needs Rust, Pango, GdkPixbuf, libusb and a desktop portal for the file windows (Arch: `sudo pacman -S --needed rust pango gdk-pixbuf2 libusb xdg-desktop-portal`, plus the portal for your desktop, such as `xdg-desktop-portal-gnome`).

Give your user access to the printer (once), then unplug it and plug it back in:

    sudo install -m644 70-dymo-labelmanager-pc.rules /etc/udev/rules.d/
    sudo udevadm control --reload

Run it with `cargo run --release`, or install it with a menu entry:

    cargo install --path . --root ~/.local
    install -Dm644 -t ~/.local/share/applications be.neys.labelmanager.desktop
    install -Dm644 ui/icon.svg ~/.local/share/icons/hicolor/scalable/apps/be.neys.labelmanager.svg
    gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor

The menu entry needs `~/.local/bin` in your session's `PATH`. On Wayland the window only has a name and icon once the menu entry is installed, also when you start it with `cargo run`.

## Use

Type the label text and set the font, tape width and length. The preview shows the exact dots that will be printed; the thin box is the printable area. Text that does not fit is made smaller. Every label has a 1 cm margin at both ends, because the tape has to travel from the print head to the cutter. Multiple copies are separated by a dashed cut line.

For superscript or subscript, select the characters and press **x²** or **x₂**. The text box then shows marks, as in `m^{2}` or `H_{2}O`, which you can also type yourself; the preview shows the result.

**Vertical** puts the letters below each other, for example for the spine of a binder. Hold the label with its left end up to read it.

**Edit → Zoom** only changes the preview; 100% is the size that fits.

**Tools** adds barcodes, QR codes and pictures, as many as you like, each left or right of the text (above or below it on a vertical label). They appear in the list **Added to the label**, where you can change, move and remove them. Barcodes and QR codes need dark ink on a light tape: scanners often cannot read white-on-black, white-on-clear or red ink.

A barcode can be small, medium or large; larger ones are longer but easier to scan. Its readable text can go above or below the bars, or be left out. The types:

- **Code 128** holds plain letters, digits and symbols (no accents). *Auto* makes the shortest code; A has only capitals, C only pairs of digits.
- **UCC/EAN-128** is for goods and shipping. Put the code of each part in brackets: `(01)09501101530003(10)ABC`.
- **Code 39** holds capitals, digits and `- . $ / + %`; the Mod 43 version adds a checksum.
- **Codabar** holds digits and `- $ : / . +`. It starts and ends with an A unless you type other letters from A to D.
- **Code 39 Library** and **Codabar Library** hold digits and add a checksum, counted from the left (L-R) or the right (R-L). Check which one your library uses.
- **Interleaved 2 of 5** holds an even number of digits.
- **EAN-13, EAN-8, UPC-A, UPC-E** and **ITF-14** are the codes on products and boxes. Leave out the last digit (the check digit) and it is added; if you type it yourself, it is verified.
- **POSTNET** is the old American postal code for 5, 9 or 11 digits. It has one size.

A **QR code** holds any text, such as a web address. The tape width limits how much: up to 32 plain characters on 9 and 12 mm tape and 154 on 19 and 24 mm, without a border. It does not fit on 6 mm tape.

**File → Preferences** sets the theme (automatic, light or dark) and how **Tools → Add date** and **Add time** write the date and time. They are kept in `~/.config/labelmanager/settings.ini`.

Labels are saved as `.label` files. DYMO's own `.dlm` files cannot be opened.

The printer protocol is documented at the top of `src/printer.rs`. The interface is in `ui/main.slint`.

## Licence

GPL-3.0-only, see `LICENSE`. The interface is made with [Slint](https://slint.dev), used under the same licence.

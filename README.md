# LabelManager for Linux

Design and print labels on a DYMO LabelMANAGER PC (USB `0922:0011`), modelled on the Windows program DYMO shipped with it.

## Install

Needs Rust, Pango, GdkPixbuf, libusb and a desktop portal for the file windows (Arch: `sudo pacman -S --needed rust pango gdk-pixbuf2 libusb xdg-desktop-portal`, plus the portal for your desktop, such as `xdg-desktop-portal-gnome`).

Give your user access to the printer (once), then unplug it and plug it back in:

    sudo install -m644 70-dymo-labelmanager-pc.rules /etc/udev/rules.d/
    sudo udevadm control --reload

Run it with `cargo run --release`, or install it with a menu entry:

    cargo install --path .
    install -Dm644 -t ~/.local/share/applications be.neys.labelmanager.desktop

The menu entry needs `~/.cargo/bin` in your session's `PATH`.

## Use

Type the label text and set the font, tape width and length. The preview shows the exact dots that will be printed; the thin box is the printable area. Text that does not fit is made smaller. Every label has a 1 cm margin at both ends, because the tape has to travel from the print head to the cutter. Multiple copies are separated by a dashed cut line.

For superscript or subscript, select the characters and press **x²** or **x₂**. The text box then shows marks, as in `m^{2}` or `H_{2}O`, which you can also type yourself; the preview shows the result.

**Vertical** puts the letters below each other, for example for the spine of a binder. Hold the label with its left end up to read it.

**Edit → Zoom** only changes the preview; 100% is the size that fits.

To add a barcode, choose **Tools → Barcode…**, pick its type and fill in the contents. **Tools → Picture…** adds a picture. Barcodes need dark ink on a light tape: scanners often cannot read white-on-black, white-on-clear or red ink.

- **Code 128** holds plain letters, digits and symbols (no accents).
- **EAN-13** and **UPC-A** are the codes on shop products. Type 12 digits for EAN-13 or 11 for UPC-A and the check digit is added; if you type it yourself, it is verified.
- **QR code** holds any text, such as a web address. The tape width limits how much: up to 32 plain characters on 9 and 12 mm tape and 154 on 19 and 24 mm, without a border. It does not fit on 6 mm tape.

**File → Preferences** sets the theme (automatic, light or dark) and how **Tools → Add date** and **Add time** write the date and time. They are kept in `~/.config/labelmanager/settings.ini`.

Labels are saved as `.label` files. DYMO's own `.dlm` files cannot be opened.

The printer protocol is documented at the top of `src/printer.rs`. The interface is in `ui/main.slint`.

## Licence

GPL-3.0-only, see `LICENSE`. The interface is made with [Slint](https://slint.dev), used under the same licence.

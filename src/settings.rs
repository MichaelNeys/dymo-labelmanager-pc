use crate::Settings;
use glib::{DateTime, KeyFile, KeyFileFlags};
use std::path::{Path, PathBuf};

// The position in these lists is stored in the settings file: only add at the end.
pub const THEMES: [&str; 3] = ["Automatic", "Light", "Dark"];

/// Name and format; the names are examples for 31 December 2026.
pub const DATES: [(&str, &str); 7] = [
    ("Same as system", "%x"),
    ("31/12/2026 (Europe)", "%d/%m/%Y"),
    ("31-12-2026 (Europe)", "%d-%m-%Y"),
    ("31.12.2026 (Europe)", "%d.%m.%Y"),
    ("12/31/2026 (US)", "%m/%d/%Y"),
    ("2026-12-31 (ISO)", "%Y-%m-%d"),
    ("31 December 2026", "%-d %B %Y"),
];

pub const TIMES: [(&str, &str); 4] = [
    ("14:30 (24-hour)", "%H:%M"),
    ("14:30:15 (24-hour, seconds)", "%H:%M:%S"),
    ("2:30 PM (12-hour)", "%-I:%M"),
    ("2:30:15 PM (12-hour, seconds)", "%-I:%M:%S"),
];

pub fn date(settings: &Settings, at: &DateTime) -> Result<String, glib::BoolError> {
    Ok(at.format(DATES[settings.date as usize].1)?.into())
}

pub fn time(settings: &Settings, at: &DateTime) -> Result<String, glib::BoolError> {
    let format = TIMES[settings.time as usize].1;
    let time = at.format(format)?;
    // Not %p: many languages, such as Dutch, have no text for it.
    let half = if !format.contains("%-I") { "" } else if at.hour() < 12 { " AM" } else { " PM" };
    Ok(format!("{time}{half}"))
}

pub fn path() -> PathBuf {
    glib::user_config_dir().join("labelmanager/settings.ini")
}

/// Anything missing or invalid gets its default.
pub fn load(path: &Path) -> Settings {
    let k = KeyFile::new();
    let _ = k.load_from_file(path, KeyFileFlags::NONE);
    let index = |key, len| k.integer("Settings", key).ok().filter(|i| (0..len as i32).contains(i)).unwrap_or(0);
    Settings {
        theme: index("theme", THEMES.len()),
        date: index("date", DATES.len()),
        time: index("time", TIMES.len()),
    }
}

pub fn save(settings: &Settings, path: &Path) -> Result<(), String> {
    let k = KeyFile::new();
    k.set_integer("Settings", "theme", settings.theme);
    k.set_integer("Settings", "date", settings.date);
    k.set_integer("Settings", "time", settings.time);
    std::fs::create_dir_all(path.parent().expect("the path has a folder")).map_err(|e| e.to_string())?;
    k.save_to_file(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_match_their_names() {
        let at = DateTime::from_local(2026, 12, 31, 14, 30, 15.0).unwrap();
        for (i, (name, _)) in DATES.iter().enumerate().skip(1) {
            let text = date(&Settings { date: i as i32, ..Default::default() }, &at).unwrap();
            assert!(name.starts_with(&text), "{text}");
        }
        for (i, (name, _)) in TIMES.iter().enumerate() {
            let text = time(&Settings { time: i as i32, ..Default::default() }, &at).unwrap();
            assert!(name.starts_with(&text), "{text}");
        }
        let at = DateTime::from_local(2026, 12, 31, 0, 5, 0.0).unwrap();
        assert_eq!(time(&Settings { time: 2, ..Default::default() }, &at).unwrap(), "12:05 AM");
    }

    #[test]
    fn settings_round_trip() {
        let dir = std::env::temp_dir().join(format!("labelmanager-settings-{}", std::process::id()));
        let path = dir.join("new/settings.ini");
        assert_eq!(load(&path), Settings::default());
        let settings = Settings { theme: 2, date: 4, time: 3 };
        save(&settings, &path).unwrap();
        assert_eq!(load(&path), settings);
        std::fs::write(&path, "[Settings]\ntheme=99\ndate=-1\ntime=1\n").unwrap();
        assert_eq!(load(&path), Settings { theme: 0, date: 0, time: 1 });
        std::fs::remove_dir_all(dir).unwrap();
    }
}

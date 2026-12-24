//! Shared logic for the Android and iOS shells.
//!
//! Both apps use the same `mithu://` documents as the desktop builds. Mini is
//! a system web view (`org.mithu.mini`). The Servo edition is a separate
//! install id (`org.mithu.servo`) so the two can sit side by side, and its
//! Android flavor links the real Servo engine. This crate itself does not
//! link Servo or a web view: the platform projects under `mobile/`
//! load the HTML this crate builds, and the shell state itself (tabs,
//! omnibox, menu, switcher) lives in [`browser`], painted by
//! `mithu_ui::mobile`. Signing an APK or IPA needs the Android SDK or Xcode,
//! which this tree does not run.

use std::fs;
use std::path::{Path, PathBuf};

use mithu_ui::pages::{self, Document, Prefs};

pub mod browser;

pub const MINI_APP_ID: &str = "org.mithu.mini";
pub const SERVO_APP_ID: &str = "org.mithu.servo";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Mini,
    Servo,
}

impl Edition {
    pub fn app_id(self) -> &'static str {
        match self {
            Edition::Mini => MINI_APP_ID,
            Edition::Servo => SERVO_APP_ID,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Edition::Mini => "Mithu Mini",
            Edition::Servo => "Mithu",
        }
    }
}

/// The first screen. Both editions open the shared new-tab document.
pub fn start_document(edition: Edition, prefs: &Prefs, version: &str) -> Document {
    pages::set_edition(edition.display_name());
    let mut document = pages::open("mithu://newtab", prefs, version).expect("new tab");
    document.title = edition.display_name().to_string();
    document
}

pub fn open(spec: &str, prefs: &Prefs, version: &str) -> Option<Document> {
    pages::open(spec, prefs, version)
}

/// The internal documents the asset bundle carries, as
/// `(spec, file name)`: the new-tab page plus every page the mobile
/// overflow menu opens, so the phone shells can serve them offline
/// from the same bundle.
const BUNDLE_PAGES: [(&str, &str); 5] = [
    ("mithu://newtab", "newtab.html"),
    ("mithu://history", "history.html"),
    ("mithu://downloads", "downloads.html"),
    ("mithu://bookmarks", "bookmarks.html"),
    ("mithu://settings", "settings.html"),
];

/// Write the bundle documents plus the logo, mark, and Roboto files
/// they reference.
///
/// The HTML is the same documents as the desktop pages, with file URLs
/// instead of base64. Callers pass a directory that becomes the Android
/// asset root or the iOS app bundle. The pages render with default
/// preferences and empty collections: on-device state wiring is the
/// shell's later work, the same caveat the new-tab page has always had.
pub fn install_assets(dir: &Path, edition: Edition, version: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir.join("fonts"))?;
    pages::use_file_assets(true);
    let document = start_document(edition, &Prefs::default(), version);
    let mut documents = vec![(BUNDLE_PAGES[0].1, document.html)];
    for (spec, name) in BUNDLE_PAGES.iter().skip(1) {
        let page = open(spec, &Prefs::default(), version).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("no page for {spec}"),
            )
        })?;
        documents.push((name, page.html));
    }
    pages::use_file_assets(false);
    for (name, html) in &documents {
        if html.contains("base64,") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("mobile page {name} still embeds assets"),
            ));
        }
        fs::write(dir.join(name), html)?;
    }
    let root = repo_root();
    fs::copy(
        root.join("assets/brand/png/logo-512.png"),
        dir.join("logo.png"),
    )?;
    fs::copy(
        root.join("assets/brand/png/mark-64.png"),
        dir.join("mark.png"),
    )?;
    for name in [
        "roboto-regular.woff2",
        "roboto-medium.woff2",
        "roboto-bold.woff2",
    ] {
        fs::copy(
            root.join("assets/fonts/roboto").join(name),
            dir.join("fonts").join(name),
        )?;
    }
    // Default-shortcut original icons, referenced as
    // `shortcuts/<name>.png` by the new-tab page in file-asset mode.
    fs::create_dir_all(dir.join("shortcuts"))?;
    for name in [
        "youtube", "github", "gmail", "drive", "spotify", "figma", "maps", "wikipedia",
    ] {
        fs::copy(
            root.join(format!("assets/shortcuts/{name}.png")),
            dir.join(format!("shortcuts/{name}.png")),
        )?;
    }
    Ok(())
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_ids_and_the_first_page() {
        assert_eq!(Edition::Mini.app_id(), "org.mithu.mini");
        assert_eq!(Edition::Servo.app_id(), "org.mithu.servo");
        let doc = start_document(Edition::Mini, &Prefs::default(), "0.1.5");
        assert_eq!(doc.url, "mithu://newtab");
        assert!(doc.html.contains("Mithu"));
        assert!(open("mithu://settings", &Prefs::default(), "0.1.5").is_some());
        // Every document the bundle promises must generate.
        for (spec, _) in BUNDLE_PAGES {
            assert!(open(spec, &Prefs::default(), "0.1.5").is_some(), "{spec}");
        }
        if let Ok(path) = std::env::var("MITHU_MOBILE_ASSET") {
            let dir = std::path::PathBuf::from(path);
            install_assets(&dir, Edition::Mini, "0.1.7").expect("assets");
            let html = std::fs::read_to_string(dir.join("newtab.html")).expect("html");
            assert!(html.contains("fonts/roboto-regular.woff2"));
            assert!(html.contains("mark.png"));
            assert!(!html.contains("base64,"));
            assert!(dir.join("logo.png").is_file());
            assert!(dir.join("fonts/roboto-bold.woff2").is_file());
            assert!(html.contains("shortcuts/youtube.png"));
            assert!(dir.join("shortcuts/youtube.png").is_file());
            for (_, name) in BUNDLE_PAGES {
                assert!(dir.join(name).is_file(), "{name}");
            }
        }
    }
}

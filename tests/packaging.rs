//! Packaging files that must agree with the code.

#[test]
fn the_apps_login_item_opens_the_window_in_the_background() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let plist = std::fs::read_to_string(root.join("packaging/macos/login-item.plist")).unwrap();
    let label = postvak_core::autostart::LOGIN_ITEM_LABEL;
    assert!(plist.contains(&format!("<string>{label}</string>")));
    let arguments: String = postvak_core::autostart::GUI_ARGS
        .iter()
        .map(|arg| format!("\n        <string>{arg}</string>"))
        .collect();
    assert!(plist.contains(&format!("<string>postvak</string>{arguments}")));
    let script = std::fs::read_to_string(root.join("packaging/macos/package.sh")).unwrap();
    assert!(script.contains(&format!("Contents/Library/LaunchAgents/{label}.plist")));
}

/// The icon uses blur and clip paths, which not every desktop's SVG renderer draws, so only PNGs ship.
#[test]
fn no_scalable_icon_is_shipped() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(!root.join("assets/hicolor/scalable").exists());
    let script = std::fs::read_to_string(root.join("packaging/icons.sh")).unwrap();
    assert!(!script.contains("scalable"));
}

/// A desktop can prefer an old scalable icon to the new PNGs. Linux only: BSD `install` has no `-D`.
#[cfg(target_os = "linux")]
#[test]
fn installing_removes_an_old_scalable_icon() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let prefix = tempfile::tempdir().unwrap();
    let icons = prefix.path().join("icons/hicolor");
    let old = icons.join("scalable/apps/io.github.postvak_app.postvak.svg");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::write(&old, "<svg/>").unwrap();
    let status = std::process::Command::new(root.join("packaging/linux/install.sh"))
        .arg("--prefix")
        .arg(prefix.path())
        .status()
        .unwrap();
    assert!(status.success());
    assert!(!old.exists());
    assert!(
        icons
            .join("48x48/apps/io.github.postvak_app.postvak.png")
            .exists()
    );
}

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use omnipad_core::store;
use omnipad_model::{ButtonMap, GyroMode, Profile, TriggerEffect, VirtualKind};

/// A fresh directory path under the system temp dir, removed on drop. Not created.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        TempDir(std::env::temp_dir().join(format!("omnipad-core-test-{}-{nanos}-{n}", std::process::id())))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn custom(name: &str) -> Profile {
    let mut p = Profile { name: name.into(), virtual_kind: Some(VirtualKind::DualSense), ..Profile::default() };
    p.left_stick.deadzone = 0.12;
    p.right_stick.invert_y = true;
    p.right_trigger.effect = Some(TriggerEffect { mode: 2, params: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10] });
    p.buttons = vec![ButtonMap { from: 0, to: 0b110 }];
    p.gyro.mode = GyroMode::RightStick;
    p.gyro.hold_button = Some(9);
    p.lightbar = Some([10, 20, 30]);
    p.games = vec!["game.exe".into()];
    p
}

#[test]
fn missing_dir_loads_default_without_creating_it() {
    let dir = TempDir::new();
    let (profiles, errors) = store::load_all(&dir.0);
    assert_eq!(profiles, vec![Profile::default()]);
    assert!(errors.is_empty());
    assert!(!dir.0.exists());
}

#[test]
fn empty_dir_loads_default_and_writes_nothing() {
    let dir = TempDir::new();
    fs::create_dir_all(&dir.0).unwrap();
    assert_eq!(store::load_all(&dir.0).0, vec![Profile::default()]);
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
}

#[test]
fn save_creates_dir_and_round_trips_sorted_by_name() {
    let dir = TempDir::new();
    let b = custom("Zelda");
    let a = custom("Apex: Legends / ranked");
    store::save(&dir.0, &b).unwrap();
    store::save(&dir.0, &a).unwrap();
    let (profiles, errors) = store::load_all(&dir.0);
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(profiles, vec![a, b]);
}

#[test]
fn save_overwrites_and_leaves_no_temp_file() {
    let dir = TempDir::new();
    let mut p = custom("Racing");
    store::save(&dir.0, &p).unwrap();
    p.left_stick.curve = 2.5;
    store::save(&dir.0, &p).unwrap();
    let names: Vec<_> = fs::read_dir(&dir.0).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, vec![std::ffi::OsString::from("Racing.toml")]);
    assert_eq!(store::load_all(&dir.0).0, vec![p]);
}

#[test]
fn bad_files_are_skipped_and_reported() {
    let dir = TempDir::new();
    store::save(&dir.0, &custom("Good")).unwrap();
    fs::write(dir.0.join("broken.toml"), "name = [not toml").unwrap();
    fs::write(dir.0.join("notes.txt"), "ignored").unwrap();
    let (profiles, errors) = store::load_all(&dir.0);
    assert_eq!(profiles, vec![custom("Good")]);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("broken.toml"), "{errors:?}");
}

#[test]
fn only_bad_files_still_yields_default() {
    let dir = TempDir::new();
    fs::create_dir_all(&dir.0).unwrap();
    fs::write(dir.0.join("broken.toml"), "virtual_kind = 7").unwrap();
    let (profiles, errors) = store::load_all(&dir.0);
    assert_eq!(profiles, vec![Profile::default()]);
    assert_eq!(errors.len(), 1);
}

#[test]
fn partial_file_fills_missing_fields_with_defaults() {
    let dir = TempDir::new();
    fs::create_dir_all(&dir.0).unwrap();
    fs::write(dir.0.join("min.toml"), "name = \"Minimal\"\n[left_stick]\ndeadzone = 0.3\n").unwrap();
    let (profiles, errors) = store::load_all(&dir.0);
    assert!(errors.is_empty(), "{errors:?}");
    let expected = Profile { name: "Minimal".into(), ..Profile::default() };
    assert_eq!(profiles[0].name, expected.name);
    assert_eq!(profiles[0].left_stick.deadzone, 0.3);
    assert_eq!(profiles[0].right_stick, expected.right_stick);
}

#[test]
fn delete_removes_profile_and_tolerates_missing() {
    let dir = TempDir::new();
    store::save(&dir.0, &custom("A")).unwrap();
    store::save(&dir.0, &custom("B<>?")).unwrap();
    store::delete(&dir.0, "B<>?").unwrap();
    assert_eq!(store::load_all(&dir.0).0, vec![custom("A")]);
    store::delete(&dir.0, "B<>?").unwrap();
    store::delete(&dir.0.join("nope"), "x").unwrap();
}

#[test]
fn hostile_names_stay_inside_dir() {
    let dir = TempDir::new();
    for name in ["../escape", "CON", "..", "a/b\\c:d"] {
        let path = store::file_path(&dir.0, name);
        assert_eq!(path.parent(), Some(dir.0.as_path()), "{name:?}");
        store::save(&dir.0, &custom(name)).unwrap();
    }
    assert!(!dir.0.parent().unwrap().join("escape.toml").exists());
    assert_eq!(store::load_all(&dir.0).0.len(), 4);
}

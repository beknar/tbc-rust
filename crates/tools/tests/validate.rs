use std::path::Path;
use std::process::Command;

#[test]
fn validates_fixture_and_reports_missing_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dungeon-chain.json");
    let valid = Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
        .arg(fixture)
        .output()
        .unwrap();
    assert!(valid.status.success());
    assert!(String::from_utf8_lossy(&valid.stdout).contains("2 entries"));

    let missing = Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
        .arg("nonexistent-chain.json")
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("cannot read"));
}

#[test]
fn validates_monster_fixture_and_rejects_bad_table() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/monster-tiers.json");
    let valid = Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
        .arg("--monsters")
        .arg(fixture)
        .output()
        .unwrap();
    assert!(valid.status.success());
    assert!(String::from_utf8_lossy(&valid.stdout).contains("1 entries"));

    let invalid = Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
        .arg("--monsters")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dungeon-chain.json"))
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid monster table"));
}

#[test]
fn validates_consumable_fixture_and_rejects_wrong_format() {
    let exe = env!("CARGO_BIN_EXE_tbc-tools");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/consumables.json");
    let valid = Command::new(exe)
        .arg("--items")
        .arg(fixture)
        .output()
        .unwrap();
    assert!(valid.status.success());
    assert!(String::from_utf8_lossy(&valid.stdout).contains("2 entries"));
    let wrong = Command::new(exe)
        .arg("--items")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/dungeon-chain.json"))
        .output()
        .unwrap();
    assert!(!wrong.status.success());
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("invalid consumable"));
}

#[test]
fn validates_consumable_tier_assignments() {
    let exe = env!("CARGO_BIN_EXE_tbc-tools");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let run = |tiers: &str| {
        Command::new(exe)
            .arg("--item-tiers")
            .arg(root.join("consumables.json"))
            .arg(root.join(tiers))
            .output()
            .unwrap()
    };
    let valid = run("consumable-tiers.json");
    assert!(valid.status.success());
    assert!(String::from_utf8_lossy(&valid.stdout).contains("2 consumables"));
    let invalid = run("dungeon-chain.json");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("tier"));
}

#[test]
fn validates_weapons_and_rejects_wrong_format() {
    let exe = env!("CARGO_BIN_EXE_tbc-tools");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let run = |file: &str| {
        Command::new(exe)
            .arg("--weapons")
            .arg(root.join(file))
            .output()
            .unwrap()
    };
    let valid = run("weapons.json");
    assert!(valid.status.success());
    assert!(String::from_utf8_lossy(&valid.stdout).contains("1 entries"));
    let invalid = run("dungeon-chain.json");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("invalid weapon"));
}

#[test]
fn section_command_is_repeatable_and_rejects_bad_input() {
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
            .args(["--section", "20261011", "13422", "-1", "0"])
            .output()
            .unwrap()
    };
    let first = run();
    assert!(first.status.success());
    assert_eq!(first.stdout, run().stdout);
    assert!(String::from_utf8_lossy(&first.stdout).contains("49 rooms"));
    let invalid = Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
        .args(["--section", "no", "13422", "-1", "0"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
}

#[test]
fn route_command_outputs_a_repeatable_route() {
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
            .args(["--route", "20261011", "13422", "0", "0"])
            .output()
            .unwrap()
    };
    let first = run();
    assert!(first.status.success());
    assert_eq!(first.stdout, run().stdout);
    let text = String::from_utf8(first.stdout).unwrap();
    assert!(text.starts_with("Prototype route: "));
    assert!(text.lines().last().unwrap().starts_with("0,"));
}

#[test]
fn scripted_encounter_completes_repeatably() {
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
            .args(["--encounter", "20261011", "13422"])
            .output()
            .unwrap()
    };
    let first = run();
    assert!(first.status.success());
    assert_eq!(first.stdout, run().stdout);
    assert!(String::from_utf8_lossy(&first.stdout).contains("Encounter won"));
}

#[test]
fn encounter_benchmark_runs_and_rejects_invalid_counts() {
    let run = |count: &str| {
        Command::new(env!("CARGO_BIN_EXE_tbc-tools"))
            .args(["--bench-encounter", "20261011", "13422", count])
            .output()
            .unwrap()
    };
    let valid = run("2");
    assert!(valid.status.success());
    let output = String::from_utf8(valid.stdout).unwrap();
    assert!(output.contains("start=20261011 session=13422 iterations=2"));
    assert!(output.contains("turns=15 health=84"));
    assert!(!run("0").status.success());
    assert!(!run("not-a-count").status.success());
}

#[test]
fn import_rejects_missing_arguments_and_missing_source() {
    let exe = env!("CARGO_BIN_EXE_tbc-tools");
    let missing_args = Command::new(exe).arg("--import-warrior").output().unwrap();
    assert!(!missing_args.status.success());
    let missing_source = Command::new(exe)
        .args(["--import-warrior", "nonexistent-warrior.glb", "assets"])
        .output()
        .unwrap();
    assert!(!missing_source.status.success());
    assert!(!missing_source.stderr.is_empty());
    let missing_directory = Command::new(exe)
        .args(["--import-owned-models", "nonexistent-models", "assets"])
        .output()
        .unwrap();
    assert!(!missing_directory.status.success());
    assert!(String::from_utf8_lossy(&missing_directory.stderr).contains("cannot read"));
    let missing_fonts = Command::new(exe)
        .args(["--import-fonts", "nonexistent-fonts", "assets"])
        .output()
        .unwrap();
    assert!(!missing_fonts.status.success());
    assert!(String::from_utf8_lossy(&missing_fonts.stderr).contains("cannot read"));
}

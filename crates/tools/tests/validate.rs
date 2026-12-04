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

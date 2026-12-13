//! B01 contract: what a backup zip carries for the account vault
//! (`commands/backups.rs`). An encrypted AccountData.json and its
//! AccountData.key go into the zip byte for byte, come back byte for byte, and
//! the restored pair still opens; the zip layout, the manifest and the IPC
//! command names stay. See docs/gpl-rewrite/specs/B01-accounts-crypto-login-backup.md,
//! section 12. Declared at the end of `commands/backups.rs` (pulled into
//! `lib.rs` with `include!`), so `super` is the crate root. Temp folders only.

#![allow(dead_code)]

use super::*;

include!("b01_source_scan.rs");
include!("../../data/__contract__/b01_fixtures.rs");

fn layout(dir: &B01Dir) -> BackupLayout {
    let data_dir = dir.path("data");
    std::fs::create_dir_all(&data_dir).unwrap();
    BackupLayout { versions_catalog: data_dir.join(VERSIONS_CATALOG_NAME), data_dir }
}

fn zip_entries(path: &std::path::Path) -> Vec<String> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut names: Vec<String> = (0..archive.len()).map(|i| archive.by_index(i).unwrap().name().to_string()).collect();
    names.sort();
    names
}

fn seed_vault(layout: &BackupLayout) -> (Vec<u8>, Vec<u8>) {
    let vault = b01_unhex(B01_VAULT_DEVICE_HEX);
    std::fs::write(layout.data_dir.join("AccountData.json"), &vault).unwrap();
    let key_path = layout.data_dir.join("AccountData.key");
    crate::data::vault_key::store_master_key(&key_path, &b01_fixture_master(), &crate::data::crypto::primary_device_hash()).unwrap();
    (vault, std::fs::read(key_path).unwrap())
}

#[test]
fn the_backups_live_in_a_backups_folder_and_are_named_by_date_and_label() {
    let dir = B01Dir::new("bk-names");
    let l = layout(&dir);
    assert_eq!(l.backups_dir(), l.data_dir.join("backups"));
    assert_eq!(BACKUPS_DIR_NAME, "backups");
    assert_eq!(BACKUP_MANIFEST_NAME, "backup-manifest.json");
    assert_eq!(BACKUP_FORMAT, "ram-backup-v1");
    let at = chrono::DateTime::parse_from_rfc3339("2026-11-16T10:20:30Z").unwrap().with_timezone(&chrono::Utc);
    assert_eq!(backup_file_name(at, None), "backup-20261116-102030.zip");
    assert_eq!(backup_file_name(at, Some("before move!")), "backup-20261116-102030-before-move.zip");
}



#[test]
fn the_restore_report_and_the_folder_info_keep_their_keys() {
    let report = RestoreReport {
        backup_id: "b".into(),
        safety_backup_id: Some("s".into()),
        restored: vec!["AccountData.json".into()],
        skipped: vec![],
        accounts_reloaded: false,
        requires_restart: true,
        restart_reasons: vec!["r".into()],
        account_restore: AccountRestorePreview::default(),
    };
    let json = serde_json::to_value(&report).unwrap();
    let mut keys: Vec<&str> = json.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    keys.sort();
    assert_eq!(keys, vec!["accounts", "accountsHeldBack", "accountsReloaded", "backupId", "requiresRestart", "restartReasons", "restored", "safetyBackupId", "skipped"]);
    let info = BackupsInfo { dir: "d".into(), portable: false, total_bytes: 1, count: 2 };
    assert_eq!(serde_json::to_value(&info).unwrap(), serde_json::json!({"dir": "d", "portable": false, "totalBytes": 1, "count": 2}));
    let file = BackupFileEntry { name: "AccountData.json".into(), size_bytes: 3 };
    assert_eq!(serde_json::to_value(&file).unwrap(), serde_json::json!({"name": "AccountData.json", "sizeBytes": 3}));
}

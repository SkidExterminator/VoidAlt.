
use super::{gate, init, now_unix, LicenseStatus};

fn with_gate(mut status: LicenseStatus) -> LicenseStatus {
    status.app_unlocked = gate::reevaluate(now_unix(), crate::launch_queue_busy());
    status.free_mode = gate::free_mode();
    status.preparing = gate::preparing();
    status
}

#[tauri::command]
pub fn license_status() -> LicenseStatus {
    let status = init().status(now_unix());
    with_gate(status)
}

#[tauri::command]
pub async fn license_activate(key: String) -> Result<LicenseStatus, String> {
    init().activate(&key).await.map(with_gate)
}

#[tauri::command]
pub async fn license_refresh() -> Result<LicenseStatus, String> {
    let result = init().refresh().await;
    if result.is_err() {
        gate::reevaluate(now_unix(), crate::launch_queue_busy());
    }
    result.map(with_gate)
}


//! Edição grátis: todo comando registrado roda.

pub fn preparing() -> bool {
    false
}

pub const UNINSTALL_SCREEN_COMMANDS: &[&str] =
    &["uninstall_overview", "uninstall_run", "uninstall_remove_program", "uninstall_close"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateMode {
    Locked,
    FreeOnly,
    Open,
}

#[cfg(test)]
pub fn set_test_gate(_unlocked: Option<bool>) {}

#[cfg(test)]
pub fn set_test_gate_mode(_mode: Option<GateMode>) {}

pub fn mode() -> GateMode {
    GateMode::Open
}

pub fn app_unlocked() -> bool {
    true
}

pub fn free_mode() -> bool {
    false
}

pub fn refusal(_command: &str, _mode: GateMode) -> Option<&'static str> {
    None
}

pub fn reevaluate(_now: i64, _launch_busy: bool) -> bool {
    true
}

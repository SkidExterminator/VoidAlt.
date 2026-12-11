// Configurações avançadas do Roblox (Settings › Optimization, PRO
// `advanced_client_settings`, RAM+ onda 5): as propriedades escalares do
// `UserGameSettings` em `GlobalBasicSettings_13.xml` que a pessoa pode fixar e
// o launch grava antes de abrir (vale na próxima abertura).
//
// Só uma lista permitida, com tipo e faixa de cada uma. Fora dela: o que o
// launch já escreve (FPS, volume, qualidade, janela — ver client_settings.rs),
// textos livres, vetores, o servidor web do profiler e os campos internos do
// arquivo. A escrita é a mesma dos outros ajustes (`replace_roblox_file`: grava
// ao lado e troca), nunca cria o arquivo do Roblox, e a devolução ao fechar
// (settings_restore.rs) conhece estes nomes.
//
// A lista mora nas duas builds porque a devolução precisa dela mesmo depois de
// a licença acabar; só aplicar no launch e ler pela tela é PRO
// (commands/advanced_client_settings.rs).

/// Tipo de uma configuração avançada, como o XML a escreve.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AdvancedKind {
    Bool,
    Int { min: i64, max: i64 },
    /// `<token>`: um número de uma lista (modo de câmera, de movimento...).
    Token { min: i64, max: i64 },
    Float { min: f64, max: f64 },
}

impl AdvancedKind {
}

/// Uma entrada da lista permitida.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedSetting {
    pub name: &'static str,
    #[serde(flatten)]
    pub kind: AdvancedKind,
}

const fn b(name: &'static str) -> AdvancedSetting {
    AdvancedSetting { name, kind: AdvancedKind::Bool }
}
const fn tok(name: &'static str, min: i64, max: i64) -> AdvancedSetting {
    AdvancedSetting { name, kind: AdvancedKind::Token { min, max } }
}
const fn int(name: &'static str, min: i64, max: i64) -> AdvancedSetting {
    AdvancedSetting { name, kind: AdvancedKind::Int { min, max } }
}
const fn float(name: &'static str, min: f64, max: f64) -> AdvancedSetting {
    AdvancedSetting { name, kind: AdvancedKind::Float { min, max } }
}

/// A lista permitida (nomes conferidos no `GlobalBasicSettings_13.xml` de um
/// cliente de 12/2026, que tem 76 propriedades no total).
pub const ADVANCED_CLIENT_SETTINGS: &[AdvancedSetting] = &[
    // Interface e informação na tela
    b("ChatVisible"),
    b("PlayerListVisible"),
    b("BadgeVisible"),
    b("PlayerNamesEnabled"),
    b("PerformanceStatsVisible"),
    b("OnScreenProfilerEnabled"),
    b("ReducedMotion"),
    b("ReadAloud"),
    b("UiNavigationKeyBindEnabled"),
    b("AllTutorialsDisabled"),
    int("UIScaleMultiplierHundredths", 0, 200),
    tok("PreferredTextSize", 1, 4),
    float("PreferredTransparency", 0.0, 1.0),
    tok("PeoplePageLayout", 0, 1),
    // Câmera e controles
    tok("CameraMode", 0, 1),
    b("CameraYInverted"),
    tok("ComputerCameraMovementMode", 0, 4),
    tok("ComputerMovementMode", 0, 2),
    tok("ControlMode", 0, 1),
    tok("TouchCameraMovementMode", 0, 4),
    tok("TouchMovementMode", 0, 4),
    float("MouseSensitivity", 0.0001, 4.0),
    float("GamepadCameraSensitivity", 0.0001, 4.0),
    float("HapticStrength", 0.0, 1.0),
    // Gráficos (fora a qualidade, que o launch já escreve)
    tok("GraphicsOptimizationMode", 0, 2),
    b("VignetteEnabled"),
    // Som e voz (fora o volume geral, que o launch já escreve)
    float("VoiceChatVolume", 0.0, 1.0),
    float("PartyVoiceVolume", 0.0, 1.0),
    // Chat
    b("ChatTranslationEnabled"),
    b("ChatTranslationToggleEnabled"),
    // VR
    b("VREnabled"),
    tok("VRComfortSetting", 0, 3),
    tok("VRSafetyBubbleMode", 0, 2),
    int("VRRotationIntensity", 1, 3),
    b("VRSmoothRotationEnabled"),
    b("VRThirdPersonFollowCamEnabled"),
    float("PlayerHeight", 2.0, 10.0),
];


/// Os nomes da lista (a devolução ao fechar os acompanha).
pub fn advanced_setting_names() -> impl Iterator<Item = &'static str> {
    ADVANCED_CLIENT_SETTINGS.iter().map(|s| s.name)
}








#[cfg(test)]
mod win_advanced_client_settings_tests {
    use super::*;

    /// Pasta temporária própria do teste, apagada no fim.
    struct TestDir(std::path::PathBuf);
    impl TestDir {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }









}

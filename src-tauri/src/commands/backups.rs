
/// Pasta dos backups, dentro da pasta de dados.
pub const BACKUPS_DIR_NAME: &str = "backups";
/// Manifesto gravado dentro de cada zip.
pub const BACKUP_MANIFEST_NAME: &str = "backup-manifest.json";
/// Versão do formato do backup (campo `format` do manifesto).
pub const BACKUP_FORMAT: &str = "ram-backup-v1";
/// Nome do catálogo de versões dentro do zip.
pub const VERSIONS_CATALOG_NAME: &str = "RAMVersions.json";
/// Quantos backups **automáticos** ficam guardados.
pub const MAX_AUTOMATIC_BACKUPS: usize = 10;
/// Limite do rótulo no nome do arquivo.
const MAX_LABEL_CHARS: usize = 40;

/// Onde cada arquivo do backup mora em disco. Separado de `get_runtime_data_dir`
/// (resolvida uma vez por processo com `OnceLock`) para os testes poderem usar
/// pastas temporárias.
#[derive(Debug, Clone)]
pub struct BackupLayout {
    pub data_dir: std::path::PathBuf,
    pub versions_catalog: std::path::PathBuf,
}

impl BackupLayout {
    pub fn backups_dir(&self) -> std::path::PathBuf {
        self.data_dir.join(BACKUPS_DIR_NAME)
    }
}

/// Um arquivo dentro do zip, como o manifesto o lista.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileEntry {
    pub name: String,
    pub size_bytes: u64,
}

/// O `backup-manifest.json` de dentro do zip (`format: "ram-backup-v1"`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub format: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    #[serde(default)]
    pub label: Option<String>,
    /// `true` só nos backups que o app cria sozinho (hoje, o de segurança antes
    /// de restaurar). É o que a retenção usa para decidir o que pode apagar.
    #[serde(default)]
    pub automatic: bool,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub files: Vec<BackupFileEntry>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub id: String,
    pub file_name: String,
    /// RFC3339 em UTC.
    pub created_at: String,
    pub label: Option<String>,
    pub size_bytes: u64,
    pub files: Vec<String>,
    /// `false` quando o zip não abre ou não tem um manifesto deste formato. O
    /// arquivo continua na lista — o usuário precisa ver que ele existe.
    pub valid: bool,
    pub automatic: bool,
    /// A versão do app que fez o backup ("v2.4.0"), quando o manifesto diz.
    pub app_version: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RestoreOutcome {
    pub restored: Vec<String>,
    pub skipped: Vec<String>,
    /// Entradas válidas que ficaram como estão em disco (contas que não abrem).
    pub held_back: Vec<String>,
}

/// O que a tela mostra depois de restaurar (e o payload de `backup-restored`).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreReport {
    pub backup_id: String,
    /// Backup automático do estado anterior, criado antes de qualquer escrita.
    pub safety_backup_id: Option<String>,
    pub restored: Vec<String>,
    /// Entradas do zip recusadas (nome fora da allowlist).
    pub skipped: Vec<String>,
    pub accounts_reloaded: bool,
    pub requires_restart: bool,
    pub restart_reasons: Vec<String>,
    /// O que aconteceu com as contas (`accounts`, `accountsHeldBack`).
    #[serde(flatten)]
    pub account_restore: AccountRestorePreview,
}

/// Pasta, modo portátil e tamanho total dos backups.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupsInfo {
    pub dir: String,
    pub portable: bool,
    pub total_bytes: u64,
    pub count: usize,
}

// ---- nomes -----------------------------------------------------------------------

/// Reduz o rótulo a algo seguro para nome de arquivo: letras/números (incluindo
/// unicode), `-` e `_`; qualquer outra coisa (barra, `..`, controles, `*?"<>|:`)
/// vira um único `-`. Devolve `None` quando não sobra nada.
pub fn sanitize_backup_label(label: &str) -> Option<String> {
    let mut out = String::new();
    let mut pending_sep = false;
    for ch in label.chars() {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            if pending_sep && !out.is_empty() {
                out.push('-');
            }
            pending_sep = false;
            out.push(ch);
            if out.chars().count() >= MAX_LABEL_CHARS {
                break;
            }
        } else {
            pending_sep = true;
        }
    }

    let trimmed = out.trim_matches('-').trim_matches('_');
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Rótulo como o usuário vê na lista: o texto que ele digitou, sem controles,
/// com espaços normalizados e do mesmo tamanho máximo do nome do arquivo. O
/// nome do arquivo continua usando a versão saneada — aqui é só exibição.
pub fn display_backup_label(label: &str) -> Option<String> {
    sanitize_backup_label(label)?;
    let cleaned: String = label
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let normalized = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    let capped: String = normalized.chars().take(MAX_LABEL_CHARS).collect();
    let trimmed = capped.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// `backup-AAAAMMDD-HHMMSS[-rótulo].zip`.
pub fn backup_file_name(now: chrono::DateTime<chrono::Utc>, label: Option<&str>) -> String {
    let stamp = now.format("%Y%m%d-%H%M%S");
    match label.and_then(sanitize_backup_label) {
        Some(label) => format!("backup-{}-{}.zip", stamp, label),
        None => format!("backup-{}.zip", stamp),
    }
}

/// Lê data e rótulo de volta do nome do arquivo — é o que salva a listagem
/// quando o zip está ilegível e o manifesto não pode ser aberto.
fn parse_backup_file_stem(stem: &str) -> Option<(chrono::DateTime<chrono::Utc>, Option<String>)> {
    let rest = stem.strip_prefix("backup-")?;
    // `get`, não `split_at`: um nome fora do padrão com acento logo no
    // começo não pode derrubar a listagem.
    let stamp = rest.get(..15)?;
    let tail = &rest[15..];
    let naive = chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S").ok()?;
    let label = tail
        .strip_prefix('-')
        .map(|l| l.to_string())
        .filter(|l| !l.is_empty());
    Some((naive.and_utc(), label))
}

/// Id do backup = nome do arquivo sem **um** `.zip` no fim.
fn backup_id_from_file_name(file_name: &str) -> String {
    file_name
        .strip_suffix(".zip")
        .unwrap_or(file_name)
        .to_string()
}

/// Id → caminho do zip, recusando qualquer coisa que não seja um nome simples
/// dentro da pasta de backups.
pub fn resolve_backup_path(dir: &std::path::Path, id: &str) -> Result<std::path::PathBuf, String> {
    let trimmed = id.trim();
    // Sem cortar por posição em bytes: num rótulo acentuado ("avançado") o
    // corte caía no meio de uma letra e o Rust entrava em pânico, fechando o app.
    let stem = match trimmed.len().checked_sub(4).and_then(|cut| trimmed.get(cut..).map(|ext| (cut, ext))) {
        Some((cut, ext)) if ext.eq_ignore_ascii_case(".zip") => &trimmed[..cut],
        _ => trimmed,
    };

    if stem.is_empty()
        || stem == "."
        || stem == ".."
        || stem.contains('/')
        || stem.contains('\\')
        || stem.contains(':')
        || stem.contains('\0')
    {
        return Err(format!("Invalid backup id: {id:?}"));
    }

    Ok(dir.join(format!("{stem}.zip")))
}

// ---- allowlist de extração ----------------------------------------------------------


// ---- criar ---------------------------------------------------------------------------







// ---- listar --------------------------------------------------------------------------

/// Manifesto do zip. Erro aqui = backup ilegível (aparece com `valid: false`).
pub fn read_manifest_from(path: &std::path::Path) -> Result<BackupManifest, String> {
    use std::io::Read;

    let file = std::fs::File::open(path).map_err(|e| format!("Failed to open backup: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid backup zip: {e}"))?;
    let mut raw = String::new();
    {
        let mut entry = archive
            .by_name(BACKUP_MANIFEST_NAME)
            .map_err(|_| format!("Missing {BACKUP_MANIFEST_NAME} in the backup"))?;
        entry
            .read_to_string(&mut raw)
            .map_err(|e| format!("Failed to read {BACKUP_MANIFEST_NAME}: {e}"))?;
    }

    let manifest: BackupManifest = serde_json::from_str(&raw)
        .map_err(|e| format!("Invalid {BACKUP_MANIFEST_NAME}: {e}"))?;
    if manifest.format != BACKUP_FORMAT {
        return Err(format!("Unsupported backup format: {}", manifest.format));
    }
    Ok(manifest)
}

fn read_backup_entry(path: &std::path::Path) -> Option<BackupEntry> {
    let file_name = path.file_name().and_then(|n| n.to_str())?.to_string();
    let stem = backup_id_from_file_name(&file_name);
    let size_bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    match read_manifest_from(path) {
        Ok(manifest) => Some(BackupEntry {
            id: stem,
            file_name,
            created_at: manifest.created_at.to_rfc3339(),
            label: manifest.label,
            size_bytes,
            files: manifest.files.into_iter().map(|f| f.name).collect(),
            valid: true,
            automatic: manifest.automatic,
            app_version: manifest.app_version,
        }),
        Err(_) => {
            // Sem manifesto: data e rótulo saem do nome; se nem isso der, a data
            // de modificação. O backup continua visível para o usuário decidir.
            let (created_at, label) = parse_backup_file_stem(&stem)
                .map(|(dt, label)| (dt.to_rfc3339(), label))
                .unwrap_or_else(|| {
                    let modified = std::fs::metadata(path)
                        .and_then(|m| m.modified())
                        .map(chrono::DateTime::<chrono::Utc>::from)
                        .unwrap_or_else(|_| chrono::Utc::now());
                    (modified.to_rfc3339(), None)
                });
            Some(BackupEntry {
                id: stem,
                file_name,
                created_at,
                label,
                size_bytes,
                files: Vec::new(),
                valid: false,
                // Não dá para afirmar que é automático → a retenção não encosta.
                automatic: false,
                app_version: None,
            })
        }
    }
}

/// Backups da pasta, mais recente primeiro.
pub fn list_backups_in(dir: &std::path::Path) -> Vec<BackupEntry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut entries: Vec<BackupEntry> = read
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.to_ascii_lowercase().ends_with(".zip"))
                    .unwrap_or(false)
        })
        .filter_map(|p| read_backup_entry(&p))
        .collect();

    entries.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then_with(|| b.id.cmp(&a.id))
    });
    entries
}

pub fn backups_usage_in(dir: &std::path::Path) -> (u64, usize) {
    let entries = list_backups_in(dir);
    (entries.iter().map(|e| e.size_bytes).sum(), entries.len())
}

pub fn delete_backup_in(dir: &std::path::Path, id: &str) -> Result<bool, String> {
    let path = resolve_backup_path(dir, id)?;
    if !path.is_file() {
        return Ok(false);
    }
    std::fs::remove_file(&path).map_err(|e| format!("Failed to delete backup: {e}"))?;
    Ok(true)
}


// ---- restaurar -------------------------------------------------------------------------


/// O vault e a chave dele: na restauração os dois andam juntos (ver
/// [`AccountRestorePlan`]).
pub const ACCOUNT_FILES: [&str; 2] = ["AccountData.json", "AccountData.key"];




fn same_entry(a: &str, b: &str) -> bool {
    a.replace('\\', "/") == b
}

fn read_zip_entry(zip_path: &std::path::Path, name: &str) -> Result<Option<Vec<u8>>, String> {
    use std::io::Read;
    let file =
        std::fs::File::open(zip_path).map_err(|e| format!("Failed to open backup: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("Invalid backup zip: {e}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| format!("Failed to read the backup: {e}"))?;
        if entry.is_dir() || !same_entry(entry.name(), name) {
            continue;
        }
        let mut bytes = Vec::new();
        entry
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Failed to read {name} from the backup: {e}"))?;
        return Ok(Some(bytes));
    }
    Ok(None)
}


/// O que a confirmação mostra antes de restaurar, e o relatório depois.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountRestorePreview {
    /// `Some` quando as contas do backup voltam (com as credenciais de agora).
    pub accounts: Option<data::accounts::AccountRestoreSummary>,
    /// O backup traz contas que este app não consegue abrir agora: elas não voltam.
    pub accounts_held_back: bool,
}





// Motivos de reinício: **códigos**, não frases (e2e da PRO, 21/11/2026: as
// frases em português apareciam na tela em inglês). O relatório leva
// `código` ou `código:detalhe`, e a tela ([BackupsTab]) traduz; código que a
// tela não conhece aparece como veio.
/// `reload:<arquivo>`: o store daquele arquivo só relê no startup.
pub const RESTART_RELOAD: &str = "reload";
/// O `AccountData.json` restaurado é cifrado: abre com a chave daquele backup.
pub const RESTART_ACCOUNTS_ENCRYPTED: &str = "accounts-encrypted";
/// Texto puro restaurado com senha nesta sessão.
pub const RESTART_ACCOUNTS_PLAIN_WITH_PASSWORD: &str = "accounts-plain-with-password";
/// `accounts-reload-failed:<erro>`: reler o texto puro restaurado falhou.
pub const RESTART_ACCOUNTS_RELOAD_FAILED: &str = "accounts-reload-failed";
/// `accounts-inspect-failed:<erro>`: não deu para ver se o restaurado é cifrado.
pub const RESTART_ACCOUNTS_INSPECT_FAILED: &str = "accounts-inspect-failed";
/// O `AccountData.key` voltou do backup.
pub const RESTART_VAULT_KEY_RESTORED: &str = "vault-key-restored";







// ---- contas dos backups em .txt (grátis) -------------------------------------------
//
// Criar e restaurar viraram PRO; quem já tinha backups não pode ficar com as
// próprias contas presas neles (pedido do dono, 21/11/2026). Este export lê
// **todos** os backups da pasta e escreve um `.txt` com um bloco por backup
// (cabeçalho `# Backup N: ...`) e, embaixo, as contas daquele backup como
// estão nele: `nome:senha:cookie`, uma por linha — a linha que o Import
// Accounts já lê (`parseImportLine` em `src/utils/cookies.ts`; as linhas que
// começam com `#` ele pula). Conta que está em vários backups aparece em cada
// bloco (decisão do dono: cada bloco é o conteúdo daquele backup).
//
// Só lê: nenhum backup, nenhuma senha guardada, nenhum arquivo da pasta de
// dados muda. Backup que não abre (senha de outra época, chave de outro PC,
// zip estragado) vira uma linha `#` dizendo por quê, e o resto sai.

/// Como cada backup saiu no `.txt` (a tela mostra o resumo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupTxtStatus {
    /// As contas do backup estão no arquivo.
    Exported,
    /// O backup não tem contas (zip sem `AccountData.json`, ou lista vazia).
    NoAccounts,
    /// O `AccountData.json` não abre com a senha nem com a chave deste app.
    Locked,
    /// O zip não deu para ler.
    Damaged,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupTxtEntry {
    pub file_name: String,
    pub label: Option<String>,
    pub created_at: String,
    pub status: BackupTxtStatus,
    /// Linhas de conta que o backup deu (0 fora de `Exported`).
    pub accounts: usize,
}

#[derive(Debug, Clone)]
pub struct BackupAccountsTxt {
    pub text: String,
    pub accounts: usize,
    pub backups: Vec<BackupTxtEntry>,
}

/// A resposta do comando: `path` é `None` quando nenhum backup deu conta
/// nenhuma (nada é gravado).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupAccountsExport {
    pub path: Option<String>,
    pub accounts: usize,
    pub backups: Vec<BackupTxtEntry>,
}

const TXT_NEWLINE: &str = "\r\n";

/// A linha de uma conta. Com cookie: `nome:senha:cookie` (senha vazia fica
/// `nome::cookie`, que o import lê como cookie sozinho). Sem cookie:
/// `nome:senha` — **sem** o `:` no fim, que o import poria dentro da senha.
/// Sem senha nem cookie, uma linha `#` (não há com que entrar).
pub fn backup_account_line(account: &data::accounts::Account) -> String {
    let name = account.username.trim();
    let password = account.password.as_str();
    let cookie = account.security_token.trim();
    if !cookie.is_empty() {
        format!("{name}:{password}:{cookie}")
    } else if !password.is_empty() && !name.is_empty() {
        format!("{name}:{password}")
    } else if name.is_empty() {
        format!("# UserID {}: no password or cookie saved", account.user_id)
    } else {
        format!("# {name}: no password or cookie saved")
    }
}

fn txt_backup_date(created_at: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(created_at)
        .map(|d| d.with_timezone(&chrono::Utc).format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_else(|_| created_at.to_string())
}

/// Lê as contas de **um** backup, sem gravar nada.
fn backup_accounts_of(
    store: &AccountStore,
    zip_path: &std::path::Path,
) -> Result<Vec<data::accounts::Account>, BackupTxtStatus> {
    let vault = match read_zip_entry(zip_path, ACCOUNT_FILES[0]) {
        Err(_) => return Err(BackupTxtStatus::Damaged),
        Ok(Some(bytes)) if !bytes.is_empty() => bytes,
        Ok(_) => return Err(BackupTxtStatus::NoAccounts),
    };
    let key = read_zip_entry(zip_path, ACCOUNT_FILES[1]).map_err(|_| BackupTxtStatus::Damaged)?;
    match store.open_backup_vault(&vault, key.as_deref()) {
        Some(opened) if opened.accounts.is_empty() => Err(BackupTxtStatus::NoAccounts),
        Some(opened) => Ok(opened.accounts),
        None => Err(BackupTxtStatus::Locked),
    }
}

/// O `.txt` com as contas de todos os backups de `dir` (mais recente primeiro,
/// a ordem da tela). Zip que nem o manifesto abre ainda é tentado: pode ter as
/// contas inteiras.
pub fn backup_accounts_txt_in(
    dir: &std::path::Path,
    store: &AccountStore,
    now: chrono::DateTime<chrono::Utc>,
) -> BackupAccountsTxt {
    let entries = list_backups_in(dir);
    let mut lines: Vec<String> = vec![
        format!(
            "# MultiAlt: accounts saved in your backups (exported {})",
            now.format("%Y-%m-%d %H:%M UTC")
        ),
        "# Anyone who has this file can log in to these accounts. Keep it private and delete it after importing.".into(),
        "# Each line is name:password:cookie. To bring the accounts back, paste the lines into Import Accounts; lines that start with # are skipped.".into(),
    ];
    let mut backups = Vec::with_capacity(entries.len());
    let mut total = 0usize;
    for (index, entry) in entries.iter().enumerate() {
        let date = txt_backup_date(&entry.created_at);
        let title = match entry.label.as_deref().filter(|l| !l.trim().is_empty()) {
            Some(label) => format!("{label} - {date} - {}", entry.file_name),
            None => format!("{date} - {}", entry.file_name),
        };
        lines.push(String::new());
        lines.push(format!("# Backup {}: {title}", index + 1));
        let (status, count) = match backup_accounts_of(store, &dir.join(&entry.file_name)) {
            Ok(accounts) => {
                let mut count = 0;
                for account in &accounts {
                    let line = backup_account_line(account);
                    if !line.starts_with('#') {
                        count += 1;
                    }
                    lines.push(line);
                }
                (BackupTxtStatus::Exported, count)
            }
            Err(status) => {
                let why = match status {
                    BackupTxtStatus::Locked => {
                        "# Could not be opened: it is locked with a password or key from another time or another PC."
                    }
                    BackupTxtStatus::Damaged => "# Could not be read: the file is damaged.",
                    _ => "# No accounts in this backup.",
                };
                lines.push(why.to_string());
                (status, 0)
            }
        };
        total += count;
        backups.push(BackupTxtEntry {
            file_name: entry.file_name.clone(),
            label: entry.label.clone(),
            created_at: entry.created_at.clone(),
            status,
            accounts: count,
        });
    }
    let mut text = lines.join(TXT_NEWLINE);
    text.push_str(TXT_NEWLINE);
    BackupAccountsTxt { text, accounts: total, backups }
}

/// Nome do `.txt`: o aviso vai no nome, para quem achar o arquivo na pasta.
fn backup_accounts_txt_file_name(now: chrono::DateTime<chrono::Local>) -> String {
    format!("MultiAlt-backup-accounts-unprotected-{}.txt", now.format("%Y%m%d-%H%M%S"))
}

// ---- comandos ----------------------------------------------------------------------------

fn runtime_backup_layout() -> BackupLayout {
    BackupLayout {
        data_dir: data::settings::get_runtime_data_dir(),
        versions_catalog: get_versions_catalog_path(),
    }
}


#[tauri::command]
fn list_backups() -> Result<Vec<BackupEntry>, String> {
    Ok(list_backups_in(&runtime_backup_layout().backups_dir()))
}

/// Build grátis: criar backup é PRO, e o código que monta o zip não vem nesta
/// build. O comando continua registrado e responde o mesmo `PRO_REQUIRED:backups`
/// de sempre, sem tocar em arquivo nenhum (a retenção também não roda).
#[tauri::command]
fn create_backup(label: Option<String>, app_version: Option<String>) -> Result<(), String> {
    let _ = (label, app_version);
    Err(crate::license::pro_required_error(crate::license::ProFeature::Backups))
}

/// Grátis nas duas builds (pedido do dono, 21/11/2026): o `.txt` com as contas
/// de todos os backups, para ninguém ficar com conta presa num backup que só a
/// PRO restaura. Com senha no app, só sai com ela. Grava em
/// `<pasta de dados>/exports/` e abre o Explorer no arquivo, como os outros
/// exports de conta: o app não tem diálogo de salvar, e mandar o texto para a
/// tela gravar poria todas as senhas e cookies no WebView (auditoria A-03).
#[tauri::command(async)]
fn export_backup_accounts_txt(
    state: tauri::State<'_, AccountStore>,
    password: Option<String>,
) -> Result<BackupAccountsExport, String> {
    data::accounts::confirm_app_password(&state, password.as_deref())?;
    let txt = backup_accounts_txt_in(&runtime_backup_layout().backups_dir(), &state, chrono::Utc::now());
    let path = if txt.accounts > 0 {
        Some(data::accounts::save_account_export(
            txt.text.as_bytes(),
            backup_accounts_txt_file_name(chrono::Local::now()),
        )?)
    } else {
        None
    };
    Ok(BackupAccountsExport { path, accounts: txt.accounts, backups: txt.backups })
}

#[tauri::command]
fn delete_backup(id: String) -> Result<bool, String> {
    delete_backup_in(&runtime_backup_layout().backups_dir(), &id)
}

#[tauri::command]
fn backups_info() -> Result<BackupsInfo, String> {
    let layout = runtime_backup_layout();
    let dir = layout.backups_dir();
    let (total_bytes, count) = backups_usage_in(&dir);
    Ok(BackupsInfo {
        dir: dir.to_string_lossy().into_owned(),
        portable: data::settings::exe_dir()
            .join(data::settings::PORTABLE_MARKER)
            .exists(),
        total_bytes,
        count,
    })
}

#[tauri::command]
fn open_backups_folder() -> Result<(), String> {
    let dir = runtime_backup_layout().backups_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create backups folder: {e}"))?;
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Could not open folder: {e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = dir;
        Err("Available on Windows only".into())
    }
}

/// Build grátis: restaurar é PRO, e o código que extrai o zip por cima dos
/// dados não vem nesta build. Nenhum backup é lido, criado nem apagado. Não
/// devolve o tipo do relatório de propósito: nem o molde do JSON dele entra no exe.
#[tauri::command]
fn restore_backup(id: String, app_version: Option<String>) -> Result<(), String> {
    let _ = (id, app_version);
    Err(crate::license::pro_required_error(crate::license::ProFeature::Backups))
}

/// Build grátis: restaurar é PRO, então a conta da confirmação também.
#[tauri::command]
fn preview_backup_restore(id: String) -> Result<(), String> {
    let _ = id;
    Err(crate::license::pro_required_error(crate::license::ProFeature::Backups))
}

#[cfg(test)]
mod backups_tests {
    use super::*;
    use std::io::Write;
    use std::path::Path;

    fn nanos() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    }

    /// Pasta de dados isolada por teste — nada aqui toca `get_runtime_data_dir`,
    /// que é resolvida uma vez por processo (`OnceLock`) e não pode ser trocada.
    fn temp_layout(name: &str) -> BackupLayout {
        let root = std::env::temp_dir().join(format!("ram-backups-{name}-{}", nanos()));
        let data_dir = root.join("data");
        std::fs::create_dir_all(&data_dir).expect("temp data dir");
        BackupLayout {
            data_dir: data_dir.clone(),
            versions_catalog: data_dir.join(VERSIONS_CATALOG_NAME),
        }
    }

    fn seed_data(layout: &BackupLayout) {
        std::fs::write(layout.data_dir.join("AccountData.json"), b"[{\"UserID\":1}]").unwrap();
        std::fs::write(layout.data_dir.join("RAMSettings.ini"), b"[General]\nA=1\n").unwrap();
        std::fs::create_dir_all(layout.data_dir.join("RAMThemeFonts").join("sub")).unwrap();
        std::fs::write(
            layout.data_dir.join("RAMThemeFonts").join("sub").join("a.ttf"),
            b"font-bytes",
        )
        .unwrap();
        if let Some(parent) = layout.versions_catalog.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&layout.versions_catalog, b"{\"installed\":[]}").unwrap();
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let opts = zip::write::FileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    fn at(iso: &str) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339(iso)
            .unwrap()
            .with_timezone(&chrono::Utc)
    }

    // ---- saneamento do rótulo -----------------------------------------------------


    /// Apagar um backup não pede licença: quem tem o backup pode liberar o espaço.
    #[test]
    fn without_pro_a_backup_can_still_be_deleted() {
        crate::license::set_test_pro(Some(false));
        // Id inexistente: passa pela porta (nenhum PRO_REQUIRED) e devolve Ok(false).
        let result = delete_backup("backup-20260924-100000.zip".into());
        crate::license::set_test_pro(None);
        assert_ne!(result, Err(crate::license::pro_required_error(crate::license::ProFeature::Backups)));
    }


    /// Build grátis (auditoria de 19/11/2026, A-06): criar e restaurar são
    /// moldes — recusam com `PRO_REQUIRED:backups` sem ler a pasta de dados, e
    /// nem recebem o `AppHandle` (o código de verdade só existe com o `pro`).
    #[test]
    fn the_free_build_only_carries_stubs_for_create_and_restore() {
        let refused = crate::license::pro_required_error(crate::license::ProFeature::Backups);
        for forced in [Some(true), Some(false), None] {
            crate::license::set_test_pro(forced);
            assert_eq!(create_backup(Some("mine".into()), None), Err(refused.clone()));
            assert_eq!(restore_backup("backup-20260924-100000".into(), None), Err(refused.clone()));
        }
        crate::license::set_test_pro(None);
    }

    #[test]
    fn the_label_is_sanitized_into_a_safe_file_name_fragment() {
        assert_eq!(sanitize_backup_label("antes do update"), Some("antes-do-update".into()));
        // Barras, `..` e caracteres de caminho nunca sobrevivem.
        assert_eq!(sanitize_backup_label("../../etc/passwd"), Some("etc-passwd".into()));
        assert_eq!(sanitize_backup_label(".."), None);
        assert_eq!(sanitize_backup_label("C:\\Windows\\System32"), Some("C-Windows-System32".into()));
        assert_eq!(sanitize_backup_label("a/b\\c"), Some("a-b-c".into()));
        // Só pontuação/espaço → nada aproveitável.
        assert_eq!(sanitize_backup_label("   "), None);
        assert_eq!(sanitize_backup_label(""), None);
        assert_eq!(sanitize_backup_label("///"), None);
        // Unicode é preservado (é nome de arquivo, não identificador).
        assert_eq!(sanitize_backup_label("cópia número 2"), Some("cópia-número-2".into()));
        assert_eq!(sanitize_backup_label("日本語"), Some("日本語".into()));
        // O rótulo de exibição mantém o texto digitado, mas sem controles e
        // com o mesmo teto de tamanho.
        assert_eq!(display_backup_label("com rótulo"), Some("com rótulo".into()));
        assert_eq!(display_backup_label("  a	b  "), Some("a b".into()));
        assert_eq!(display_backup_label(".."), None);
        assert_eq!(display_backup_label("  "), None);
        assert_eq!(
            display_backup_label(&"b".repeat(500)).unwrap().chars().count(),
            MAX_LABEL_CHARS
        );

        // Nome gigante é truncado.
        let huge = "a".repeat(500);
        let sanitized = sanitize_backup_label(&huge).unwrap();
        assert_eq!(sanitized.chars().count(), MAX_LABEL_CHARS);
        // Controles e caracteres proibidos em nome de arquivo no Windows somem.
        assert_eq!(sanitize_backup_label("a\0b\tc*?\"<>|d"), Some("a-b-c-d".into()));
    }

    #[test]
    fn the_file_name_carries_the_timestamp_and_the_sanitized_label() {
        let now = at("2026-09-24T18:05:09Z");
        assert_eq!(backup_file_name(now, None), "backup-20260924-180509.zip");
        assert_eq!(
            backup_file_name(now, Some("antes do update")),
            "backup-20260924-180509-antes-do-update.zip"
        );
    }

    // ---- criar / listar / restaurar ------------------------------------------------













    // ---- manifesto -----------------------------------------------------------------


    // ---- zip-slip ------------------------------------------------------------------



    #[test]
    fn a_backup_id_can_never_point_outside_the_backups_folder() {
        let dir = std::env::temp_dir().join(format!("ram-backups-id-{}", nanos()));
        std::fs::create_dir_all(&dir).unwrap();

        for hostile in [
            "../AccountData",
            "..\\AccountData",
            "..",
            ".",
            "",
            "   ",
            "sub/backup-20260101-000000",
            "C:/Windows/System32/config",
            "backup\0null",
        ] {
            assert!(resolve_backup_path(&dir, hostile).is_err(), "{hostile:?}");
        }

        let ok = resolve_backup_path(&dir, "backup-20260101-000000-teste").unwrap();
        assert_eq!(ok, dir.join("backup-20260101-000000-teste.zip"));
        // O `.zip` do id também é aceito (a UI pode mandar o fileName).
        assert_eq!(
            resolve_backup_path(&dir, "backup-20260101-000000-teste.zip").unwrap(),
            ok
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- zip corrompido -------------------------------------------------------------



    // ---- retenção --------------------------------------------------------------------



    // ---- uso em disco ------------------------------------------------------------------


    // ---- relatório de restauração --------------------------------------------------------






    // ---- senha guardada nunca se perde na restauração (e2e da PRO, 21/11/2026) ----
    //
    // Restaurar o backup de 28/10 numa cópia dos dados voltou 13 contas para a
    // senha de outubro e tirou uma conta cuja senha acabara de ser trocada no
    // Roblox. O backup de segurança guardava tudo, mas a confirmação não dizia
    // nada, e para conta criada pelo app (sem e-mail) a senha antiga não volta.

    fn account_with(user_id: i64, name: &str, password: &str) -> crate::data::accounts::Account {
        let mut a = crate::data::accounts::Account::new(format!("cookie-{user_id}"), name.to_string(), user_id);
        a.replace_password(password);
        a
    }

    fn by_id(store: &AccountStore, user_id: i64) -> crate::data::accounts::Account {
        store
            .get_all()
            .unwrap()
            .into_iter()
            .find(|a| a.user_id == user_id)
            .unwrap_or_else(|| panic!("a conta {user_id} sumiu"))
    }






    #[test]
    fn the_entry_and_the_report_serialize_in_camel_case_for_the_ui() {
        let entry = BackupEntry {
            id: "backup-20260101-000000".into(),
            file_name: "backup-20260101-000000.zip".into(),
            created_at: "2026-01-01T00:00:00+00:00".into(),
            label: Some("x".into()),
            size_bytes: 10,
            files: vec!["AccountData.json".into()],
            valid: true,
            automatic: false,
            app_version: Some("v2.4.0".into()),
        };
        let json = serde_json::to_value(&entry).unwrap();
        for key in ["id", "fileName", "createdAt", "label", "sizeBytes", "files", "valid", "appVersion"] {
            assert!(json.get(key).is_some(), "falta {key}: {json}");
        }

        let report = RestoreReport {
            backup_id: "a".into(),
            safety_backup_id: Some("b".into()),
            restored: vec!["AccountData.json".into()],
            skipped: vec![],
            accounts_reloaded: false,
            requires_restart: true,
            restart_reasons: vec!["motivo".into()],
            account_restore: AccountRestorePreview {
                accounts: Some(data::accounts::AccountRestoreSummary { passwords_kept: 2, accounts_kept: 1, accounts_back: 0 }),
                accounts_held_back: false,
            },
        };
        let json = serde_json::to_value(&report).unwrap();
        for key in [
            "backupId",
            "safetyBackupId",
            "restored",
            "skipped",
            "accountsReloaded",
            "requiresRestart",
            "restartReasons",
            "accountsHeldBack",
        ] {
            assert!(json.get(key).is_some(), "falta {key}: {json}");
        }
        assert_eq!(
            json["accounts"],
            serde_json::json!({"passwordsKept": 2, "accountsKept": 1, "accountsBack": 0})
        );

        let info = BackupsInfo {
            dir: "C:/x".into(),
            portable: false,
            total_bytes: 1,
            count: 1,
        };
        let json = serde_json::to_value(&info).unwrap();
        for key in ["dir", "portable", "totalBytes", "count"] {
            assert!(json.get(key).is_some(), "falta {key}: {json}");
        }
    }

}

// O `.txt` com as contas dos backups (grátis, pedido do dono de 21/11/2026).
#[cfg(test)]
mod backup_accounts_txt_tests {
    use super::*;
    use std::io::Write;
    use std::path::Path;

    const COOKIE: &str =
        "_|WARNING:-DO-NOT-SHARE-THIS.--Sharing-this-will-allow-someone-to-log-in-as-you-and-to-steal-your-ROBUX-and-items.|";

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("ram-backup-txt-{name}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn at(iso: &str) -> chrono::DateTime<chrono::Utc> {
        chrono::DateTime::parse_from_rfc3339(iso).unwrap().with_timezone(&chrono::Utc)
    }

    fn account(user_id: i64, name: &str, password: &str, token: &str) -> data::accounts::Account {
        let cookie = if token.is_empty() { String::new() } else { format!("{COOKIE}{token}") };
        let mut a = data::accounts::Account::new(cookie, name.to_string(), user_id);
        a.replace_password(password);
        a
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    fn manifest(created_at: &str, label: Option<&str>) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "format": BACKUP_FORMAT,
            "createdAt": created_at,
            "label": label,
            "files": [],
        }))
        .unwrap()
    }

    /// Os cinco casos: contas (com `:` na senha, sem senha, sem cookie, sem
    /// nada), a mesma conta num backup mais antigo, um cofre de outra época, um
    /// zip estragado e um backup sem contas.
    fn seed_fixture_backups(dir: &Path) {
        let newest = serde_json::to_vec(&vec![
            account(1, "Alpha", "p:a:ss", "AAAA1111"),
            account(2, "Beta", "", "BBBB2222"),
            account(3, "Gamma", "gamma-pass", ""),
            account(4, "Delta", "", ""),
        ])
        .unwrap();
        write_zip(
            &dir.join("backup-20261120-080000-before-update.zip"),
            &[
                (BACKUP_MANIFEST_NAME, &manifest("2026-11-20T08:00:00Z", Some("Before update"))),
                ("AccountData.json", &newest),
            ],
        );
        let older = serde_json::to_vec(&vec![account(1, "Alpha", "old-alpha", "OLD00000")]).unwrap();
        write_zip(
            &dir.join("backup-20261028-000000.zip"),
            &[(BACKUP_MANIFEST_NAME, &manifest("2026-10-28T00:00:00Z", None)), ("AccountData.json", &older)],
        );
        let locked = crate::data::crypto::encrypt(
            "[{\"UserID\":9,\"Username\":\"Locked\",\"Password\":\"x\"}]",
            &crate::data::crypto::hash_password("a password from another time"),
        )
        .unwrap();
        write_zip(
            &dir.join("backup-20261001-000000-locked.zip"),
            &[(BACKUP_MANIFEST_NAME, &manifest("2026-10-01T00:00:00Z", Some("locked"))), ("AccountData.json", &locked)],
        );
        std::fs::write(dir.join("backup-20260901-000000.zip"), b"not a zip at all").unwrap();
        write_zip(
            &dir.join("backup-20260801-000000.zip"),
            &[(BACKUP_MANIFEST_NAME, &manifest("2026-08-01T00:00:00Z", None)), ("RAMSettings.ini", b"[General]\n")],
        );
    }

    /// O arquivo sai igual ao fixture que o teste do import
    /// (`backupAccountsTxt.test.ts`) lê de volta com o `parseImportLine` de
    /// verdade: é ele que prova que o `.txt` volta pelo Import Accounts.
    #[test]
    fn the_txt_has_one_block_per_backup_in_the_format_the_import_reads() {
        let dir = temp_dir("fixture");
        seed_fixture_backups(&dir);
        let store = AccountStore::new(dir.join("no-vault-here.json"));
        let txt = backup_accounts_txt_in(&dir, &store, at("2026-11-21T10:30:00Z"));

        // `\r\n`: a CI (runner Windows) faz checkout com CRLF; o arquivo sai com CRLF.
        let expected = include_str!("../../../src/components/settings/backupAccountsTxt.fixture.txt")
            .replace("\r\n", "\n");
        assert_eq!(txt.text.replace("\r\n", "\n"), expected);
        assert!(txt.text.contains("\r\n"), "o Bloco de Notas do Windows lê CRLF");

        assert_eq!(txt.accounts, 4, "Alpha, Beta, Gamma e o Alpha do backup antigo");
        let statuses: Vec<_> = txt.backups.iter().map(|b| (b.status, b.accounts)).collect();
        assert_eq!(
            statuses,
            vec![
                (BackupTxtStatus::Exported, 3),
                (BackupTxtStatus::Exported, 1),
                (BackupTxtStatus::Locked, 0),
                (BackupTxtStatus::Damaged, 0),
                (BackupTxtStatus::NoAccounts, 0),
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Sem backups não há arquivo nenhum para escrever.
    #[test]
    fn without_backups_there_are_no_accounts_to_export() {
        let dir = temp_dir("empty");
        let store = AccountStore::new(dir.join("AccountData.json"));
        let txt = backup_accounts_txt_in(&dir.join("backups"), &store, at("2026-11-21T10:30:00Z"));
        assert_eq!(txt.accounts, 0);
        assert!(txt.backups.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn snapshot(root: &Path, skip: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path == skip {
                    continue;
                }
                if path.is_dir() {
                    stack.push(path);
                } else {
                    out.push((path.clone(), std::fs::read(&path).unwrap()));
                }
            }
        }
        out.sort();
        out
    }


    /// O comando é grátis: não passa pela licença e fica registrado nas duas builds.
    #[test]
    fn the_txt_export_is_free_and_registered() {
        let source = include_str!("backups.rs").replace("\r\n", "\n");
        let body = source.split("fn export_backup_accounts_txt(").nth(1).unwrap();
        let body = &body[..body.find("\n}\n").unwrap()];
        assert!(!body.contains("require_pro") && !body.contains("backups_unlocked"));
        assert!(body.contains("confirm_app_password"), "com senha no app, o export pede a senha");
        let preceding = source.split("fn export_backup_accounts_txt(").next().unwrap();
        let attributes = &preceding[preceding.rfind("///").unwrap()..];
        assert!(!attributes.contains("feature = \"pro\""), "o export não pode sumir da build grátis");
        let lib = include_str!("../lib.rs").replace("\r\n", "\n");
        assert!(lib.contains("            export_backup_accounts_txt,\n"));
    }
}

// Contrato do lote B01 (docs/gpl-rewrite/specs/B01-accounts-crypto-login-backup.md).
#[cfg(test)]
#[path = "__contract__/b01_backups_contract_tests.rs"]
mod b01_backups_contract_tests;

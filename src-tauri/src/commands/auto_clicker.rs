// Auto clicker (onda 10 do lote RAM+, docs/features/auto-clicker.md).
//
// Clica num ponto da janela de uma conta num intervalo curto (piso de 20 ms,
// padrão 100 ms), botão esquerdo ou direito, simples ou duplo. O cliente do
// Roblox só aceita entrada na janela em primeiro plano, então o auto clicker
// traz a janela da conta para frente ao começar e confere, antes de cada
// clique, que ela continua lá.
//
// Para sozinho quando:
// - a pessoa mexe o mouse (o cursor saiu de onde o último clique o deixou);
// - outra janela vem para frente (o próximo clique cairia nela);
// - a janela da conta fecha, outra janela cobre o ponto ou o Windows recusa o
//   clique;
// - o botão Parar.
//
// Um ponto numa conta. Nada aqui lê teclado nem botão do mouse — só a posição do cursor —,
// e o clique sai pela porta única `platform/windows/input.rs`
// (`auto_click_point`). Nada aqui fecha, minimiza ou relança cliente, nem
// encosta no launch (regra nº 1). Só roda quando a pessoa aperta Start.
//
// Convive com o Modo AFK e as gravações pelo mesmo `AFK_CYCLE_LOCK`: cada
// clique pega a vez, então um ciclo do AFK nunca manda entrada ao mesmo tempo.

/// Piso do intervalo entre cliques (o Roblox perde cliques abaixo de ~50 ms; a
/// tela avisa).
const AUTO_CLICKER_MIN_INTERVAL_MS: u64 = 20;
/// Teto do intervalo: 24 h (o campo tem horas, minutos, segundos e ms).
const AUTO_CLICKER_MAX_INTERVAL_MS: u64 = 24 * 60 * 60 * 1000;
/// Quanto o botão fica apertado em cada clique.
const AUTO_CLICK_HOLD_MS: u64 = 20;
/// Entre os dois cliques de um clique duplo.
const AUTO_CLICK_DOUBLE_GAP_MS: u64 = 40;
/// Respiro depois de levar o cursor a um ponto novo, antes do botão descer.
const AUTO_CLICK_SETTLE_MS: u64 = 30;
/// Quantos pixels o cursor pode andar sozinho antes de contar como "a pessoa
/// mexeu o mouse" (alguns mouses tremem um pixel).
const AUTO_CLICKER_MOVE_TOLERANCE_PX: i32 = 3;

/// O que a tela manda no Start.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AutoClickerRequest {
    user_ids: Vec<i64>,
    points: Vec<AfkPoint>,
    #[serde(default)]
    right_button: bool,
    #[serde(default)]
    double_click: bool,
    interval_ms: u64,
    #[serde(default)]
    rotate: bool,
}

/// O pedido conferido: o que o laço roda.
#[derive(Debug, Clone, PartialEq)]
struct AutoClickerPlan {
    user_id: i64,
    point: AfkPoint,
    right_button: bool,
    double_click: bool,
    interval_ms: u64,
}

/// Por que o pedido foi recusado.
#[derive(Debug, Clone, PartialEq, Eq)]
enum AutoClickerRefusal {
    /// Mensagem para a tela (em inglês; a tela traduz pelo texto).
    Invalid(&'static str),
    /// Várias posições ou o revezamento: não existem nesta edição.
    ProRequired,
}

/// Confere o pedido.
fn plan_auto_clicker(request: AutoClickerRequest) -> Result<AutoClickerPlan, AutoClickerRefusal> {
    use AutoClickerRefusal::*;
    let mut user_ids = request.user_ids;
    let mut seen = HashSet::new();
    user_ids.retain(|uid| seen.insert(*uid));
    if user_ids.is_empty() {
        return Err(Invalid("Pick an account with an open client."));
    }
    if request.points.is_empty() {
        return Err(Invalid("Mark where to click first."));
    }
    if request.points.len() > 1 || request.rotate {
        return Err(ProRequired);
    }
    if user_ids.len() > 1 {
        return Err(Invalid("Pick one account."));
    }
    Ok(AutoClickerPlan {
        user_id: user_ids[0],
        point: AfkPoint::clamped(request.points[0].x_pct, request.points[0].y_pct),
        right_button: request.right_button,
        double_click: request.double_click,
        interval_ms: request
            .interval_ms
            .clamp(AUTO_CLICKER_MIN_INTERVAL_MS, AUTO_CLICKER_MAX_INTERVAL_MS),
    })
}

/// Quando o clique número `n` deve sair, contado do começo: prazo absoluto
/// (`n × intervalo`), para o atraso de cada clique não somar.
fn auto_click_due_ms(n: u64, interval_ms: u64) -> u64 {
    n.saturating_mul(interval_ms)
}

/// Clique atrasado mais de um intervalo inteiro (a janela travou, o ciclo do
/// AFK pegou a vez): o relógio recomeça daqui em vez de disparar a fila de
/// cliques perdidos de uma vez. Devolve o novo começo (ms).
fn auto_click_rebase(start_ms: u64, n: u64, interval_ms: u64, now_ms: u64) -> u64 {
    let due = start_ms.saturating_add(auto_click_due_ms(n, interval_ms));
    if now_ms > due.saturating_add(interval_ms) {
        now_ms.saturating_sub(auto_click_due_ms(n, interval_ms))
    } else {
        start_ms
    }
}

/// A pessoa mexeu o mouse? O cursor saiu de onde o último clique o deixou.
fn auto_clicker_mouse_moved(left_at: (i32, i32), now: (i32, i32)) -> bool {
    (left_at.0 - now.0).abs() > AUTO_CLICKER_MOVE_TOLERANCE_PX
        || (left_at.1 - now.1).abs() > AUTO_CLICKER_MOVE_TOLERANCE_PX
}

/// A receita de um clique do auto clicker: sem o clique de foco do AFK. Com
/// `move_first` o cursor vai até o ponto e treme um pixel (o Roblox lê o mouse
/// pela entrada crua e precisa notar o movimento); sem ele, só o botão. `None`
/// para janela sem área.
fn auto_click_plan(
    rect: AfkClientRect,
    point: AfkPoint,
    double: bool,
    hold_ms: u64,
    move_first: bool,
) -> Option<Vec<AfkMouseStep>> {
    use AfkMouseStep::*;
    let (x, y) = afk_point_to_pixel(rect, point)?;
    let mut steps = Vec::new();
    if move_first {
        let micro = if rect.width < 3 {
            0
        } else if x + 1 <= rect.left + rect.width - 1 {
            1
        } else {
            -1
        };
        steps.extend([MoveTo(x, y), Nudge(micro, 0), Nudge(-micro, 0), MoveTo(x, y), Wait(AUTO_CLICK_SETTLE_MS)]);
    }
    steps.extend([Press, Wait(hold_ms), Release]);
    if double {
        steps.extend([Wait(AUTO_CLICK_DOUBLE_GAP_MS), Press, Wait(hold_ms), Release]);
    }
    Some(steps)
}

/// O estado que a tela recebe (`get_auto_clicker_status` e o evento
/// `auto-clicker-status`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AutoClickerStatus {
    running: bool,
    /// As contas do auto clicker ligado (ou do último).
    user_ids: Vec<i64>,
    /// A conta que está recebendo os cliques agora.
    current_user_id: Option<i64>,
    clicks: u64,
    started_at_ms: Option<i64>,
    /// Por que parou: `stopped`, `mouseMoved`, `focusLost`, `focusDenied`,
    /// `noWindow`, `pointCovered`, `clickRefused`. `None` enquanto roda.
    stop_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AutoClickerStop {
    Stopped,
    MouseMoved,
    FocusLost,
    FocusDenied,
    NoWindow,
    PointCovered,
    ClickRefused,
}

impl AutoClickerStop {
    fn code(self) -> &'static str {
        match self {
            AutoClickerStop::Stopped => "stopped",
            AutoClickerStop::MouseMoved => "mouseMoved",
            AutoClickerStop::FocusLost => "focusLost",
            AutoClickerStop::FocusDenied => "focusDenied",
            AutoClickerStop::NoWindow => "noWindow",
            AutoClickerStop::PointCovered => "pointCovered",
            AutoClickerStop::ClickRefused => "clickRefused",
        }
    }
}

/// O auto clicker ligado: a bandeira do Parar e o estado.
struct AutoClickerRun {
    stop: Arc<AtomicBool>,
}

static AUTO_CLICKER_RUN: Mutex<Option<AutoClickerRun>> = Mutex::new(None);
static AUTO_CLICKER_STATUS: Mutex<Option<AutoClickerStatus>> = Mutex::new(None);

fn auto_clicker_status_now() -> AutoClickerStatus {
    AUTO_CLICKER_STATUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

fn set_auto_clicker_status(app: Option<&tauri::AppHandle>, status: AutoClickerStatus) {
    *AUTO_CLICKER_STATUS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(status.clone());
    if let Some(app) = app {
        let _ = app.emit("auto-clicker-status", status);
    }
}

/// Liga a bandeira do auto clicker ligado (se houver). Nunca espera.
fn request_auto_clicker_stop() -> bool {
    match AUTO_CLICKER_RUN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        Some(run) => {
            run.stop.store(true, Ordering::SeqCst);
            true
        }
        None => false,
    }
}

/// O auto clicker está ligado? (O botão do painel da conta e a overlay.)
#[allow(dead_code)]
pub(crate) fn auto_clicker_running() -> bool {
    auto_clicker_status_now().running
}

#[cfg(target_os = "windows")]
fn run_auto_clicker(app: tauri::AppHandle, plan: AutoClickerPlan, stop: Arc<AtomicBool>, started_at_ms: i64) {
    use platform::windows;
    let clock = std::time::Instant::now();
    let now_ms = || clock.elapsed().as_millis() as u64;
    let mut start_ms = 0u64;
    let mut n: u64 = 0;
    let mut focused = false;
    let mut left_at: Option<(i32, i32)> = None;
    let mut last_emit = 0u64;
    let mut status = AutoClickerStatus {
        running: true,
        user_ids: vec![plan.user_id],
        current_user_id: None,
        clicks: 0,
        started_at_ms: Some(started_at_ms),
        stop_reason: None,
    };

    let reason = 'run: loop {
        // Espera a vez do clique `n` em fatias curtas, olhando o Parar e o
        // mouse da pessoa a cada fatia.
        start_ms = auto_click_rebase(start_ms, n, plan.interval_ms, now_ms());
        let due = start_ms.saturating_add(auto_click_due_ms(n, plan.interval_ms));
        loop {
            if stop.load(Ordering::SeqCst) {
                break 'run AutoClickerStop::Stopped;
            }
            // Movimento do próprio app (um ciclo do AFK clicando noutra
            // conta) não conta: o cursor volta ao lugar no fim dele.
            if let (Some(at), false) = (left_at, app_cursor_mark().moving) {
                if windows::cursor_position().is_some_and(|now| auto_clicker_mouse_moved(at, now)) {
                    break 'run AutoClickerStop::MouseMoved;
                }
            }
            let now = now_ms();
            if now >= due {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis((due - now).min(10)));
        }

        let user_id = plan.user_id;
        // A mesma vez do Modo AFK e das gravações: nunca duas entradas juntas.
        let _turn = AFK_CYCLE_LOCK.blocking_lock();
        let _one_body = AFK_CYCLE_SEQ.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if stop.load(Ordering::SeqCst) {
            break 'run AutoClickerStop::Stopped;
        }
        let alive: HashSet<u32> = windows::get_roblox_pids().into_iter().collect();
        let Some(hwnd) = windows::tracker()
            .get_pid(user_id)
            .filter(|pid| alive.contains(pid))
            .and_then(windows::find_main_window)
            .filter(|hwnd| windows::window_exists(*hwnd))
        else {
            break 'run AutoClickerStop::NoWindow;
        };
        let switched = !focused;
        if switched {
            windows::bring_forward_for_cycle(hwnd);
            std::thread::sleep(std::time::Duration::from_millis(AFK_FOCUS_SETTLE_MS));
            if windows::get_foreground_hwnd() != hwnd {
                break 'run AutoClickerStop::FocusDenied;
            }
            focused = true;
        } else if windows::get_foreground_hwnd() != hwnd {
            break 'run AutoClickerStop::FocusLost;
        }
        let move_first = switched;
        match windows::auto_click_point(
            hwnd,
            plan.point,
            plan.right_button,
            plan.double_click,
            AUTO_CLICK_HOLD_MS,
            move_first,
        ) {
            Ok(at) => left_at = Some(at),
            Err(windows::ClickFailure::Covered { .. }) => break 'run AutoClickerStop::PointCovered,
            Err(windows::ClickFailure::Refused(_)) => break 'run AutoClickerStop::ClickRefused,
        }
        n += 1;
        status.clicks = n;
        status.current_user_id = Some(user_id);
        // A tela recebe no máximo 4 atualizações por segundo.
        let now = now_ms();
        if switched || now.saturating_sub(last_emit) >= 250 {
            last_emit = now;
            set_auto_clicker_status(Some(&app), status.clone());
        }
    };

    status.running = false;
    status.stop_reason = Some(reason.code().to_string());
    // Só limpa o "ligado" se ainda é este (um Start novo pode já ter trocado).
    {
        let mut run = AUTO_CLICKER_RUN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if run.as_ref().is_some_and(|r| Arc::ptr_eq(&r.stop, &stop)) {
            *run = None;
        }
    }
    set_auto_clicker_status(Some(&app), status);
}

/// Liga o auto clicker. Um que já estava ligado para antes (um por vez).
#[cfg(target_os = "windows")]
#[tauri::command]
async fn start_auto_clicker(app: tauri::AppHandle, request: AutoClickerRequest) -> Result<AutoClickerStatus, String> {
    let plan = match plan_auto_clicker(request) {
        Ok(plan) => plan,
        Err(AutoClickerRefusal::Invalid(message)) => return Err(message.to_string()),
        Err(AutoClickerRefusal::ProRequired) => {
            return Err(crate::license::pro_required_error(crate::license::ProFeature::AutoClickerPro))
        }
    };
    request_auto_clicker_stop();
    let stop = Arc::new(AtomicBool::new(false));
    *AUTO_CLICKER_RUN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some(AutoClickerRun { stop: stop.clone() });
    let started_at_ms = now_ms();
    let status = AutoClickerStatus {
        running: true,
        user_ids: vec![plan.user_id],
        current_user_id: Some(plan.user_id),
        clicks: 0,
        started_at_ms: Some(started_at_ms),
        stop_reason: None,
    };
    set_auto_clicker_status(Some(&app), status.clone());
    let thread_app = app.clone();
    std::thread::Builder::new()
        .name("auto-clicker".into())
        .spawn(move || run_auto_clicker(thread_app, plan, stop, started_at_ms))
        .map_err(|e| e.to_string())?;
    Ok(status)
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
async fn start_auto_clicker(_request: AutoClickerRequest) -> Result<AutoClickerStatus, String> {
    Err("The auto clicker is only available on Windows".into())
}

/// Para o auto clicker. Nunca recusado: o botão que solta o botão do mouse
/// não pode depender de nada.
#[tauri::command]
fn stop_auto_clicker() -> bool {
    request_auto_clicker_stop()
}

#[tauri::command]
fn get_auto_clicker_status() -> AutoClickerStatus {
    auto_clicker_status_now()
}

#[cfg(test)]
mod auto_clicker_tests {
    use super::*;

    fn request(points: usize, accounts: usize) -> AutoClickerRequest {
        AutoClickerRequest {
            user_ids: (1..=accounts as i64).collect(),
            points: (0..points).map(|i| AfkPoint { x_pct: 10.0 * i as f64, y_pct: 50.0 }).collect(),
            right_button: false,
            double_click: false,
            interval_ms: 100,
            rotate: false,
        }
    }

    #[test]
    fn one_point_on_one_account() {
        let mut r = request(1, 1);
        r.right_button = true;
        r.double_click = true;
        let plan = plan_auto_clicker(r).unwrap();
        assert_eq!(plan.user_id, 1);
        assert_eq!(plan.interval_ms, 100);
        assert!(plan.right_button && plan.double_click);
    }

    #[test]
    fn several_positions_or_rotation_are_refused() {
        assert_eq!(plan_auto_clicker(request(2, 1)), Err(AutoClickerRefusal::ProRequired));
        let mut rotate = request(1, 2);
        rotate.rotate = true;
        assert_eq!(plan_auto_clicker(rotate), Err(AutoClickerRefusal::ProRequired));
        assert!(matches!(plan_auto_clicker(request(1, 2)), Err(AutoClickerRefusal::Invalid(_))));
    }

    #[test]
    fn nothing_to_click_or_nobody_to_click_on_is_refused() {
        assert!(matches!(plan_auto_clicker(request(0, 1)), Err(AutoClickerRefusal::Invalid(_))));
        assert!(matches!(plan_auto_clicker(request(1, 0)), Err(AutoClickerRefusal::Invalid(_))));
    }

    #[test]
    fn the_interval_has_a_20_ms_floor_and_a_24_h_ceiling() {
        let mut r = request(1, 1);
        r.interval_ms = 1;
        assert_eq!(plan_auto_clicker(r.clone()).unwrap().interval_ms, 20);
        r.interval_ms = u64::MAX;
        assert_eq!(plan_auto_clicker(r).unwrap().interval_ms, 24 * 60 * 60 * 1000);
    }

    #[test]
    fn repeated_accounts_count_once_and_the_point_is_clamped() {
        let mut r = request(1, 1);
        r.user_ids = vec![7, 7];
        r.points = vec![AfkPoint { x_pct: 150.0, y_pct: f64::NAN }];
        let plan = plan_auto_clicker(r).unwrap();
        assert_eq!(plan.user_id, 7);
        assert_eq!(plan.point, AfkPoint { x_pct: 100.0, y_pct: 50.0 });
    }

    #[test]
    fn the_clock_uses_absolute_deadlines_and_restarts_after_a_long_stall() {
        assert_eq!(auto_click_due_ms(0, 100), 0);
        assert_eq!(auto_click_due_ms(5, 100), 500);
        // Atraso pequeno: o relógio segue (o próximo sai mais cedo e recupera).
        assert_eq!(auto_click_rebase(0, 5, 100, 560), 0);
        // Atraso de mais de um intervalo: recomeça daqui, sem rajada.
        assert_eq!(auto_click_rebase(0, 5, 100, 2_000), 1_500);
    }

    #[test]
    fn moving_the_mouse_stops_but_a_one_pixel_tremble_does_not() {
        assert!(!auto_clicker_mouse_moved((100, 100), (100, 100)));
        assert!(!auto_clicker_mouse_moved((100, 100), (103, 97)));
        assert!(auto_clicker_mouse_moved((100, 100), (104, 100)));
        assert!(auto_clicker_mouse_moved((100, 100), (100, 40)));
    }

    #[test]
    fn the_click_recipe_moves_only_when_asked_and_doubles_on_request() {
        use AfkMouseStep::*;
        let rect = AfkClientRect { left: 0, top: 0, width: 200, height: 100 };
        let point = AfkPoint { x_pct: 50.0, y_pct: 50.0 };
        let fast = auto_click_plan(rect, point, false, 20, false).unwrap();
        assert_eq!(fast, vec![Press, Wait(20), Release]);
        let double = auto_click_plan(rect, point, true, 20, false).unwrap();
        assert_eq!(double.iter().filter(|s| matches!(s, Press)).count(), 2);
        assert_eq!(double.iter().filter(|s| matches!(s, Release)).count(), 2);
        let first = auto_click_plan(rect, point, false, 20, true).unwrap();
        assert!(matches!(first[0], MoveTo(_, _)));
        // Nenhuma receita sem soltar o que apertou.
        for steps in [fast, double, first] {
            let presses = steps.iter().filter(|s| matches!(s, Press)).count();
            let releases = steps.iter().filter(|s| matches!(s, Release)).count();
            assert_eq!(presses, releases);
            assert!(matches!(steps.last(), Some(Release)));
        }
        let empty = AfkClientRect { left: 0, top: 0, width: 0, height: 0 };
        assert!(auto_click_plan(empty, point, false, 20, true).is_none());
    }

    #[test]
    fn stop_is_a_free_command_and_never_waits() {
        let src = include_str!("auto_clicker.rs");
        let stop = &src[src.find("fn stop_auto_clicker").unwrap()..];
        let stop = &stop[..stop.find("\n}\n").unwrap()];
        assert!(!stop.contains("require_pro") && !stop.contains("sleep"));
    }
}

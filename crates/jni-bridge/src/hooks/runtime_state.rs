// Rust-owned runtime state replacing the globals and atomics formerly held in
// android_classes.cpp and init_params.cpp.

static DISPLAY_SIZE: Mutex<(i32, i32)> = Mutex::new((1280, 720));
static DISPLAY_WIDTH_MM: AtomicI32 = AtomicI32::new(0);
static DISPLAY_HEIGHT_MM: AtomicI32 = AtomicI32::new(0);
static UI_MODE_NIGHT: AtomicI32 = AtomicI32::new(-1);
static TOUCHSCREEN_PRESENT: AtomicI32 = AtomicI32::new(-1);

pub(crate) fn set_display_size(width: i32, height: i32) {
    if width > 0 && height > 0 {
        *DISPLAY_SIZE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = (width, height);
    }
}

pub(crate) fn display_size() -> (i32, i32) {
    *DISPLAY_SIZE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn set_display_physical_mm(width_mm: i32, height_mm: i32) {
    DISPLAY_WIDTH_MM.store(width_mm.max(0), Ordering::Relaxed);
    DISPLAY_HEIGHT_MM.store(height_mm.max(0), Ordering::Relaxed);
}

pub(crate) fn display_physical_mm() -> (i32, i32) {
    (
        DISPLAY_WIDTH_MM.load(Ordering::Relaxed),
        DISPLAY_HEIGHT_MM.load(Ordering::Relaxed),
    )
}

pub(crate) fn set_ui_mode_night(night: i32) {
    UI_MODE_NIGHT.store(night, Ordering::Relaxed);
}

#[allow(dead_code)]
pub(crate) fn ui_mode_night_bits() -> i32 {
    if UI_MODE_NIGHT.load(Ordering::Relaxed) > 0 {
        0x20
    } else {
        0x10
    }
}

pub(crate) fn set_touchscreen_present(present: bool) {
    TOUCHSCREEN_PRESENT.store(i32::from(present), Ordering::Relaxed);
}

pub(crate) fn host_has_touchscreen() -> bool {
    let reported = TOUCHSCREEN_PRESENT.load(Ordering::Relaxed);
    static SAID: Once = Once::new();
    SAID.call_once(|| {
        println!(
            "[android] host touchscreen: {} ({})",
            if reported > 0 { "yes" } else { "no" },
            if reported < 0 {
                "no display backend reported a seat"
            } else {
                "reported by the display backend"
            }
        );
        let _ = std::io::Write::flush(&mut std::io::stdout());
    });
    reported > 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeviceIdentity {
    RobloxApp,
    AndroidTablet,
    PcWindows11,
}

pub(crate) fn device_identity() -> DeviceIdentity {
    static IDENTITY: OnceLock<DeviceIdentity> = OnceLock::new();
    *IDENTITY.get_or_init(|| {
        let Ok(raw) = std::env::var("RBX_RUNTIME_DEVICE_PROFILE") else {
            return DeviceIdentity::PcWindows11;
        };
        let normalized = raw.trim().to_ascii_lowercase();
        if normalized.is_empty() {
            return DeviceIdentity::PcWindows11;
        }
        match normalized.as_str() {
            "roblox-app" | "app" | "roblox" => DeviceIdentity::RobloxApp,
            "android-tablet" | "android" | "tablet" => DeviceIdentity::AndroidTablet,
            "pc" | "pc-windows-11" | "windows" | "windows-11" => DeviceIdentity::PcWindows11,
            _ => {
                eprintln!(
                    "[runtime] RBX_RUNTIME_DEVICE_PROFILE=\"{raw}\" is not a device profile; using pc-windows-11. Known: roblox-app, android-tablet, pc-windows-11"
                );
                DeviceIdentity::PcWindows11
            }
        }
    })
}

pub(crate) fn device_identity_label() -> &'static str {
    match device_identity() {
        DeviceIdentity::AndroidTablet => "android-tablet",
        DeviceIdentity::PcWindows11 => "pc-windows-11",
        DeviceIdentity::RobloxApp => "roblox-app",
    }
}

pub(crate) fn device_platform_name() -> &'static str {
    match device_identity() {
        DeviceIdentity::PcWindows11 => "Windows",
        DeviceIdentity::AndroidTablet | DeviceIdentity::RobloxApp => "Android",
    }
}

fn read_total_ram_mb() -> i64 {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return 0;
    };
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:")
            && let Some(kb) = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<i64>().ok())
        {
            return kb / 1024;
        }
    }
    0
}

pub(crate) fn build_user_agent() -> String {
    let (width, height) = display_size();
    let app = std::env::var("RBX_RUNTIME_ENGINE_VERSION")
        .ok()
        .and_then(|version| {
            let parts: Vec<&str> = version.split('.').collect();
            (parts.len() == 4).then(|| format!("{}.{}.{}", parts[0], parts[1], parts[3]))
        })
        .unwrap_or_else(|| "0.0.0".to_owned());
    match device_identity() {
        DeviceIdentity::PcWindows11 => {
            let ram_mb = read_total_ram_mb();
            format!(
                "Mozilla/5.0 ({ram_mb}MB; {width}x{height}; 160x160; {width}x{height}; roblox-runtime) AppleWebKit/537.36 (KHTML, like Gecko)  ROBLOX Windows App {app} Desktop Hybrid()  roblox-runtime RobloxApp/{app} (GlobalDist; roblox-runtime)"
            )
        }
        DeviceIdentity::AndroidTablet => {
            let ram_mb = read_total_ram_mb();
            format!(
                "Mozilla/5.0 ({ram_mb}MB; {width}x{height}; 160x160; {width}x{height}; roblox-runtime; 33) AppleWebKit/537.36 (KHTML, like Gecko)  ROBLOX Android App {app} Tablet Hybrid()  GooglePlayStore RobloxApp/{app} (GlobalDist; GooglePlayStore)"
            )
        }
        DeviceIdentity::RobloxApp => {
            format!("RobloxApp/{app}(GlobalDist; roblox-runtime)")
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct IdentityState {
    pub(crate) known: bool,
    pub(crate) user_id: i64,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) membership_type: i32,
    pub(crate) is_under13: bool,
    pub(crate) has_subscription: bool,
}

impl IdentityState {
    pub(crate) fn effective_display_name(&self) -> &str {
        if self.display_name.is_empty() {
            &self.username
        } else {
            &self.display_name
        }
    }
}

static IDENTITY: OnceLock<Mutex<IdentityState>> = OnceLock::new();
static IDENTITY_LOGIN_SINK: Mutex<Option<unsafe extern "C" fn(*const std::ffi::c_char)>> =
    Mutex::new(None);
static IDENTITY_LOGOUT_SINK: Mutex<Option<extern "C" fn()>> = Mutex::new(None);
static APP_READY_SINK: Mutex<Option<extern "C" fn(*const std::ffi::c_char)>> = Mutex::new(None);

fn identity_cell() -> &'static Mutex<IdentityState> {
    IDENTITY.get_or_init(|| Mutex::new(IdentityState::default()))
}

pub(crate) fn identity_publish(
    user_id: i64,
    username: String,
    display_name: String,
    membership_type: i32,
    is_under13: bool,
    has_subscription: bool,
) {
    let mut state = identity_cell()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    state.known = true;
    state.user_id = user_id;
    state.username = username;
    state.display_name = display_name;
    state.membership_type = membership_type;
    state.is_under13 = is_under13;
    state.has_subscription = has_subscription;
}

pub(crate) fn identity_clear() {
    *identity_cell()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = IdentityState::default();
}

pub(crate) fn identity_snapshot() -> IdentityState {
    identity_cell()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

pub(crate) fn identity_set_sinks(
    on_login: Option<unsafe extern "C" fn(*const std::ffi::c_char)>,
    on_logout: Option<extern "C" fn()>,
) {
    *IDENTITY_LOGIN_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = on_login;
    *IDENTITY_LOGOUT_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = on_logout;
}

pub(crate) fn app_ready_set_sink(on_ready: Option<extern "C" fn(*const std::ffi::c_char)>) {
    *APP_READY_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = on_ready;
}

pub(crate) fn notify_app_ready(payload: &str) {
    let sink = *APP_READY_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let (Some(sink), Ok(payload)) = (sink, CString::new(payload)) {
        sink(payload.as_ptr());
    }
}

pub(crate) fn notify_logged_in(payload: &str) {
    let sink = *IDENTITY_LOGIN_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let (Some(sink), Ok(payload)) = (sink, CString::new(payload)) {
        // SAFETY: `sink` receives a NUL-terminated payload string; do not log it.
        unsafe { sink(payload.as_ptr()) };
    }
}

pub(crate) fn notify_logged_out() {
    let sink = *IDENTITY_LOGOUT_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(sink) = sink {
        sink();
    }
}

#[derive(Default)]
struct TextboxState {
    text: String,
    last_built: Option<NativeTextBoxInfo>,
    info: Option<NativeTextBoxInfo>,
}

static TEXTBOX_STATE: OnceLock<Mutex<TextboxState>> = OnceLock::new();
static TEXTBOX_HANDLE: AtomicI64 = AtomicI64::new(0);
static TEXTBOX_GENERATION: AtomicU32 = AtomicU32::new(0);
static TEXTBOX_PROPERTY_GENERATION: AtomicU32 = AtomicU32::new(0);

fn textbox_cell() -> &'static Mutex<TextboxState> {
    TEXTBOX_STATE.get_or_init(|| Mutex::new(TextboxState::default()))
}

fn trace_textbox_info(source: &str, info: NativeTextBoxInfo) {
    eprintln!(
        "[runtime] textbox spec ({source}): x={:.1} y={:.1} w={:.1} h={:.1} fontSize={:.1} multiline={} xAlign={} yAlign={} color={:#010x} font={} inputType={} returnKey={} manualFocus={} wrapped={} editable={} padding=({:.1},{:.1},{:.1},{:.1})",
        info.x,
        info.y,
        info.width,
        info.height,
        info.font_size,
        info.multiline,
        info.x_alignment,
        info.y_alignment,
        info.text_color as u32,
        info.font,
        info.text_input_type,
        info.return_key_type,
        info.manual_focus_release,
        info.text_wrapped,
        info.editable,
        info.padding_left,
        info.padding_top,
        info.padding_right,
        info.padding_bottom
    );
}

pub(crate) fn textbox_last_built(info: NativeTextBoxInfo) {
    textbox_cell()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .last_built = Some(info);
}

pub(crate) fn textbox_focused(handle: i64, text: &str, info: Option<NativeTextBoxInfo>) {
    let trace = std::env::var_os("RBX_RUNTIME_TRACE_TEXT").is_some();
    if trace {
        eprintln!(
            "[runtime] textbox focused handle={handle} current={} bytes",
            text.len()
        );
    }
    {
        let mut state = textbox_cell()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.text = text.to_owned();
        let source = if let Some(info) = info {
            state.info = Some(info);
            Some("showKeyboard")
        } else if let Some(last) = state.last_built {
            state.info = Some(last);
            Some("last <init>")
        } else {
            state.info = None;
            None
        };
        if trace {
            if let (Some(source), Some(info)) = (source, state.info) {
                trace_textbox_info(source, info);
            } else {
                eprintln!("[runtime] textbox spec unavailable");
            }
        }
    }
    TEXTBOX_HANDLE.store(handle, Ordering::Release);
    TEXTBOX_GENERATION.fetch_add(1, Ordering::AcqRel);
}

pub(crate) fn textbox_blurred() {
    if std::env::var_os("RBX_RUNTIME_TRACE_TEXT").is_some() {
        eprintln!("[runtime] textbox blurred");
    }
    textbox_cell()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .info = None;
    TEXTBOX_HANDLE.store(0, Ordering::Release);
    TEXTBOX_GENERATION.fetch_add(1, Ordering::AcqRel);
}

pub(crate) fn textbox_handle() -> i64 {
    TEXTBOX_HANDLE.load(Ordering::Acquire)
}

pub(crate) fn textbox_generation() -> u32 {
    TEXTBOX_GENERATION.load(Ordering::Acquire)
}

pub(crate) fn textbox_property_generation() -> u32 {
    TEXTBOX_PROPERTY_GENERATION.load(Ordering::Acquire)
}

pub(crate) fn textbox_property_changed() {
    let next = TEXTBOX_PROPERTY_GENERATION.fetch_add(1, Ordering::AcqRel) + 1;
    if std::env::var_os("RBX_RUNTIME_TRACE_TEXT").is_some() {
        eprintln!("[runtime] textbox property changed, generation now {next}");
    }
}

pub(crate) fn textbox_info() -> Option<NativeTextBoxInfo> {
    textbox_cell()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .info
}

pub(crate) fn textbox_text() -> String {
    textbox_cell()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .text
        .clone()
}

static GAMES_LOADED: AtomicU32 = AtomicU32::new(0);
static EXPERIENCES_STARTED: AtomicU32 = AtomicU32::new(0);
static LAST_PLACE: AtomicI64 = AtomicI64::new(0);

pub(crate) fn note_experience_started() {
    EXPERIENCES_STARTED.fetch_add(1, Ordering::Release);
}

pub(crate) fn experiences_started() -> u32 {
    EXPERIENCES_STARTED.load(Ordering::Acquire)
}

pub(crate) fn note_game_loaded(place_id: i64) {
    if place_id <= 0 {
        return;
    }
    GAMES_LOADED.fetch_add(1, Ordering::Release);
    LAST_PLACE.store(place_id, Ordering::Release);
}

pub(crate) fn games_loaded() -> u32 {
    GAMES_LOADED.load(Ordering::Acquire)
}

pub(crate) fn last_place() -> i64 {
    LAST_PLACE.load(Ordering::Acquire)
}

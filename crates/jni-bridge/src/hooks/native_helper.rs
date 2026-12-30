// NativeHelper callback implementations for the Rust JNI VM, formerly in
// crates/native-sys/native/init_params.cpp.

static GAME_LOADED_CALLBACK: OnceLock<extern "C" fn(i64)> = OnceLock::new();
static SHELL_FLAG_KEYS: OnceLock<Vec<String>> = OnceLock::new();

pub fn set_game_loaded_callback(callback: extern "C" fn(i64)) -> Result<(), &'static str> {
    GAME_LOADED_CALLBACK
        .set(callback)
        .map_err(|_| "Rust JNI game-loaded callback is already installed")
}

/// Supply the configured FastFlag names returned by Roblox's Android shell
/// bridge. The APK's implementation returns a non-null String[] even when no
/// overrides are configured.
pub fn set_shell_flag_keys(keys: Vec<String>) -> Result<(), &'static str> {
    SHELL_FLAG_KEYS
        .set(keys)
        .map_err(|_| "Rust JNI shell flag keys are already installed")
}

fn native_helper_shell_flag_keys(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    let env = attached_thread_env(vm);
    let keys = SHELL_FLAG_KEYS.get_or_init(Vec::new);
    match new_shell_flag_keys_array(vm, &env, keys) {
        Ok(array) => JniValue::Object(Some(array)),
        Err(error) => {
            eprintln!("[jnivm] NativeHelper shell flag array failed: {error}");
            JniValue::Object(None)
        }
    }
}

fn new_shell_flag_keys_array(
    vm: &Vm,
    env: &ThreadEnv,
    keys: &[String],
) -> Result<jnivm::ObjectId, String> {
    let array_class = vm
        .find_or_define_class("[Ljava/lang/String;")
        .map_err(|error| error.to_string())?;
    let array = vm
        .new_local_object(
            env,
            array_class,
            jnivm::ObjectValue::ObjectArray(vec![None; keys.len()]),
        )
        .map_err(|error| error.to_string())?;
    let string_class = vm
        .find_or_define_class("java/lang/String")
        .map_err(|error| error.to_string())?;
    for (index, key) in keys.iter().enumerate() {
        let value = vm
            .new_local_object(
            env,
            string_class,
            jnivm::ObjectValue::String(key.encode_utf16().collect()),
            )
            .map_err(|error| error.to_string())?;
        vm.set_object_array_element(env, array, index, Some(value))
            .map_err(|error| error.to_string())?;
    }
    Ok(array)
}

fn native_helper_flags_failed(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    eprintln!("[roblox] flags: engine reported onFlagsFailed");
    JniValue::Void
}

fn native_helper_flags_loaded(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let capacity = match args.first() {
        Some(JniValue::Object(Some(buffer))) => {
            match vm.object_value(&attached_thread_env(vm), *buffer) {
                Ok(jnivm::ObjectValue::DirectByteBuffer { capacity, .. }) => capacity,
                _ => -1,
            }
        }
        _ => -1,
    };
    eprintln!("[roblox] flags loaded ({capacity} bytes)");
    JniValue::Void
}

fn native_helper_app_ready(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let state = native_helper_string(vm, args, 0);
    eprintln!("[roblox] app ready: {state}");
    notify_app_ready(&state);
    JniValue::Void
}

fn native_helper_experience_start(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    eprintln!("[roblox] experience start");
    note_experience_started();
    JniValue::Void
}

fn native_helper_game_loaded(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let place_id = match args.first() {
        Some(JniValue::Long(value)) => *value,
        _ => 0,
    };
    eprintln!("[roblox] game loaded: place {place_id}");
    if let Some(callback) = GAME_LOADED_CALLBACK.get() {
        callback(place_id);
    }
    JniValue::Void
}

/// The engine sends text updates through this callback while a Roblox text
/// box is focused. Match the C++ bridge for now: pushing this into the host
/// editor needs echo suppression and caret/selection preservation, so treating
/// it as an ordinary user edit would be incorrect.
fn native_helper_lua_text_box_changed(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Void
}

/// Property changes can resize or restyle the focused box. Mark its cached
/// geometry dirty so the host window refreshes it on its own UI thread.
fn native_helper_lua_text_box_property_changed(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    textbox_property_changed();
    JniValue::Void
}

fn native_helper_logged_in(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    // This is a session identifier; mirror the C++ bridge and never print it.
    let payload = native_helper_string(vm, args, 0);
    eprintln!("[roblox] logged in ({} bytes, not shown)", payload.len());
    notify_logged_in(&payload);
    JniValue::Void
}

fn native_helper_orientation_changed(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let orientation = match args.first() {
        Some(JniValue::Int(value)) => *value,
        _ => 0,
    };
    let locked = matches!(args.get(1), Some(JniValue::Boolean(true)));
    eprintln!(
        "[roblox] orientation {orientation} (locked: {})",
        if locked { "yes" } else { "no" }
    );
    JniValue::Void
}

macro_rules! native_helper_notice {
    ($name:ident, $message:literal) => {
        fn $name(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
            eprintln!("[roblox] {}", $message);
            JniValue::Void
        }
    };
}

native_helper_notice!(native_helper_engine_initialized, "engine initialised");
native_helper_notice!(native_helper_home_page_loaded, "home page loaded");
native_helper_notice!(
    native_helper_home_page_interactive,
    "home page interactive"
);
fn native_helper_logged_out(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    eprintln!("[roblox] logged out");
    notify_logged_out();
    JniValue::Void
}
native_helper_notice!(native_helper_account_switched, "account switched");
native_helper_notice!(native_helper_lua_app_returned, "lua app returned");
native_helper_notice!(native_helper_restart_lua_app, "lua app restart requested");
native_helper_notice!(
    native_helper_scan_qr_code,
    "QR scan requested (no camera handler)"
);

fn native_helper_signed_up(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    eprintln!(
        "[roblox] signed up ({} bytes, not shown)",
        native_helper_string(vm, args, 0).len()
    );
    JniValue::Void
}

fn native_helper_streaming_status(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    eprintln!(
        "[roblox] game streaming status: {}",
        native_helper_string(vm, args, 0)
    );
    JniValue::Void
}

fn native_helper_screenshot_ready(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    eprintln!(
        "[roblox] screenshot ready: {}",
        native_helper_string(vm, args, 0)
    );
    JniValue::Void
}

fn native_helper_motion_listening(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    eprintln!(
        "[roblox] motion event listening: {}",
        native_helper_string(vm, args, 0)
    );
    JniValue::Void
}

fn native_helper_experience_stopped(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let seconds = match args.first() {
        Some(JniValue::Double(value)) => *value,
        _ => 0.0,
    };
    eprintln!("[roblox] experience stop ({seconds:.3} s)");
    JniValue::Void
}

fn native_helper_upgrade_status(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let status = match args.first() {
        Some(JniValue::Int(value)) => *value,
        _ => 0,
    };
    let flags = match args.get(1) {
        Some(JniValue::Int(value)) => *value,
        _ => 0,
    };
    eprintln!(
        "[roblox] app upgrade status {status}/{flags} {} {}",
        native_helper_string(vm, args, 2),
        native_helper_string(vm, args, 3)
    );
    JniValue::Void
}

fn native_helper_string(vm: &Vm, args: &[JniValue], index: usize) -> String {
    let Some(JniValue::Object(Some(object))) = args.get(index) else {
        return String::new();
    };
    let env = attached_thread_env(vm);
    match vm.object_value(&env, *object) {
        Ok(jnivm::ObjectValue::String(units)) => String::from_utf16_lossy(&units),
        _ => String::new(),
    }
}

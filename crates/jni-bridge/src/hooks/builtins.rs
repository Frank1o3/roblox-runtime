// Small Java-side behaviors used during the observed startup path.
use std::net::UdpSocket;
use std::path::Path;
use std::time::Instant;

static STARTUP_BOOTSTRAP: Mutex<Option<extern "C" fn()>> = Mutex::new(None);
static TEXT_BOX_INFO: OnceLock<Mutex<HashMap<jnivm::ObjectId, NativeTextBoxInfo>>> =
    OnceLock::new();
static MOTION_EVENTS: OnceLock<Mutex<HashMap<jnivm::ObjectId, MotionEventData>>> = OnceLock::new();
static KEY_EVENTS: OnceLock<Mutex<HashMap<jnivm::ObjectId, KeyEventData>>> = OnceLock::new();
static COOKIE_HOST_SINK: Mutex<Option<unsafe extern "C" fn(*const std::ffi::c_char)>> =
    Mutex::new(None);
static MESSAGEBUS_CONNECTION_HANDLES: OnceLock<Mutex<HashMap<jnivm::ObjectId, i64>>> =
    OnceLock::new();

pub(crate) fn set_cookie_host_sink(sink: Option<unsafe extern "C" fn(*const std::ffi::c_char)>) {
    *COOKIE_HOST_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = sink;
}

fn cookie_host_of(url: &str) -> &str {
    let start = url.find("://").map_or(0, |index| index + 3);
    let rest = &url[start..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let host_port = authority
        .rfind('@')
        .map_or(authority, |index| &authority[index + 1..]);
    match host_port.rfind(':') {
        Some(index) if !host_port.contains(']') => &host_port[..index],
        _ => host_port,
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MotionPointer {
    pub(crate) id: i32,
    pub(crate) x: f32,
    pub(crate) y: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct MotionEventData {
    pub(crate) device_id: i32,
    pub(crate) source: i32,
    pub(crate) action: i32,
    pub(crate) event_time: i64,
    pub(crate) down_time: i64,
    pub(crate) flags: i32,
    pub(crate) meta_state: i32,
    pub(crate) action_button: i32,
    pub(crate) button_state: i32,
    pub(crate) tool_type: i32,
    pub(crate) vscroll: f32,
    pub(crate) hscroll: f32,
    pub(crate) pointers: Vec<MotionPointer>,
}

impl MotionEventData {
    fn pointer_at(&self, index: i32) -> MotionPointer {
        if index >= 0
            && let Some(pointer) = self.pointers.get(index as usize)
        {
            return *pointer;
        }
        self.pointers.first().copied().unwrap_or(MotionPointer {
            id: 0,
            x: 0.0,
            y: 0.0,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KeyEventData {
    pub(crate) device_id: i32,
    pub(crate) source: i32,
    pub(crate) action: i32,
    pub(crate) event_time: i64,
    pub(crate) down_time: i64,
    pub(crate) flags: i32,
    pub(crate) meta_state: i32,
    pub(crate) modifiers: i32,
    pub(crate) repeat_count: i32,
    pub(crate) key_code: i32,
    pub(crate) scan_code: i32,
    pub(crate) unicode_char: i32,
}

pub(crate) fn insert_motion_event(object: jnivm::ObjectId, event: MotionEventData) {
    MOTION_EVENTS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(object, event);
}

pub(crate) fn remove_motion_event(object: jnivm::ObjectId) {
    if let Some(map) = MOTION_EVENTS.get() {
        map.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&object);
    }
}

pub(crate) fn insert_key_event(object: jnivm::ObjectId, event: KeyEventData) {
    KEY_EVENTS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(object, event);
}

pub(crate) fn remove_key_event(object: jnivm::ObjectId) {
    if let Some(map) = KEY_EVENTS.get() {
        map.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(&object);
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct NativeTextBoxInfo {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) font_size: f32,
    pub(crate) multiline: i32,
    pub(crate) x_alignment: i32,
    pub(crate) y_alignment: i32,
    pub(crate) text_color: i32,
    pub(crate) font: i32,
    pub(crate) text_input_type: i32,
    pub(crate) return_key_type: i32,
    pub(crate) manual_focus_release: i32,
    pub(crate) text_wrapped: i32,
    pub(crate) editable: i32,
    pub(crate) padding_left: f32,
    pub(crate) padding_top: f32,
    pub(crate) padding_right: f32,
    pub(crate) padding_bottom: f32,
}

/// Install the runtime-owned startup callback for the Rust VM's Java-side
/// `GameActivity.bootstrapTheApp()` hook.
pub fn set_startup_bootstrap(callback: extern "C" fn()) -> Result<(), &'static str> {
    let mut slot = STARTUP_BOOTSTRAP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if slot.is_some() {
        return Err("Rust JNI startup bootstrap is already installed");
    }
    *slot = Some(callback);
    Ok(())
}

pub(crate) fn override_startup_bootstrap(callback: Option<extern "C" fn()>) {
    *STARTUP_BOOTSTRAP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = callback;
}

fn install_builtin_methods(vm: &Vm) -> Result<(), String> {
    let experience_session = vm
        .register_class("com/roblox/client/game/ExperienceSession")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        experience_session,
        "shouldDisableExperienceIdleTimer",
        "()Z",
        experience_idle_timer_disabled,
    )?;

    let system = vm
        .register_class("java/lang/System")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        system,
        "identityHashCode",
        "(Ljava/lang/Object;)I",
        system_identity_hash_code,
    )?;

    let class = vm
        .register_class("java/lang/Class")
        .map_err(|error| error.to_string())?;
    install_instance_builtin(
        vm,
        class,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        class_get_class_loader,
    )?;

    let class_loader = vm
        .register_class("java/lang/ClassLoader")
        .map_err(|error| error.to_string())?;
    for method_name in ["findClass", "loadClass"] {
        install_instance_builtin(
            vm,
            class_loader,
            method_name,
            "(Ljava/lang/String;)Ljava/lang/Class;",
            class_loader_find_class,
        )?;
    }

    let locale = vm
        .register_class("com/roblox/engine/jni/locale/NativeLocaleJavaInterface")
        .map_err(|error| error.to_string())?;
    for method_name in ["getLocale", "getRobloxLocale", "getGameLocale"] {
        install_builtin(
            vm,
            locale,
            method_name,
            "()Ljava/lang/String;",
            locale_method,
        )?;
    }

    let user = vm
        .register_class("com/roblox/engine/jni/user/NativeUserJavaInterface")
        .map_err(|error| error.to_string())?;
    install_builtin(vm, user, "getUserId", "()J", user_id_hook)?;
    for (method_name, handler) in [
        ("getIsUnder13", user_under13_hook as jnivm::MethodHandler),
        ("getHasRobloxSubscription", user_subscription_hook),
    ] {
        install_builtin(vm, user, method_name, "()Z", handler)?;
    }
    install_builtin(vm, user, "getMembershipType", "()I", user_membership_hook)?;
    for (method_name, handler) in [
        ("getUsername", user_username_hook as jnivm::MethodHandler),
        ("getDisplayName", user_display_name_hook),
        ("getAlternateName", anonymous_user_string),
    ] {
        install_builtin(vm, user, method_name, "()Ljava/lang/String;", handler)?;
    }
    install_builtin(
        vm,
        user,
        "getPlatformName",
        "()Ljava/lang/String;",
        platform_name_string,
    )?;
    install_builtin(vm, user, "getTheme", "()Ljava/lang/String;", theme_string)?;

    let native_gl = vm
        .register_class("com/roblox/engine/jni/NativeGLJavaInterface")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        native_gl,
        "getDeviceStaticParams",
        "()Lcom/roblox/engine/jni/model/DeviceStaticParams;",
        device_static_params,
    )?;
    for (method_name, descriptor) in [
        (
            "showKeyboard",
            "(JZ[BLcom/roblox/engine/jni/model/NativeTextBoxInfo;)V",
        ),
        ("hideKeyboard", "()V"),
        (
            "promptNativePurchase",
            "(JLjava/lang/String;Ljava/lang/String;)V",
        ),
        ("promptNativePurchase", "(JLjava/lang/String;)V"),
        (
            "promptNativePurchaseWithPayload",
            "(JLjava/lang/String;Ljava/lang/String;)V",
        ),
        (
            "promptNativePurchaseWithPaymentSessionId",
            "(JLjava/lang/String;Ljava/lang/String;)V",
        ),
        (
            "promptNativePurchaseWithPaymentSessionId",
            "(JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        ),
        ("exitGameWithError", "(I)V"),
        ("gameDidLeave", "()V"),
        ("onAppShellReloadNeeded", "()V"),
        ("listenToMotionEvents", "(Ljava/lang/String;)V"),
        ("screenOrientationChanged", "(I)V"),
        (
            "openNativeOverlay",
            "(Ljava/lang/String;Ljava/lang/String;)V",
        ),
        (
            "onDataModelNotificationCallback",
            "(Ljava/lang/String;Ljava/lang/String;)V",
        ),
        ("onLuaTextBoxChangedCallback", "(Ljava/lang/String;)V"),
        ("onLuaTextBoxPropertyChangedCallback", "()V"),
        (
            "onAppBridgeNotification",
            "(Ljava/lang/String;Ljava/lang/String;)V",
        ),
        ("onExtendedAnalyticsRecvCallback", "([BI)V"),
        ("saveImageToAlbum", "(Ljava/lang/String;)V"),
        ("onVrSessionStateUpdate", "(I)V"),
        ("getWebViewUserAgent", "()V"),
        ("getMobileAdvertisingId", "()V"),
    ] {
        install_builtin(vm, native_gl, method_name, descriptor, reporter_noop)?;
    }
    install_builtin(
        vm,
        native_gl,
        "promptNativePurchaseWithContext",
        "(JLjava/lang/String;Lcom/roblox/engine/jni/autovalue/NativePurchaseContext;)V",
        native_purchase_unavailable,
    )?;
    install_builtin(
        vm,
        native_gl,
        "gameLoadedCallback",
        "(J)V",
        native_helper_game_loaded,
    )?;

    let media_codec = vm
        .register_class("com/roblox/engine/jni/video/MediaCodecInfoUtils")
        .map_err(|error| error.to_string())?;
    let _video_codec = vm
        .register_class("com/roblox/engine/jni/video/VideoCodecCapability")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        media_codec,
        "getVideoCodecs",
        "()[Lcom/roblox/engine/jni/video/VideoCodecCapability;",
        empty_video_codecs,
    )?;
    install_builtin(
        vm,
        media_codec,
        "hevcHardwareEncodingSupported",
        "(III)Z",
        no_hardware_codec,
    )?;

    let local_storage = vm
        .register_class("com/roblox/client/LocalStorageManager")
        .map_err(|error| error.to_string())?;
    install_instance_builtin(
        vm,
        local_storage,
        "getAllocatableBytes",
        "()J",
        local_storage_allocatable_bytes,
    )?;

    let network_utils = vm
        .register_class("com/roblox/engine/jni/util/NetworkUtils")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        network_utils,
        "getPublicIPv4Addresseses",
        "()Ljava/lang/String;",
        network_ipv4_address,
    )?;

    let logging = vm
        .register_class("com/roblox/universalapp/logging/LoggingProtocol")
        .map_err(|error| error.to_string())?;
    install_builtin(vm, logging, "getProcessTimestamp", "()J", process_timestamp)?;

    let reporter = vm
        .register_class("com/roblox/engine/jni/reporter/SessionReporterJavaInterface")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        reporter,
        "getFilesDir",
        "()Ljava/lang/String;",
        reporter_files_dir,
    )?;
    for method_name in [
        "getAppVersion",
        "getLastLoggedInUser",
        "getLastLoggedInUserId",
    ] {
        install_builtin(
            vm,
            reporter,
            method_name,
            "()Ljava/lang/String;",
            reporter_empty_string,
        )?;
    }
    install_builtin(
        vm,
        reporter,
        "sendSessionReport",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        reporter_noop,
    )?;
    install_builtin(
        vm,
        reporter,
        "setEventTrackingGoogleAnalytics",
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;J)V",
        reporter_noop,
    )?;

    // The current experimental trace reaches an Activity through an unknown
    // Java reference, so GetObjectClass reports `Invalid`. Keep the same
    // minimal context answers the C++ Activity hooks provide, allowing the
    // startup path to obtain Resources and display density even before the
    // cross-VM object bridge is implemented.
    let invalid = vm
        .register_class("Invalid")
        .map_err(|error| error.to_string())?;
    install_instance_builtin(
        vm,
        invalid,
        "getResources",
        "()Landroid/content/res/Resources;",
        invalid_get_resources,
    )?;
    install_instance_builtin(
        vm,
        invalid,
        "getDisplayMetrics",
        "()Landroid/util/DisplayMetrics;",
        invalid_get_display_metrics,
    )?;
    install_instance_builtin(
        vm,
        invalid,
        "getNativeHelper",
        "()Lcom/roblox/client/startup/NativeHelper;",
        invalid_get_native_helper,
    )?;
    install_instance_builtin(
        vm,
        invalid,
        "run",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        reporter_noop,
    )?;
    install_instance_builtin(vm, invalid, "run", "(Ljava/lang/String;)V", reporter_noop)?;
    install_instance_builtin(vm, invalid, "bootstrapTheApp", "()V", invalid_bootstrap)?;

    // GameActivity is the object the runtime supplies to
    // initializeNativeCode. The backend constructs it in this VM, so these
    // same startup answers must also be available under its real class instead
    // of relying only on the Invalid fallback.
    let game_activity = vm
        .register_class("com/google/androidgamesdk/GameActivity")
        .map_err(|error| error.to_string())?;
    install_instance_builtin(
        vm,
        game_activity,
        "getResources",
        "()Landroid/content/res/Resources;",
        invalid_get_resources,
    )?;
    install_instance_builtin(
        vm,
        game_activity,
        "getDisplayMetrics",
        "()Landroid/util/DisplayMetrics;",
        invalid_get_display_metrics,
    )?;
    install_instance_builtin(
        vm,
        game_activity,
        "getNativeHelper",
        "()Lcom/roblox/client/startup/NativeHelper;",
        invalid_get_native_helper,
    )?;
    install_instance_builtin(
        vm,
        game_activity,
        "bootstrapTheApp",
        "()V",
        invalid_bootstrap,
    )?;
    install_instance_builtin(vm, game_activity, "finish", "()V", reporter_noop)?;
    install_instance_builtin(
        vm,
        game_activity,
        "setImeEditorInfoFields",
        "(III)V",
        reporter_noop,
    )?;
    install_instance_builtin(vm, game_activity, "setWindowFlags", "(II)V", reporter_noop)?;
    vm.register_class("androidx/core/graphics/Insets")
        .map_err(|error| error.to_string())?;
    let insets = vm
        .find_or_define_class("androidx/core/graphics/Insets")
        .map_err(|error| error.to_string())?;
    for name in ["left", "top", "right", "bottom"] {
        vm.register_field(insets, name, "I", false)
            .map_err(|error| error.to_string())?;
    }
    install_instance_builtin(
        vm,
        game_activity,
        "getWindowInsets",
        "(I)Landroidx/core/graphics/Insets;",
        zero_insets,
    )?;
    install_instance_builtin(
        vm,
        game_activity,
        "getWaterfallInsets",
        "()Landroidx/core/graphics/Insets;",
        zero_insets,
    )?;

    for class_name in [
        "android/content/res/AssetManager",
        "android/content/res/Configuration",
    ] {
        vm.register_class(class_name)
            .map_err(|error| error.to_string())?;
    }

    let configuration = vm
        .find_or_define_class("android/content/res/Configuration")
        .map_err(|error| error.to_string())?;
    for (name, descriptor) in [
        ("colorMode", "I"),
        ("densityDpi", "I"),
        ("fontScale", "F"),
        ("fontWeightAdjustment", "I"),
        ("hardKeyboardHidden", "I"),
        ("keyboard", "I"),
        ("keyboardHidden", "I"),
        ("mcc", "I"),
        ("mnc", "I"),
        ("navigation", "I"),
        ("navigationHidden", "I"),
        ("orientation", "I"),
        ("screenHeightDp", "I"),
        ("screenLayout", "I"),
        ("screenWidthDp", "I"),
        ("smallestScreenWidthDp", "I"),
        ("touchscreen", "I"),
        ("uiMode", "I"),
    ] {
        vm.register_field(configuration, name, descriptor, false)
            .map_err(|error| error.to_string())?;
    }
    install_instance_builtin(
        vm,
        configuration,
        "getLocales",
        "()Landroid/os/LocaleList;",
        configuration_get_locales,
    )?;

    let locale_list = vm
        .register_class("android/os/LocaleList")
        .map_err(|error| error.to_string())?;
    install_instance_builtin(vm, locale_list, "size", "()I", locale_list_size)?;
    install_instance_builtin(vm, locale_list, "isEmpty", "()Z", locale_list_is_empty)?;
    install_instance_builtin(
        vm,
        locale_list,
        "get",
        "(I)Ljava/util/Locale;",
        locale_list_get,
    )?;

    let locale = vm
        .register_class("java/util/Locale")
        .map_err(|error| error.to_string())?;
    for (method_name, handler) in [
        ("getLanguage", locale_language as jnivm::MethodHandler),
        ("getCountry", locale_country),
        ("getScript", locale_empty_string),
        ("getVariant", locale_empty_string),
        ("toString", locale_to_string),
    ] {
        install_instance_builtin(vm, locale, method_name, "()Ljava/lang/String;", handler)?;
    }

    let insets_type = vm
        .register_class("androidx/core/view/WindowInsetsCompat$Type")
        .map_err(|error| error.to_string())?;
    for (method_name, handler) in [
        ("captionBar", inset_caption_bar as jnivm::MethodHandler),
        ("displayCutout", inset_display_cutout),
        ("ime", inset_ime),
        ("mandatorySystemGestures", inset_mandatory_gestures),
        ("navigationBars", inset_navigation_bars),
        ("statusBars", inset_status_bars),
        ("systemBars", inset_system_bars),
        ("systemGestures", inset_system_gestures),
        ("tappableElement", inset_tappable_element),
    ] {
        let method = vm
            .register_method(insets_type, method_name, "()I", true)
            .map_err(|error| error.to_string())?;
        vm.install_method_handler(method, handler)
            .map_err(|error| error.to_string())?;
    }

    let resources = vm
        .register_class("android/content/res/Resources")
        .map_err(|error| error.to_string())?;
    install_instance_builtin(
        vm,
        resources,
        "getDisplayMetrics",
        "()Landroid/util/DisplayMetrics;",
        invalid_get_display_metrics,
    )?;

    let native_helper = vm
        .register_class("com/roblox/client/startup/NativeHelper")
        .map_err(|error| error.to_string())?;
    for (method_name, descriptor, handler) in [
        (
            "gameActivity_onFlagsFailed",
            "()V",
            native_helper_flags_failed as jnivm::MethodHandler,
        ),
        (
            "gameActivity_onFlagsLoaded",
            "(Ljava/nio/ByteBuffer;)V",
            native_helper_flags_loaded,
        ),
        (
            "gameActivity_getShellFlagKeys",
            "()[Ljava/lang/String;",
            native_helper_shell_flag_keys,
        ),
        (
            "gameActivity_onAppReady",
            "(Ljava/lang/String;)V",
            native_helper_app_ready,
        ),
        (
            "gameActivity_onExperienceStart",
            "()V",
            native_helper_experience_start,
        ),
        (
            "gameActivity_onGameLoaded",
            "(J)V",
            native_helper_game_loaded,
        ),
        (
            "gameActivity_onLuaTextBoxChanged",
            "(Ljava/lang/String;)V",
            native_helper_lua_text_box_changed,
        ),
        (
            "gameActivity_onLuaTextBoxPropertyChanged",
            "()V",
            native_helper_lua_text_box_property_changed,
        ),
        (
            "gameActivity_onDidLogInReceived",
            "(Ljava/lang/String;)V",
            native_helper_logged_in,
        ),
        (
            "gameActivity_onScreenOrientationChanged",
            "(IZ)V",
            native_helper_orientation_changed,
        ),
        (
            "gameActivity_onEngineInitialized",
            "()V",
            native_helper_engine_initialized,
        ),
        (
            "gameActivity_onHomePageLoaded",
            "()V",
            native_helper_home_page_loaded,
        ),
        (
            "gameActivity_onHomePageInteractive",
            "()V",
            native_helper_home_page_interactive,
        ),
        (
            "gameActivity_onDidLogOutReceived",
            "()V",
            native_helper_logged_out,
        ),
        (
            "gameActivity_onDidSwitchAccountReceived",
            "()V",
            native_helper_account_switched,
        ),
        (
            "gameActivity_onLuaAppDidReturn",
            "()V",
            native_helper_lua_app_returned,
        ),
        (
            "gameActivity_onRestartLuaApp",
            "()V",
            native_helper_restart_lua_app,
        ),
        (
            "gameActivity_onScanQrCode",
            "()V",
            native_helper_scan_qr_code,
        ),
        (
            "gameActivity_onDidSignUp",
            "(Ljava/lang/String;)V",
            native_helper_signed_up,
        ),
        (
            "gameActivity_onGameStreamingStatusChanged",
            "(Ljava/lang/String;)V",
            native_helper_streaming_status,
        ),
        (
            "gameActivity_onScreenshotReady",
            "(Ljava/lang/String;)V",
            native_helper_screenshot_ready,
        ),
        (
            "gameActivity_onMotionEventListening",
            "(Ljava/lang/String;)V",
            native_helper_motion_listening,
        ),
        (
            "gameActivity_onExperienceStop",
            "(D)V",
            native_helper_experience_stopped,
        ),
        (
            "gameActivity_setAppUpgradeStatus",
            "(IILjava/lang/String;Ljava/lang/String;)V",
            native_helper_upgrade_status,
        ),
        (
            "gameActivity_showKeyboard",
            "(JZ[BLcom/roblox/engine/jni/model/NativeTextBoxInfo;)V",
            native_helper_show_keyboard,
        ),
        (
            "gameActivity_hideKeyboard",
            "()V",
            native_helper_hide_keyboard,
        ),
    ] {
        install_instance_builtin(vm, native_helper, method_name, descriptor, handler)?;
    }
    install_native_text_box_info(vm)?;

    // This APK method is a static Kotlin callback. The Android version removes
    // a matching pending OTA promotion and records telemetry; this desktop
    // runtime has no Android OTA state or telemetry owner, so it accepts the
    // notification without mutating unrelated runtime state.
    let ota_config = vm
        .register_class("com/roblox/client/scheduledwork/OtaConfigHandler")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        ota_config,
        "onPatchLoadedFromNative",
        "(Ljava/lang/String;JJ)V",
        native_helper_ota_patch_loaded,
    )?;

    // Register the Java classes and fields backed by values above so these
    // intentional implementations do not surface as placeholder lookups.
    let string_class = vm
        .register_class("java/lang/String")
        .map_err(|error| error.to_string())?;
    install_instance_builtin(
        vm,
        string_class,
        "getBytes",
        "(Ljava/lang/String;)[B",
        java_string_get_bytes,
    )?;
    let java_object = vm
        .register_class("java/lang/Object")
        .map_err(|error| error.to_string())?;
    let _ = java_object;
    let byte_buffer = vm
        .register_class("java/nio/ByteBuffer")
        .map_err(|error| error.to_string())?;
    let _ = byte_buffer;
    let device_static_params_class = vm
        .register_class("com/roblox/engine/jni/model/DeviceStaticParams")
        .map_err(|error| error.to_string())?;
    for (name, descriptor) in [
        ("osVersion", "Ljava/lang/String;"),
        ("deviceName", "Ljava/lang/String;"),
        ("appVersion", "Ljava/lang/String;"),
        ("manufacturer", "Ljava/lang/String;"),
        ("deviceSku", "Ljava/lang/String;"),
        ("appBuildVariant", "Ljava/lang/String;"),
        ("socModel", "Ljava/lang/String;"),
        ("cpu64Bit", "Z"),
    ] {
        vm.register_field(device_static_params_class, name, descriptor, false)
            .map_err(|error| error.to_string())?;
    }
    let display_metrics = vm
        .register_class("android/util/DisplayMetrics")
        .map_err(|error| error.to_string())?;
    vm.register_field(display_metrics, "density", "F", false)
        .map_err(|error| error.to_string())?;

    let text_state = vm
        .register_class("com/google/androidgamesdk/gametextinput/State")
        .map_err(|error| error.to_string())?;
    for (name, descriptor) in [
        ("text", "Ljava/lang/String;"),
        ("selectionStart", "I"),
        ("selectionEnd", "I"),
        ("composingRegionStart", "I"),
        ("composingRegionEnd", "I"),
    ] {
        vm.register_field(text_state, name, descriptor, false)
            .map_err(|error| error.to_string())?;
    }
    for class_name in [
        "com/google/androidgamesdk/gametextinput/InputConnection",
        "InputConnection",
    ] {
        let input_connection = vm
            .register_class(class_name)
            .map_err(|error| error.to_string())?;
        install_instance_builtin(
            vm,
            input_connection,
            "setState",
            "(Lcom/google/androidgamesdk/gametextinput/State;)V",
            input_connection_set_state,
        )?;
        install_instance_builtin(
            vm,
            input_connection,
            "setSoftKeyboardActive",
            "(ZI)V",
            input_connection_set_soft_keyboard_active,
        )?;
        install_instance_builtin(
            vm,
            input_connection,
            "restartInput",
            "()V",
            input_connection_restart_input,
        )?;
    }

    let message_bus = vm
        .register_class("com/roblox/universalapp/messagebus/MessageBus")
        .map_err(|error| error.to_string())?;
    for (name, descriptor) in [
        (
            "getMessageId",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        ),
        (
            "subscribeRaw",
            "(Ljava/lang/String;Lcom/roblox/universalapp/messagebus/RawCallback;)V",
        ),
        (
            "setRequestHandlerAsyncRaw",
            "(Ljava/lang/String;Ljava/lang/String;Lcom/roblox/universalapp/messagebus/RequestHandlerAsyncRaw;)V",
        ),
        (
            "callResponseHandlerRaw",
            "(Ljava/lang/String;Ljava/lang/String;)V",
        ),
        (
            "publishProtocolMethodResponseRaw",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;)V",
        ),
    ] {
        register_unhandled_static(vm, message_bus, name, descriptor)?;
    }

    let raw_callback = vm
        .register_class("com/roblox/universalapp/messagebus/RawCallback")
        .map_err(|error| error.to_string())?;
    register_unhandled_instance(vm, raw_callback, "run", "(Ljava/lang/String;)V")?;

    for name in [
        "com/roblox/universalapp/messagebus/RequestHandlerAsyncRaw",
        "RequestHandlerAsyncRaw",
    ] {
        let async_raw = vm.register_class(name).map_err(|error| error.to_string())?;
        register_unhandled_instance(
            vm,
            async_raw,
            "run",
            "(Ljava/lang/String;Ljava/lang/String;)V",
        )?;
    }

    let cookie_handler = vm
        .register_class("com/roblox/universalapp/cookie/JNICookieProtocol$OnSetCookieHandler")
        .map_err(|e| e.to_string())?;
    install_instance_builtin(
        vm,
        cookie_handler,
        "onSetCookie",
        "([Ljava/lang/String;Ljava/lang/String;)V",
        on_set_cookie_handler,
    )?;

    vm.register_class("android/view/Surface")
        .map_err(|e| e.to_string())?;
    // AGDK resolves these accessors while registering GameActivity and invokes
    // them on Rust-owned event objects built in `game_activity`.
    let motion = vm
        .register_class("android/view/MotionEvent")
        .map_err(|e| e.to_string())?;
    for (name, descriptor, handler) in [
        (
            "getDeviceId",
            "()I",
            motion_get_device_id as jnivm::MethodHandler,
        ),
        ("getSource", "()I", motion_get_source),
        ("getAction", "()I", motion_get_action),
        ("getEventTime", "()J", motion_get_event_time),
        ("getDownTime", "()J", motion_get_down_time),
        ("getFlags", "()I", motion_get_flags),
        ("getMetaState", "()I", motion_get_meta_state),
        ("getActionButton", "()I", motion_get_action_button),
        ("getButtonState", "()I", motion_get_button_state),
        ("getClassification", "()I", motion_zero_int),
        ("getEdgeFlags", "()I", motion_zero_int),
        ("getHistorySize", "()I", motion_zero_int),
        ("getHistoricalEventTime", "(I)J", motion_get_event_time),
        ("getPointerCount", "()I", motion_get_pointer_count),
        ("getPointerId", "(I)I", motion_get_pointer_id),
        ("getToolType", "(I)I", motion_get_tool_type),
        ("getRawX", "(I)F", motion_get_raw_x),
        ("getRawY", "(I)F", motion_get_raw_y),
        ("getXPrecision", "()F", motion_one_float),
        ("getYPrecision", "()F", motion_one_float),
        ("getAxisValue", "(II)F", motion_get_axis_value),
        ("getHistoricalAxisValue", "(III)F", motion_zero_float),
    ] {
        install_instance_builtin(vm, motion, name, descriptor, handler)?;
    }
    let key = vm
        .register_class("android/view/KeyEvent")
        .map_err(|e| e.to_string())?;
    for (name, descriptor, handler) in [
        (
            "getDeviceId",
            "()I",
            key_get_device_id as jnivm::MethodHandler,
        ),
        ("getSource", "()I", key_get_source),
        ("getAction", "()I", key_get_action),
        ("getEventTime", "()J", key_get_event_time),
        ("getDownTime", "()J", key_get_down_time),
        ("getFlags", "()I", key_get_flags),
        ("getMetaState", "()I", key_get_meta_state),
        ("getModifiers", "()I", key_get_modifiers),
        ("getRepeatCount", "()I", key_get_repeat_count),
        ("getKeyCode", "()I", key_get_key_code),
        ("getScanCode", "()I", key_get_scan_code),
        ("getUnicodeChar", "()I", key_get_unicode_char),
    ] {
        install_instance_builtin(vm, key, name, descriptor, handler)?;
    }

    install_platform_methods(vm)?;
    install_init_params_classes(vm)?;
    install_fmod_methods(vm)?;
    install_audio_methods(vm)?;
    install_flags_methods(vm)?;
    install_system_dialog_singleton(vm)?;
    install_system_dialog_methods(vm)?;
    install_system_theme(vm)?;
    install_android_build(vm)?;
    install_android_debug(vm)?;
    install_quote_interface(vm)?;
    install_native_purchase_context(vm)?;

    // Startup resolves these Java types but the observed path makes no member
    // calls on them. Register their identities; method behavior remains
    // unresolved until a call or a reference implementation is available.
    for class_name in [
        "com/snapchat/djinni/NativeObjectManager",
        "com/roblox/audio/AppRtcDeviceWrapper",
        "org/fmod/MediaCodec",
        "com/roblox/engine/jni/memstorage/Connection",
        "com/roblox/universalapp/messagebus/Connection",
        "com/roblox/client/flags/FlagJniInterface",
        "com/roblox/engine/jni/NativeSettingsInterface",
        "com/roblox/client/JNIAAssetManagerSetup",
        "com/roblox/client/startup/MainGameActivity",
        "com/roblox/universalapp/activitylifecyclecallbacks/JNIActivityLifecycleCallbacks",
        "com/roblox/protocols/webview/WebViewProtocol",
        "com/roblox/engine/jni/NativeInputInterface",
        "[Ljava/lang/String;",
    ] {
        vm.register_class(class_name)
            .map_err(|error| error.to_string())?;
    }

    // roblox-runtime keeps the native pointer returned by this factory with the
    // Connection object. Install the constructor in the Rust VM so each webview
    // subscription creates its wrapper in the same VM.
    let connection = vm
        .find_or_define_class("com/roblox/universalapp/messagebus/Connection")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        connection,
        "<init>",
        "(J)Lcom/roblox/universalapp/messagebus/Connection;",
        messagebus_connection_init,
    )?;
    // roblox-runtime registers the factory with a Class receiver, while the engine
    // lookup observed in rusty-blox does not expose whether it asks for the
    // static or instance method table. Support both JNI lookup forms.
    install_instance_builtin(
        vm,
        connection,
        "<init>",
        "(J)Lcom/roblox/universalapp/messagebus/Connection;",
        messagebus_connection_init,
    )?;

    Ok(())
}

fn install_native_purchase_context(vm: &Vm) -> Result<(), String> {
    let class = vm
        .register_class("com/roblox/engine/jni/autovalue/NativePurchaseContext")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        class,
        "create",
        "(Ljava/lang/String;Ljava/lang/String;Z)Lcom/roblox/engine/jni/autovalue/NativePurchaseContext;",
        native_purchase_context_create,
    )
}

fn native_purchase_context_create(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    new_opaque_local(vm, "com/roblox/engine/jni/autovalue/NativePurchaseContext")
}

fn native_purchase_unavailable(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    eprintln!("[jnivm] native purchase requested, but no purchase provider is configured");
    JniValue::Void
}

fn native_helper_ota_patch_loaded(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Void
}

fn messagebus_connection_init(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let Some(JniValue::Long(native_handle)) = args.first() else {
        eprintln!("[jnivm] MessageBus Connection factory received no native handle");
        return JniValue::Object(None);
    };
    let Ok(class) = vm.find_or_define_class("com/roblox/universalapp/messagebus/Connection") else {
        return JniValue::Object(None);
    };
    let env = attached_thread_env(vm);
    match vm.new_local_object(&env, class, jnivm::ObjectValue::Opaque) {
        Ok(connection) => {
            MESSAGEBUS_CONNECTION_HANDLES
                .get_or_init(|| Mutex::new(HashMap::new()))
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .insert(connection, *native_handle);
            JniValue::Object(Some(connection))
        }
        Err(error) => {
            eprintln!("[jnivm] could not create MessageBus Connection: {error}");
            JniValue::Object(None)
        }
    }
}

fn system_identity_hash_code(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    match args.first() {
        Some(JniValue::Object(Some(object))) => {
            let bits = object.raw();
            JniValue::Int((bits ^ (bits >> 32)) as i32)
        }
        Some(JniValue::Object(None)) | None => JniValue::Int(0),
        _ => JniValue::Int(0),
    }
}

/// The APK's Kotlin `PlatformSystemDialogHandler` is an object singleton.
/// Keep its observed `INSTANCE` field non-null; dialog behavior is not modeled
/// here.
fn install_system_dialog_singleton(vm: &Vm) -> Result<(), String> {
    const CLASS_NAME: &str = "com/roblox/protocols/systemdialog/PlatformSystemDialogHandler";
    let class = vm
        .register_class(CLASS_NAME)
        .map_err(|error| error.to_string())?;
    let field = vm
        .register_field(
            class,
            "INSTANCE",
            "Lcom/roblox/protocols/systemdialog/PlatformSystemDialogHandler;",
            true,
        )
        .map_err(|error| error.to_string())?;
    let env = attached_thread_env(vm);
    let local_instance = vm
        .new_local_object(&env, class, jnivm::ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    let instance = vm
        .new_global_ref(&env, local_instance)
        .map_err(|error| error.to_string())?;
    vm.set_field_value(field, None, JniValue::Object(Some(instance)))
        .map_err(|error| error.to_string())
}

fn install_system_dialog_methods(vm: &Vm) -> Result<(), String> {
    const INTERFACE: &str =
        "com/roblox/protocols/systemdialogplatforminterface/generated/IPlatformSystemDialogHandler";
    const PROXY: &str = "com/roblox/protocols/systemdialogplatforminterface/generated/IPlatformSystemDialogHandler$CppProxy";
    const REQUEST: &str =
        "com/roblox/protocols/systemdialogplatforminterface/generated/SystemDialogRequest";
    const CALLBACK: &str =
        "com/roblox/protocols/systemdialogplatforminterface/generated/ISystemDialogCallback";

    let interface = vm
        .register_class(INTERFACE)
        .map_err(|error| error.to_string())?;
    install_instance_builtin(vm, interface, "isAvailable", "()Z", system_ui_unavailable)?;
    install_instance_builtin(
        vm,
        interface,
        "open",
        &format!("(L{REQUEST};L{CALLBACK};)J"),
        system_dialog_open_unavailable,
    )?;
    install_instance_builtin(vm, interface, "dismiss", "(J)V", reporter_noop)?;
    install_instance_builtin(vm, interface, "dismissAll", "()V", reporter_noop)?;

    let proxy = vm
        .register_class(PROXY)
        .map_err(|error| error.to_string())?;
    vm.register_field(proxy, "nativeRef", "J", false)
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        proxy,
        "<init>",
        &format!("(J)L{PROXY};"),
        system_dialog_proxy_init,
    )?;
    vm.register_class(REQUEST)
        .map_err(|error| error.to_string())?;
    vm.register_class(CALLBACK)
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn install_system_theme(vm: &Vm) -> Result<(), String> {
    let class = vm
        .register_class("com/roblox/universalapp/systemtheme/SystemThemeProtocol")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        class,
        "isSystemThemeAvailable",
        "()Z",
        system_ui_unavailable,
    )
}

fn install_android_build(vm: &Vm) -> Result<(), String> {
    let class = vm
        .register_class("android/os/Build")
        .map_err(|error| error.to_string())?;
    let env = attached_thread_env(vm);
    let profile = std::env::var("RBX_RUNTIME_DEVICE_PROFILE")
        .unwrap_or_else(|_| "pc-windows-11".to_owned())
        .trim()
        .to_ascii_lowercase();
    let (model, device, product) = match profile.as_str() {
        "roblox-app" | "app" | "roblox" | "android-tablet" | "android" | "tablet" => {
            ("roblox-runtime", "roblox-runtime", "roblox-runtime")
        }
        _ => ("Windows 11 PC", "roblox_pc", "roblox_pc"),
    };
    let fields = [
        ("BRAND", "roblox-runtime"),
        ("MANUFACTURER", "roblox-runtime"),
        ("MODEL", model),
        ("DEVICE", device),
        ("PRODUCT", product),
        ("BOARD", "roblox-runtime"),
        ("BOOTLOADER", "roblox-runtime"),
        ("FINGERPRINT", "roblox-runtime"),
        ("HARDWARE", "roblox-runtime"),
        ("TAGS", "roblox-runtime"),
        ("USER", "roblox-runtime"),
    ];
    for (name, value) in fields {
        let field = vm
            .register_field(class, name, "Ljava/lang/String;", true)
            .map_err(|error| error.to_string())?;
        let JniValue::Object(Some(value)) = java_string(vm, value, "Build") else {
            return Err(format!("could not allocate android/os/Build.{name}"));
        };
        let value = vm
            .new_global_ref(&env, value)
            .map_err(|error| error.to_string())?;
        vm.set_field_value(field, None, JniValue::Object(Some(value)))
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn install_android_debug(vm: &Vm) -> Result<(), String> {
    let class = vm
        .register_class("android/os/Debug")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        class,
        "isDebuggerConnected",
        "()Z",
        android_debugger_connected,
    )
}

fn android_debugger_connected(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    // The client has no Android JDWP debugger attached to this host process.
    JniValue::Boolean(false)
}

fn install_quote_interface(vm: &Vm) -> Result<(), String> {
    let class = vm
        .register_class("com/roblox/engine/jni/NativeQuoteInterface")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        class,
        "requestResponse",
        "([B)[B",
        quote_request_unavailable,
    )
}

fn install_native_text_box_info(vm: &Vm) -> Result<(), String> {
    let class = vm
        .register_class("com/roblox/engine/jni/model/NativeTextBoxInfo")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        class,
        "<init>",
        "(FFFFFZIIIIIIZZZ)Lcom/roblox/engine/jni/model/NativeTextBoxInfo;",
        native_text_box_info_init,
    )?;
    install_builtin(
        vm,
        class,
        "<init>",
        "(FFFFFZIIIIIIZZZFFFF)Lcom/roblox/engine/jni/model/NativeTextBoxInfo;",
        native_text_box_info_init,
    )
}

fn system_ui_unavailable(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Boolean(false)
}

fn system_dialog_open_unavailable(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Long(0)
}

fn quote_request_unavailable(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    // This runtime has no quote-response service; preserve the JNI null
    // default that the previous no-handler path returned.
    JniValue::Object(None)
}

fn native_text_box_info_init(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let Some(info) = NativeTextBoxInfo::from_args(args) else {
        eprintln!("[jnivm] NativeTextBoxInfo constructor received invalid arguments");
        return JniValue::Object(None);
    };
    let env = attached_thread_env(vm);
    let Ok(class) = vm.find_or_define_class("com/roblox/engine/jni/model/NativeTextBoxInfo") else {
        return JniValue::Object(None);
    };
    let Ok(object) = vm.new_local_object(&env, class, jnivm::ObjectValue::Opaque) else {
        return JniValue::Object(None);
    };
    TEXT_BOX_INFO
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(object, info);
    textbox_last_built(info);
    JniValue::Object(Some(object))
}

fn java_string_get_bytes(
    vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let Some(receiver) = receiver else {
        return JniValue::Object(None);
    };
    let Some(JniValue::Object(Some(charset_object))) = args.first() else {
        return JniValue::Object(None);
    };
    let env = attached_thread_env(vm);
    let Ok(jnivm::ObjectValue::String(units)) = vm.object_value(&env, receiver) else {
        return JniValue::Object(None);
    };
    let Ok(jnivm::ObjectValue::String(charset_units)) = vm.object_value(&env, *charset_object)
    else {
        return JniValue::Object(None);
    };
    let charset = String::from_utf16_lossy(&charset_units);
    let Some(bytes) = encode_java_string(&units, &charset) else {
        eprintln!("[jnivm] String.getBytes received unsupported charset {charset:?}");
        return JniValue::Object(None);
    };
    let Ok(array_class) = vm.find_or_define_class("[B") else {
        return JniValue::Object(None);
    };
    match vm.new_local_object(
        &env,
        array_class,
        jnivm::ObjectValue::ByteArray(bytes.into_iter().map(|byte| byte as i8).collect()),
    ) {
        Ok(array) => JniValue::Object(Some(array)),
        Err(error) => {
            eprintln!("[jnivm] String.getBytes could not allocate its byte array: {error}");
            JniValue::Object(None)
        }
    }
}

fn encode_java_string(units: &[u16], charset: &str) -> Option<Vec<u8>> {
    let normalized = charset
        .trim()
        .to_ascii_uppercase()
        .replace(['-', '_'], "");
    match normalized.as_str() {
        "UTF8" => Some(String::from_utf16_lossy(units).into_bytes()),
        "USASCII" | "ASCII" => Some(
            char::decode_utf16(units.iter().copied())
                .map(|character| match character {
                    Ok(character) if character.is_ascii() => character as u8,
                    _ => b'?',
                })
                .collect(),
        ),
        "ISO88591" | "LATIN1" => Some(
            char::decode_utf16(units.iter().copied())
                .map(|character| match character {
                    Ok(character) if (character as u32) <= u8::MAX as u32 => character as u8,
                    _ => b'?',
                })
                .collect(),
        ),
        "UTF16" => {
            let mut bytes = Vec::with_capacity((units.len() + 1) * 2);
            bytes.extend_from_slice(&[0xfe, 0xff]);
            bytes.extend(units.iter().flat_map(|unit| unit.to_be_bytes()));
            Some(bytes)
        }
        "UTF16BE" => Some(units.iter().flat_map(|unit| unit.to_be_bytes()).collect()),
        "UTF16LE" => Some(units.iter().flat_map(|unit| unit.to_le_bytes()).collect()),
        _ => None,
    }
}

pub(crate) fn take_native_text_box_info(object: jnivm::ObjectId) -> Option<NativeTextBoxInfo> {
    TEXT_BOX_INFO
        .get()?
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .remove(&object)
}

fn input_connection_set_state(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let Some(JniValue::Object(Some(state))) = args.first() else {
        return JniValue::Void;
    };
    let Ok(class) = vm.find_class("com/google/androidgamesdk/gametextinput/State") else {
        return JniValue::Void;
    };
    let field = |name, descriptor| vm.find_field(class, name, descriptor, false).ok();
    let text = field("text", "Ljava/lang/String;")
        .and_then(|field| vm.field_value(field, Some(*state)).ok())
        .and_then(|value| match value {
            JniValue::Object(Some(object)) => {
                let env = attached_thread_env(vm);
                match vm.object_value(&env, object).ok()? {
                    jnivm::ObjectValue::String(units) => Some(String::from_utf16_lossy(&units)),
                    _ => None,
                }
            }
            _ => None,
        })
        .unwrap_or_default();
    let integer = |name| {
        field(name, "I")
            .and_then(|field| vm.field_value(field, Some(*state)).ok())
            .and_then(|value| match value {
                JniValue::Int(value) => Some(value),
                _ => None,
            })
            .unwrap_or_default()
    };
    crate::game_activity::update_ime_state(
        text,
        integer("selectionStart"),
        integer("selectionEnd"),
        integer("composingRegionStart"),
        integer("composingRegionEnd"),
    );
    JniValue::Void
}

fn input_connection_set_soft_keyboard_active(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let active = matches!(args.first(), Some(JniValue::Boolean(true)));
    let flags = match args.get(1) {
        Some(JniValue::Int(flags)) => *flags,
        _ => 0,
    };
    crate::game_activity::set_ime_soft_keyboard_active(active, flags);
    JniValue::Void
}

fn input_connection_restart_input(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    crate::game_activity::restart_ime_input();
    JniValue::Void
}

impl NativeTextBoxInfo {
    fn from_args(args: &[JniValue]) -> Option<Self> {
        if args.len() != 15 && args.len() != 19 {
            return None;
        }
        let floats = [
            float_arg(args, 0)?,
            float_arg(args, 1)?,
            float_arg(args, 2)?,
            float_arg(args, 3)?,
            float_arg(args, 4)?,
        ];
        let multiline = bool_arg(args, 5)?;
        Some(Self {
            x: floats[0],
            y: floats[1],
            width: floats[2],
            height: floats[3],
            font_size: floats[4],
            multiline: i32::from(multiline),
            x_alignment: int_arg(args, 6)?,
            y_alignment: int_arg(args, 7)?,
            text_color: int_arg(args, 8)?,
            font: int_arg(args, 9)?,
            text_input_type: int_arg(args, 10)?,
            return_key_type: int_arg(args, 11)?,
            manual_focus_release: i32::from(bool_arg(args, 12)?),
            text_wrapped: i32::from(bool_arg(args, 13)?),
            editable: i32::from(bool_arg(args, 14)?),
            padding_left: if args.len() == 19 {
                float_arg(args, 15)?
            } else {
                0.0
            },
            padding_top: if args.len() == 19 {
                float_arg(args, 16)?
            } else {
                0.0
            },
            padding_right: if args.len() == 19 {
                float_arg(args, 17)?
            } else {
                0.0
            },
            padding_bottom: if args.len() == 19 {
                float_arg(args, 18)?
            } else {
                0.0
            },
        })
    }
}

fn float_arg(args: &[JniValue], index: usize) -> Option<f32> {
    match args.get(index) {
        Some(JniValue::Float(value)) => Some(*value),
        _ => None,
    }
}

fn int_arg(args: &[JniValue], index: usize) -> Option<i32> {
    match args.get(index) {
        Some(JniValue::Int(value)) => Some(*value),
        _ => None,
    }
}

fn bool_arg(args: &[JniValue], index: usize) -> Option<bool> {
    match args.get(index) {
        Some(JniValue::Boolean(value)) => Some(*value),
        _ => None,
    }
}

fn native_helper_show_keyboard(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let handle = match args.first() {
        Some(JniValue::Long(handle)) => *handle,
        _ => 0,
    };
    let text = match args.get(2) {
        Some(JniValue::Object(Some(array))) => {
            let env = attached_thread_env(vm);
            match vm.object_value(&env, *array) {
                Ok(jnivm::ObjectValue::ByteArray(bytes)) => {
                    let bytes: Vec<u8> = bytes
                        .into_iter()
                        .map(|byte| byte as u8)
                        .take_while(|byte| *byte != 0)
                        .collect();
                    String::from_utf8_lossy(&bytes).into_owned()
                }
                _ => String::new(),
            }
        }
        _ => String::new(),
    };
    let info = match args.get(3) {
        Some(JniValue::Object(Some(object))) => TEXT_BOX_INFO
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(object)
            .copied(),
        _ => None,
    };
    textbox_focused(handle, &text, info);
    JniValue::Void
}

fn native_helper_hide_keyboard(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    textbox_blurred();
    JniValue::Void
}

fn system_dialog_proxy_init(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let Some(JniValue::Long(native_ref)) = args.first() else {
        return JniValue::Object(None);
    };
    let Ok(class) = vm.find_or_define_class(
        "com/roblox/protocols/systemdialogplatforminterface/generated/IPlatformSystemDialogHandler$CppProxy",
    ) else {
        return JniValue::Object(None);
    };
    let env = attached_thread_env(vm);
    let Ok(object) = vm.new_local_object(&env, class, jnivm::ObjectValue::Opaque) else {
        return JniValue::Object(None);
    };
    if let Ok(field) = vm.resolve_field(class, "nativeRef", "J", false) {
        let _ = vm.set_field_value(field, Some(object), JniValue::Long(*native_ref));
    }
    JniValue::Object(Some(object))
}

fn new_opaque_local(vm: &Vm, class_name: &str) -> JniValue {
    let env = attached_thread_env(vm);
    let Ok(class) = vm.find_or_define_class(class_name) else {
        return JniValue::Object(None);
    };
    match vm.new_local_object(&env, class, jnivm::ObjectValue::Opaque) {
        Ok(object) => JniValue::Object(Some(object)),
        Err(error) => {
            eprintln!("[jnivm] {class_name} allocation failed: {error}");
            JniValue::Object(None)
        }
    }
}

fn configuration_get_locales(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    new_opaque_local(vm, "android/os/LocaleList")
}

fn locale_list_size(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(1)
}

fn locale_list_is_empty(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Boolean(false)
}

fn locale_list_get(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    new_opaque_local(vm, "java/util/Locale")
}

fn locale_language(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    java_string(vm, "en", "java/util/Locale")
}

fn locale_country(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    java_string(vm, "US", "java/util/Locale")
}

fn locale_empty_string(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    java_string(vm, "", "java/util/Locale")
}

fn locale_to_string(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    java_string(vm, "en_US", "java/util/Locale")
}

macro_rules! inset_mask_handler {
    ($name:ident, $mask:expr) => {
        fn $name(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
            JniValue::Int($mask)
        }
    };
}

inset_mask_handler!(inset_caption_bar, 1);
inset_mask_handler!(inset_display_cutout, 2);
inset_mask_handler!(inset_ime, 4);
inset_mask_handler!(inset_mandatory_gestures, 8);
inset_mask_handler!(inset_navigation_bars, 16);
inset_mask_handler!(inset_status_bars, 32);
inset_mask_handler!(inset_system_bars, 64);
inset_mask_handler!(inset_system_gestures, 128);
inset_mask_handler!(inset_tappable_element, 256);

fn invalid_get_resources(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    new_opaque_local(vm, "android/content/res/Resources")
}

fn invalid_get_display_metrics(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    let (width, height) = display_size();
    let value = new_opaque_local(vm, "android/util/DisplayMetrics");
    let JniValue::Object(Some(object)) = value else {
        return value;
    };
    let Ok(class) = vm.find_or_define_class("android/util/DisplayMetrics") else {
        return JniValue::Object(Some(object));
    };
    for (name, descriptor, field_value) in [
        ("density", "F", JniValue::Float(1.0)),
        ("scaledDensity", "F", JniValue::Float(1.0)),
        ("xdpi", "F", JniValue::Float(96.0)),
        ("ydpi", "F", JniValue::Float(96.0)),
        ("densityDpi", "I", JniValue::Int(160)),
        ("widthPixels", "I", JniValue::Int(width)),
        ("heightPixels", "I", JniValue::Int(height)),
    ] {
        if let Ok(field) = vm.resolve_field(class, name, descriptor, false) {
            let _ = vm.set_field_value(field, Some(object), field_value);
        }
    }
    JniValue::Object(Some(object))
}

fn invalid_get_native_helper(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    new_opaque_local(vm, "com/roblox/client/startup/NativeHelper")
}

fn invalid_bootstrap(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    let callback = *STARTUP_BOOTSTRAP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(callback) = callback {
        callback();
    } else {
        eprintln!("[jnivm] Invalid.bootstrapTheApp has no Rust host bootstrap callback");
    }
    JniValue::Void
}

fn with_motion_event<R>(
    receiver: Option<jnivm::ObjectId>,
    f: impl FnOnce(&MotionEventData) -> R,
) -> Option<R> {
    let id = receiver?;
    let map = MOTION_EVENTS.get()?;
    let guard = map.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.get(&id).map(f)
}

fn with_key_event<R>(
    receiver: Option<jnivm::ObjectId>,
    f: impl FnOnce(&KeyEventData) -> R,
) -> Option<R> {
    let id = receiver?;
    let map = KEY_EVENTS.get()?;
    let guard = map.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.get(&id).map(f)
}

fn on_set_cookie_handler(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let sink = *COOKIE_HOST_SINK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(sink) = sink else {
        return JniValue::Void;
    };
    let url = native_helper_string(vm, args, 1);
    let host = cookie_host_of(&url);
    if !host.is_empty()
        && let Ok(host) = CString::new(host)
    {
        // SAFETY: host is a NUL-terminated host string; cookie values in
        // args[0] are never read or forwarded.
        unsafe { sink(host.as_ptr()) };
    }
    JniValue::Void
}

fn motion_zero_int(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(0)
}

fn motion_zero_float(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Float(0.0)
}

fn motion_one_float(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Float(1.0)
}

fn motion_get_device_id(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.device_id).unwrap_or(0))
}

fn motion_get_source(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.source).unwrap_or(0))
}

fn motion_get_action(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.action).unwrap_or(0))
}

fn motion_get_event_time(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Long(with_motion_event(receiver, |event| event.event_time).unwrap_or(0))
}

fn motion_get_down_time(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Long(with_motion_event(receiver, |event| event.down_time).unwrap_or(0))
}

fn motion_get_flags(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.flags).unwrap_or(0))
}

fn motion_get_meta_state(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.meta_state).unwrap_or(0))
}

fn motion_get_action_button(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.action_button).unwrap_or(0))
}

fn motion_get_button_state(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.button_state).unwrap_or(0))
}

fn motion_get_pointer_count(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.pointers.len() as i32).unwrap_or(0))
}

fn motion_get_pointer_id(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let index = int_arg(args, 0).unwrap_or(0);
    JniValue::Int(with_motion_event(receiver, |event| event.pointer_at(index).id).unwrap_or(0))
}

fn motion_get_tool_type(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_motion_event(receiver, |event| event.tool_type).unwrap_or(0))
}

fn motion_get_raw_x(_vm: &Vm, receiver: Option<jnivm::ObjectId>, args: &[JniValue]) -> JniValue {
    let index = int_arg(args, 0).unwrap_or(0);
    JniValue::Float(with_motion_event(receiver, |event| event.pointer_at(index).x).unwrap_or(0.0))
}

fn motion_get_raw_y(_vm: &Vm, receiver: Option<jnivm::ObjectId>, args: &[JniValue]) -> JniValue {
    let index = int_arg(args, 0).unwrap_or(0);
    JniValue::Float(with_motion_event(receiver, |event| event.pointer_at(index).y).unwrap_or(0.0))
}

fn motion_get_axis_value(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let axis = int_arg(args, 0).unwrap_or(-1);
    let index = int_arg(args, 1).unwrap_or(0);
    let value = with_motion_event(receiver, |event| match axis {
        0 => event.pointer_at(index).x,
        1 => event.pointer_at(index).y,
        9 => event.vscroll,
        10 => event.hscroll,
        _ => 0.0,
    })
    .unwrap_or(0.0);
    JniValue::Float(value)
}

fn key_get_device_id(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.device_id).unwrap_or(0))
}

fn key_get_source(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.source).unwrap_or(0))
}

fn key_get_action(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.action).unwrap_or(0))
}

fn key_get_event_time(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Long(with_key_event(receiver, |event| event.event_time).unwrap_or(0))
}

fn key_get_down_time(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Long(with_key_event(receiver, |event| event.down_time).unwrap_or(0))
}

fn key_get_flags(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.flags).unwrap_or(0))
}

fn key_get_meta_state(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.meta_state).unwrap_or(0))
}

fn key_get_modifiers(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.modifiers).unwrap_or(0))
}

fn key_get_repeat_count(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.repeat_count).unwrap_or(0))
}

fn key_get_key_code(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.key_code).unwrap_or(0))
}

fn key_get_scan_code(_vm: &Vm, receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.scan_code).unwrap_or(0))
}

fn key_get_unicode_char(
    _vm: &Vm,
    receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(with_key_event(receiver, |event| event.unicode_char).unwrap_or(0))
}

fn zero_insets(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    let Ok(class) = vm.find_or_define_class("androidx/core/graphics/Insets") else {
        return JniValue::Object(None);
    };
    let env = attached_thread_env(vm);
    vm.new_local_object(&env, class, jnivm::ObjectValue::Opaque)
        .ok()
        .map_or(JniValue::Object(None), |object| {
            for name in ["left", "top", "right", "bottom"] {
                if let Ok(field) = vm.resolve_field(class, name, "I", false) {
                    let _ = vm.set_field_value(field, Some(object), JniValue::Int(0));
                }
            }
            JniValue::Object(Some(object))
        })
}

fn process_timestamp(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    static START: OnceLock<Instant> = OnceLock::new();
    JniValue::Long(START.get_or_init(Instant::now).elapsed().as_millis() as i64)
}

fn reporter_files_dir(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    let path = std::env::var("RBX_RUNTIME_FILES_DIR")
        .ok()
        .filter(|path| !path.is_empty())
        .unwrap_or_else(default_files_dir);
    java_string(vm, &path, "SessionReporterJavaInterface")
}

fn available_bytes(path: &Path) -> Option<i64> {
    let stat = rustix::fs::statvfs(path).ok()?;
    let bytes = stat.f_bavail.checked_mul(stat.f_frsize)?;
    Some(bytes.min(i64::MAX as u64) as i64)
}

/// The APK's `LocalStorageManager.getAllocatableBytes()` returns
/// `StatFs(Environment.getDataDirectory()).getAvailableBytes()`. Use the
/// embedding client's configured app-data filesystem for that Android data
/// partition query.
fn local_storage_allocatable_bytes(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    let files_dir = roblox_android::system::files_dir();
    let data_dir = files_dir.parent().unwrap_or(files_dir.as_path());
    JniValue::Long(available_bytes(data_dir).unwrap_or(0))
}

#[cfg(test)]
mod local_storage_tests {
    use super::available_bytes;
    use std::path::Path;

    #[test]
    fn allocatable_bytes_uses_host_filesystem_available_space() {
        assert!(available_bytes(Path::new("/tmp")).is_some_and(|bytes| bytes > 0));
    }
}

fn default_files_dir() -> String {
    let base = std::env::var("XDG_DATA_HOME")
        .ok()
        .filter(|path| !path.is_empty())
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|path| !path.is_empty())
                .map(|home| format!("{home}/.local/share"))
        })
        .unwrap_or_else(|| "/tmp".to_owned());
    format!("{base}/roblox-runtime/instances/default/data")
}

fn reporter_empty_string(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    java_string(vm, "", "SessionReporterJavaInterface")
}

fn reporter_noop(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Void
}

fn no_hardware_codec(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    // C++ reports false because this runtime has no Android MediaCodec.
    JniValue::Boolean(false)
}

fn empty_video_codecs(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    let env = attached_thread_env(vm);
    match vm.new_local_object_array(&env, 0, None) {
        Ok(array) => JniValue::Object(Some(array)),
        Err(error) => {
            eprintln!("[jnivm] MediaCodecInfoUtils returned no codec array: {error}");
            JniValue::Object(None)
        }
    }
}

fn network_ipv4_address(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    // Match the C++ handler's local-address semantics without contacting a
    // public service. UDP connect selects the host's default IPv4 route but
    // sends no packet; this reports that route's address when one exists.
    let address = UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("192.0.2.1:9")?;
            socket.local_addr()
        })
        .map(|address| address.ip().to_string())
        .unwrap_or_default();
    java_string(vm, &address, "NetworkUtils")
}

fn class_get_class_loader(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    let env = attached_thread_env(vm);
    let Ok(class) = vm.find_or_define_class("java/lang/ClassLoader") else {
        return JniValue::Object(None);
    };
    match vm.new_local_object(&env, class, jnivm::ObjectValue::Opaque) {
        Ok(object) => JniValue::Object(Some(object)),
        Err(error) => {
            eprintln!("[jnivm] Class.getClassLoader failed: {error}");
            JniValue::Object(None)
        }
    }
}

fn class_loader_find_class(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    args: &[JniValue],
) -> JniValue {
    let Some(JniValue::Object(Some(name))) = args.first() else {
        return JniValue::Object(None);
    };
    let env = attached_thread_env(vm);
    let Ok(jnivm::ObjectValue::String(units)) = vm.object_value(&env, *name) else {
        eprintln!("[jnivm] ClassLoader class lookup received a non-string name");
        return JniValue::Object(None);
    };
    let requested = String::from_utf16_lossy(&units);
    let name = requested.replace('.', "/");
    match vm.find_or_define_class(&name) {
        Ok(class) => {
            eprintln!("[jnivm] ClassLoader resolved {requested} as {name}");
            JniValue::Object(Some(vm.class_object(class)))
        }
        Err(error) => {
            eprintln!("[jnivm] ClassLoader class lookup failed for {name}: {error}");
            JniValue::Object(None)
        }
    }
}

fn device_static_params(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    let env = attached_thread_env(vm);
    let Ok(class) = vm.find_or_define_class("com/roblox/engine/jni/model/DeviceStaticParams")
    else {
        return JniValue::Object(None);
    };
    let Ok(object) = vm.new_local_object(&env, class, jnivm::ObjectValue::Opaque) else {
        return JniValue::Object(None);
    };
    let profile =
        std::env::var("RBX_RUNTIME_DEVICE_PROFILE").unwrap_or_else(|_| "pc-windows-11".to_owned());
    let device_name =
        std::env::var("RBX_RUNTIME_DEVICE_NAME").unwrap_or_else(|_| "Roblox Runtime".to_owned());
    let fields = [
        ("osVersion", "33"),
        ("deviceName", device_name.as_str()),
        ("appVersion", ""),
        ("manufacturer", "Roblox Runtime"),
        ("deviceSku", profile.as_str()),
        ("appBuildVariant", "release"),
        ("socModel", "unknown"),
    ];
    for (name, value) in fields {
        let Ok(field) = vm.resolve_field(class, name, "Ljava/lang/String;", false) else {
            continue;
        };
        let JniValue::Object(Some(value)) = java_string(vm, value, "DeviceStaticParams") else {
            continue;
        };
        if let Err(error) = vm.set_field_value(field, Some(object), JniValue::Object(Some(value))) {
            eprintln!("[jnivm] DeviceStaticParams.{name} setup failed: {error}");
        }
    }
    if let Ok(field) = vm.resolve_field(class, "cpu64Bit", "Z", false) {
        let _ = vm.set_field_value(field, Some(object), JniValue::Boolean(true));
    }
    JniValue::Object(Some(object))
}

fn install_builtin(
    vm: &Vm,
    class: jnivm::ClassId,
    name: &str,
    descriptor: &str,
    handler: jnivm::MethodHandler,
) -> Result<(), String> {
    let method = vm
        .register_method(class, name, descriptor, true)
        .map_err(|error| error.to_string())?;
    vm.install_method_handler(method, handler)
        .map_err(|error| error.to_string())
}

fn install_instance_builtin(
    vm: &Vm,
    class: jnivm::ClassId,
    name: &str,
    descriptor: &str,
    handler: jnivm::MethodHandler,
) -> Result<(), String> {
    let method = vm
        .register_method(class, name, descriptor, false)
        .map_err(|error| error.to_string())?;
    vm.install_method_handler(method, handler)
        .map_err(|error| error.to_string())
}

fn register_unhandled_instance(
    vm: &Vm,
    class: jnivm::ClassId,
    name: &str,
    descriptor: &str,
) -> Result<(), String> {
    vm.register_method(class, name, descriptor, false)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn register_unhandled_static(
    vm: &Vm,
    class: jnivm::ClassId,
    name: &str,
    descriptor: &str,
) -> Result<(), String> {
    vm.register_method(class, name, descriptor, true)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn locale_method(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    let mut locale = std::env::var("LC_ALL")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            std::env::var("LC_MESSAGES")
                .ok()
                .filter(|value| !value.is_empty())
        })
        .or_else(|| std::env::var("LANG").ok().filter(|value| !value.is_empty()))
        .unwrap_or_else(|| "en_us".to_owned());
    if let Some(encoding) = locale.find('.') {
        locale.truncate(encoding);
    }
    if locale.is_empty() || locale == "C" || locale == "POSIX" {
        locale = "en_us".to_owned();
    }
    locale.make_ascii_lowercase();
    java_string(vm, &locale, "NativeLocaleJavaInterface")
}

fn experience_idle_timer_disabled(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    // Desktop has no Android experience idle timer to suppress.
    JniValue::Boolean(false)
}

#[allow(dead_code)]
fn anonymous_user_id(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Long(0)
}

fn user_id_hook(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Long(identity_snapshot().user_id)
}

fn user_under13_hook(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Boolean(identity_snapshot().is_under13)
}

fn user_subscription_hook(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Boolean(identity_snapshot().has_subscription)
}

fn user_membership_hook(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Int(identity_snapshot().membership_type)
}

fn user_username_hook(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    let name = identity_snapshot().username;
    java_string(vm, &name, "NativeUserJavaInterface")
}

fn user_display_name_hook(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    let state = identity_snapshot();
    java_string(
        vm,
        state.effective_display_name(),
        "NativeUserJavaInterface",
    )
}

fn anonymous_user_string(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    java_string(vm, "", "NativeUserJavaInterface")
}

fn platform_name_string(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    let name = std::env::var("RBX_RUNTIME_PLATFORM_NAME")
        .unwrap_or_else(|_| device_platform_name().to_owned());
    java_string(vm, &name, "NativeUserJavaInterface")
}

fn theme_string(vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    java_string(vm, "Dark", "NativeUserJavaInterface")
}

fn java_string(vm: &Vm, value: &str, source: &str) -> JniValue {
    let env = attached_thread_env(vm);
    let Ok(class) = vm.find_or_define_class("java/lang/String") else {
        return JniValue::Object(None);
    };
    match vm.new_local_object(
        &env,
        class,
        jnivm::ObjectValue::String(value.encode_utf16().collect()),
    ) {
        Ok(object) => JniValue::Object(Some(object)),
        Err(error) => {
            eprintln!("[jnivm] {source} returned no string: {error}");
            JniValue::Object(None)
        }
    }
}

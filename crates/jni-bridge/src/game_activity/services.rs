/// Install the sink `APP_READY` is reported to, or clear it with `None`.
///
/// The payload is the app-shell state the engine reached — `Landing`,
/// `Home` and so on. It is not personal data; the notification that is
/// (`DID_LOG_IN`) goes to a different sink and is elided there.
pub fn app_ready_set_sink(on_ready: Option<extern "C" fn(*const c_char)>) {
    crate::hooks::app_ready_set_sink(on_ready);
}

/// Hand the framework layer the identity its Java mirrors answer from.
pub fn identity_publish(
    user_id: i64,
    username: &str,
    display_name: &str,
    membership_type: i64,
    is_under13: bool,
    has_subscription: bool,
) {
    crate::hooks::identity_publish(
        user_id,
        username.to_owned(),
        display_name.to_owned(),
        membership_type as i32,
        is_under13,
        has_subscription,
    );
}

/// Put the mirrors back to reporting nobody, on a logout.
pub fn identity_clear() {
    crate::hooks::identity_clear();
}

/// Install the sinks the DataModel notification handler reports through.
pub fn identity_set_sinks(
    on_login: unsafe extern "C" fn(*const c_char),
    on_logout: extern "C" fn(),
) {
    crate::hooks::identity_set_sinks(Some(on_login), Some(on_logout));
}

/// A cookie jar on its way between the engine and the profile directory.
///
/// A newtype rather than a `String` because the difference matters exactly
/// once, in the diagnostic that gets added at three in the morning. The
/// value is a live session: printing it to a log, a trace or a panic
/// message hands somebody's account to whoever reads that log. `Debug`
/// therefore reports the length and nothing else, so the careless thing to
/// write is also the safe thing, and getting at the real bytes takes a
/// deliberate call to [`Jar::expose`].
pub struct Jar(String);

impl Jar {
    /// The bytes, for handing back to the engine or writing to the profile.
    /// Every caller of this is a place to check for a leak.
    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn from_stored(value: String) -> Self {
        Jar(value)
    }
}

impl std::fmt::Debug for Jar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Jar({} bytes)", self.0.len())
    }
}

/// `JNICookieProtocol.updateOnSetCookieHandler` — hand the engine an object
/// to call when a response carries `Set-Cookie`.
///
/// `sink` receives the *host* the cookies came from, never the cookies. See
/// `crates/native-sys/native/cookies.cpp` for why that split is where it is: the host is
/// extracted before anything else reads the URL, because the query string
/// of a Roblox URL can carry a one-time authentication ticket.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The C shim supplies the `JNIEnv`/`jobject` it invokes the
/// native with from the process's own `JavaVM`, not from anything passed
/// here -- so the one thing this call cannot check is that `native` really
/// is that resolved export and not a stale, null-masked, or wrong pointer.
pub unsafe fn cookies_register_handler(
    native: *mut c_void,
    sink: unsafe extern "C" fn(*const c_char),
) -> Result<(), String> {
    static COOKIE_HANDLER: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
    if native.is_null() {
        return Err("no JavaVM, or updateOnSetCookieHandler is not exported".into());
    }
    crate::hooks::set_cookie_host_sink(Some(sink));
    let handler = jnivm::new_global_opaque_object(
        "com/roblox/universalapp/cookie/JNICookieProtocol$OnSetCookieHandler",
    )?;
    let previous = {
        let mut slot = COOKIE_HANDLER
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        slot.replace(handler as usize)
    };
    let result = with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref("com/roblox/universalapp/cookie/JNICookieProtocol")?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static updateOnSetCookieHandler JNI
        // method; `handler` is parked globally so synchronous callbacks stay valid.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                handler,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    });
    if result.is_err() {
        let mut slot = COOKIE_HANDLER
            .get_or_init(|| Mutex::new(None))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *slot == Some(handler as usize) {
            *slot = previous;
        }
        if let Some(vm) = jnivm::process_vm() {
            let _ = vm.delete_global_ref(jnivm::ObjectId::from_raw(handler as usize as u64));
        }
    } else if let Some(old) = previous {
        if let Some(vm) = jnivm::process_vm() {
            let _ = vm.delete_global_ref(jnivm::ObjectId::from_raw(old as u64));
        }
    }
    result
}

/// `NativeSettingsInterface.nativeGetCookiesForDomain(String) -> String`.
///
/// The returned `Jar` holds the full Java string without fixed-buffer truncation
/// and refuses to display its contents in `Debug`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string references.
pub unsafe fn cookies_for_domain(
    native: *mut c_void,
    class_name: &str,
    domain: &str,
) -> Result<Jar, String> {
    if native.is_null() {
        return Err("no JavaVM, or the cookie native is not exported".into());
    }
    // SAFETY: caller guarantees the live static (Ljava/lang/String;)Ljava/lang/String; export.
    unsafe { call_static_string_ret_string(native, class_name, domain) }.map(Jar)
}

/// A static native taking `(boolean, String)` — `setTaskSchedulerBackgroundMode`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The C shim supplies the `JNIEnv`/`jobject` it invokes the
/// native with from the process's own `JavaVM`, not from anything passed
/// here -- so the one thing this call cannot check is that `native` really
/// is that resolved export and not a stale, null-masked, or wrong pointer.
pub unsafe fn call_static_bool_string(
    native: *mut c_void,
    class_name: &str,
    flag: bool,
    text: &str,
) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref(class_name)?;
        let text_ref = jnivm::new_string_ref(text)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (ZLjava/lang/String;)V method.
        let rc = unsafe {
            roblox_jni_invoke_bool_string_void(
                native,
                env,
                class,
                u8::from(flag),
                text_ref,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// `NativeSettingsInterface.nativeSetDeviceInfo(DeviceParams)`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and DeviceParams refs.
pub unsafe fn set_device_info(native: *mut c_void, width: i32, height: i32) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or nativeSetDeviceInfo is not exported".into());
    }
    with_rust_local_frame(32, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeSettingsInterface")?;
        let device = crate::hooks::new_device_params(vm, &thread, width, height)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (DeviceParams)V method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                device.raw() as usize as *mut c_void,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// `FlagJniInterface.nativeInitializeNativeFlags` — what `bootstrapTheApp`
/// exists to reach. Without it the engine reports `onFlagsFailed` and stops.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and String[] refs.
pub unsafe fn init_flags(native: *mut c_void, settings_json: &str) -> Result<(), String> {
    if native.is_null() {
        return Err("nativeInitializeNativeFlags is not exported".into());
    }
    let names: Vec<String> = settings_json
        .split('\n')
        .map(|line| line.trim_end_matches(['\r', ' ']).to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref("com/roblox/client/flags/FlagJniInterface")?;
        let array = jnivm::new_string_array_ref(&names)?;
        let mut result = std::ptr::null_mut();
        let mut err = [0u8; 512];
        eprintln!(
            "[jnivm] calling nativeInitializeNativeFlags with {} flag names",
            names.len()
        );
        // SAFETY: `native` is the exported static ([Ljava/lang/String;)L...; method.
        let rc = unsafe {
            roblox_jni_invoke_object_ret_object(
                native,
                env,
                class,
                array,
                &mut result,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        eprintln!("[jnivm] nativeInitializeNativeFlags returned");
        checked_native_call(rc, &err)
    })
}

/// `NativeGLInterface.readLocalFlags()`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn read_local_flags(native: *mut c_void) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or readLocalFlags is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let mut result = std::ptr::null_mut();
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static ()L...; method.
        let rc = unsafe {
            roblox_jni_invoke_object0(
                native,
                env,
                class,
                &mut result,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// A no-argument native on a named class.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn call_bare_on(native: *mut c_void, class_name: &str) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    let (env, class) = native_interface(class_name)?;
    let mut err = [0u8; 512];
    // SAFETY: `native` is the exported static ()V method.
    let rc = unsafe {
        roblox_jni_invoke_void0(
            native,
            env,
            class,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    checked_native_call(rc, &err)
}

/// `NativeGLInterface.nativeInitClientSettings(String, String, String)I`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string refs.
pub unsafe fn init_client_settings(
    native: *mut c_void,
    a: &str,
    b: &str,
    c: &str,
) -> Result<i32, String> {
    if native.is_null() {
        return Err("no JavaVM, or nativeInitClientSettings is not exported".into());
    }
    with_rust_local_frame(16, |env| {
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let sa = jnivm::new_string_ref(a)?;
        let sb = jnivm::new_string_ref(b)?;
        let sc = jnivm::new_string_ref(c)?;
        let mut out = 0i32;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (String, String, String)I method.
        let rc = unsafe {
            roblox_jni_invoke_three_strings_ret_int(
                native,
                env,
                class,
                sa,
                sb,
                sc,
                &mut out,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
        Ok(out)
    })
}

/// `NativeGLInterface.nativeInitClientSettingsCachedCompressed(...)I`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, byte array, and string refs.
#[allow(clippy::too_many_arguments)]
pub unsafe fn init_client_settings_cached_compressed(
    native: *mut c_void,
    data: &[u8],
    a: &str,
    b: &str,
    c: &str,
    when: i64,
    flag: bool,
) -> Result<i32, String> {
    if native.is_null() {
        return Err(
            "no JavaVM, or nativeInitClientSettingsCachedCompressed is not exported".into(),
        );
    }
    with_rust_local_frame(16, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let bytes = vm
            .new_primitive_array::<i8>(&thread, data.len())
            .map_err(|error| error.to_string())?;
        if !data.is_empty() {
            let signed: Vec<i8> = data.iter().map(|byte| *byte as i8).collect();
            vm.set_primitive_array_region(&thread, bytes, 0, &signed)
                .map_err(|error| error.to_string())?;
        }
        let sa = jnivm::new_string_ref(a)?;
        let sb = jnivm::new_string_ref(b)?;
        let sc = jnivm::new_string_ref(c)?;
        let mut out = 0i32;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static ([B, String, String, String, J, Z)I method.
        let rc = unsafe {
            roblox_jni_invoke_cached_settings(
                native,
                env,
                class,
                bytes.raw() as usize as *mut c_void,
                sa,
                sb,
                sc,
                when,
                u8::from(flag),
                &mut out,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
        Ok(out)
    })
}


/// Install what `GameActivity.bootstrapTheApp()` runs.
///
/// The engine calls that method from inside `initializeNativeCode` and reads
/// its flags verdict on the next line, so this has to be installed before
/// [`init`] rather than after it. Delivering the settings after
/// `initializeNativeCode` returned is what roblox-runtime did for months, and it is
/// why the verdict was always `onFlagsFailed` no matter what the document
/// contained: the engine had already asked and been told nothing.
///
/// Passing `None` restores the previous behaviour, which is the control for
/// any measurement of this.
pub fn set_bootstrap(f: Option<extern "C" fn()>) {
    crate::hooks::override_startup_bootstrap(f);
}

fn skip_agdk_surface() -> bool {
    std::env::var_os("RBX_RUNTIME_SKIP_AGDK_SURFACE").is_some()
}

fn skip_agdk_lifecycle() -> bool {
    std::env::var_os("RBX_RUNTIME_SKIP_AGDK_LIFECYCLE").is_some()
}

fn skip_agdk_state() -> bool {
    std::env::var_os("RBX_RUNTIME_SKIP_AGDK_STATE").is_some() || skip_agdk_lifecycle()
}

fn skip_agdk_focus() -> bool {
    std::env::var_os("RBX_RUNTIME_SKIP_AGDK_FOCUS").is_some() || skip_agdk_lifecycle()
}

/// Drive the Activity lifecycle and hand the engine its surface.
pub fn start(handle: i64, width: i32, height: i32, format: i32) -> Result<(), String> {
    if handle == 0 {
        return Err("no JavaVM, or initializeNativeCode gave no handle".into());
    }
    let env = jnivm::current_env().ok_or("no JavaVM, or initializeNativeCode gave no handle")?;
    let activity = rust_game_activity_ref()?;
    let surface = rust_surface_ref(true)?;
    let skip_state = skip_agdk_state();
    let skip_focus = skip_agdk_focus();
    let skip_surface = skip_agdk_surface();
    let label = |skip| if skip { "skipped" } else { "on" };
    println!(
        "  agdk natives: state={} focus={} surface={}",
        label(skip_state),
        label(skip_focus),
        label(skip_surface)
    );
    let _ = std::io::Write::flush(&mut std::io::stdout());

    let native = |name: &str| {
        jnivm::registered_native("com/google/androidgamesdk/GameActivity", name)
    };
    let mut error = [0u8; 512];

    if !skip_state {
        for name in ["onStartNative", "onResumeNative"] {
            if let Some(function) = native(name) {
                // SAFETY: registered (J)V GameActivity native called with live
                // Rust-VM env and global activity reference.
                let rc = unsafe {
                    roblox_jni_invoke_long(
                        function,
                        env,
                        activity,
                        handle,
                        error.as_mut_ptr() as *mut c_char,
                        error.len(),
                    )
                };
                checked_native_call(rc, &error)?;
            }
        }
    }

    if !skip_surface {
        let created =
            native("onSurfaceCreatedNative").ok_or("onSurfaceCreatedNative was never registered")?;
        // SAFETY: registered (JLandroid/view/Surface;)V native with live Rust refs.
        let rc = unsafe {
            roblox_jni_invoke_long_object(
                created,
                env,
                activity,
                handle,
                surface,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        checked_native_call(rc, &error)?;

        if let Some(changed) = native("onSurfaceChangedNative") {
            // SAFETY: registered (JLandroid/view/Surface;III)V native.
            let rc = unsafe {
                roblox_jni_invoke_surface_changed(
                    changed,
                    env,
                    activity,
                    handle,
                    surface,
                    format,
                    width,
                    height,
                    error.as_mut_ptr() as *mut c_char,
                    error.len(),
                )
            };
            checked_native_call(rc, &error)?;
        }

        if let Some(rect) = native("onContentRectChangedNative") {
            // SAFETY: registered (JIIII)V native.
            let rc = unsafe {
                roblox_jni_invoke_rect(
                    rect,
                    env,
                    activity,
                    handle,
                    0,
                    0,
                    width,
                    height,
                    error.as_mut_ptr() as *mut c_char,
                    error.len(),
                )
            };
            checked_native_call(rc, &error)?;
        }
    }

    if !skip_focus {
        if let Some(focus) = native("onWindowFocusChangedNative") {
            // SAFETY: registered (JZ)V native.
            let rc = unsafe {
                roblox_jni_invoke_long_bool(
                    focus,
                    env,
                    activity,
                    handle,
                    1,
                    error.as_mut_ptr() as *mut c_char,
                    error.len(),
                )
            };
            checked_native_call(rc, &error)?;
        }
    }
    Ok(())
}

unsafe extern "C" {
    fn roblox_set_init_params(
        f: *mut c_void,
        assets: *const c_char,
        width: c_int,
        height: c_int,
        err: *mut c_char,
        err_len: usize,
    ) -> c_int;
}

/// `MainGameActivity.nativeAppBridgeSetInitParams` — where the service lives,
/// what the device is, and what the viewport looks like. The engine renders
/// its own app shell and draws nothing until it has these.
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
pub unsafe fn set_init_params(
    native: *mut c_void,
    assets: &str,
    width: i32,
    height: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or nativeAppBridgeSetInitParams is not exported".into());
    }
    with_rust_local_frame(32, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let activity = jnivm::new_opaque_object("android/app/Activity")?;
        let params = crate::hooks::new_init_params(vm, &thread, assets, width, height)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported (InitParams)V instance JNI method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                activity,
                params.raw() as usize as *mut c_void,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

fn take_err(err: Vec<u8>) -> String {
    take_err_buf(&err)
}

fn take_err_buf(err: &[u8]) -> String {
    let end = err.iter().position(|&b| b == 0).unwrap_or(err.len());
    String::from_utf8_lossy(&err[..end]).into_owned()
}

/// `JNIAAssetManagerSetup.initNative` — hands the engine its asset manager.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and AssetManager refs.
pub unsafe fn asset_manager_init(native: *mut c_void) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or initNative is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref("com/roblox/client/JNIAAssetManagerSetup")?;
        let assets = jnivm::new_opaque_object("android/content/res/AssetManager")?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (AssetManager)V JNI method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                assets,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// `LocalStorageManager.initStorageManagerNativeV3`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and argument refs.
pub unsafe fn storage_init(native: *mut c_void, a: &str, b: &str) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the storage native is not exported".into());
    }
    with_rust_local_frame(16, |env| {
        let class = jnivm::class_ref("com/roblox/client/LocalStorageManager")?;
        let assets = jnivm::new_opaque_object("android/content/res/AssetManager")?;
        let sa = jnivm::new_string_ref(a)?;
        let sb = jnivm::new_string_ref(b)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (AssetManager, String, String)V method.
        let rc = unsafe {
            roblox_jni_invoke_object_object_object_void(
                native,
                env,
                class,
                assets,
                sa,
                sb,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// A static native on a named class taking up to three `String` arguments.
///
/// `NativeSettingsInterface.nativeSetFilesDirectory` and friends are how the
/// app tells the engine which directories it owns.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string refs.
pub unsafe fn call_static_strings(
    native: *mut c_void,
    class_name: &str,
    args: &[&str],
) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    if args.len() > 3 {
        return Err("at most three string arguments are supported".into());
    }
    with_rust_local_frame(16, |env| {
        let class = jnivm::class_ref(class_name)?;
        let mut err = [0u8; 512];
        // SAFETY: caller guarantees the exported static native accepts `args.len()` jstrings.
        let rc = unsafe {
            match args {
                [] => roblox_jni_invoke_void0(
                    native,
                    env,
                    class,
                    err.as_mut_ptr() as *mut c_char,
                    err.len(),
                ),
                [a] => roblox_jni_invoke_object_void(
                    native,
                    env,
                    class,
                    jnivm::new_string_ref(a)?,
                    err.as_mut_ptr() as *mut c_char,
                    err.len(),
                ),
                [a, b] => roblox_jni_invoke_object_object_void(
                    native,
                    env,
                    class,
                    jnivm::new_string_ref(a)?,
                    jnivm::new_string_ref(b)?,
                    err.as_mut_ptr() as *mut c_char,
                    err.len(),
                ),
                [a, b, c] => roblox_jni_invoke_object_object_object_void(
                    native,
                    env,
                    class,
                    jnivm::new_string_ref(a)?,
                    jnivm::new_string_ref(b)?,
                    jnivm::new_string_ref(c)?,
                    err.as_mut_ptr() as *mut c_char,
                    err.len(),
                ),
                _ => unreachable!("length checked above"),
            }
        };
        checked_native_call(rc, &err)
    })
}

/// `LocalStorageManager.initStorageManagerNativeV3(AssetManager, String, String)`
///
/// Instance native: passes a `LocalStorageManager` instance as `this`, matching
/// the shipping dex descriptor.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, instance, and argument refs.
pub unsafe fn init_storage_manager(native: *mut c_void, a: &str, b: &str) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or initStorageManagerNativeV3 is not exported".into());
    }
    with_rust_local_frame(16, |env| {
        let receiver = jnivm::new_opaque_object("com/roblox/client/LocalStorageManager")?;
        let assets = jnivm::new_opaque_object("android/content/res/AssetManager")?;
        let sa = jnivm::new_string_ref(a)?;
        let sb = jnivm::new_string_ref(b)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported instance (AssetManager, String, String)V method.
        let rc = unsafe {
            roblox_jni_invoke_object_object_object_void(
                native,
                env,
                receiver,
                assets,
                sa,
                sb,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// A static, zero-argument native returning `boolean`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn call_static_bare_bool(native: *mut c_void, class_name: &str) -> Result<bool, String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    let env = jnivm::current_env().ok_or("no JavaVM, or the native is not exported")?;
    let class = jnivm::class_ref(class_name)?;
    let mut out = 0u8;
    let mut err = [0u8; 512];
    // SAFETY: `native` is the exported static ()Z JNI method.
    let rc = unsafe {
        roblox_jni_invoke_ret_bool0(
            native,
            env,
            class,
            &mut out,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    checked_native_call(rc, &err)?;
    Ok(out != 0)
}

/// `NativeGLInterface.nativePassCurrentDisplayRefreshRate(F)V`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn pass_current_refresh_rate(native: *mut c_void, hz: f32) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or nativePassCurrentDisplayRefreshRate is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeGLInterface")?;
    let mut err = [0u8; 512];
    // SAFETY: `native` is the exported static (F)V JNI method.
    let rc = unsafe {
        roblox_jni_invoke_float_void(
            native,
            env,
            class,
            hz,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    checked_native_call(rc, &err)
}

/// `NativeGLInterface.nativePassSupportedRefreshRates([F)V`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and float array refs.
pub unsafe fn pass_supported_refresh_rates(
    native: *mut c_void,
    rates: &[f32],
) -> Result<(), String> {
    if rates.is_empty() {
        return Err("no plausible refresh rates to report".into());
    }
    if native.is_null() {
        return Err("no JavaVM, or nativePassSupportedRefreshRates is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let array = vm
            .new_primitive_array::<f32>(&thread, rates.len())
            .map_err(|error| error.to_string())?;
        vm.set_primitive_array_region(&thread, array, 0, rates)
            .map_err(|error| error.to_string())?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static ([F)V JNI method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                array.raw() as usize as *mut c_void,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// A static, zero-argument native returning `String`.
///
/// `JNILinkingProtocol`'s message and field names are read this way — see
/// `crates/native-sys/native/deeplink.cpp`. Purely a read of a constant the engine already
/// holds; nothing is passed in.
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
pub unsafe fn call_static_ret_string(
    native: *mut c_void,
    class_name: &str,
) -> Result<String, String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref(class_name)?;
        let mut result = std::ptr::null_mut();
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static ()Ljava/lang/String; JNI
        // method and references belong to this Rust VM local frame.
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
        checked_native_call(rc, &err)?;
        Ok(java_string_from_ref(result))
    })
}

/// `maybeHandleColdStartProtocolLaunch(String) -> boolean`, on whichever of
/// `JNIBaseUrlProtocol` / `JNIWebLoginProtocol` is named.
///
/// The returned boolean is the engine's own answer to "did I take this
/// URL", and it is the only honest signal roblox-runtime has about a deep link.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string references.
pub unsafe fn cold_start_protocol_launch(
    native: *mut c_void,
    class_name: &str,
    url: &str,
) -> Result<bool, String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref(class_name)?;
        let url_ref = jnivm::new_string_ref(url)?;
        let mut handled = 0u8;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (Ljava/lang/String;)Z JNI
        // method and references belong to this Rust VM local frame.
        let rc = unsafe {
            roblox_jni_invoke_string_ret_bool(
                native,
                env,
                class,
                url_ref,
                &mut handled,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
        Ok(handled != 0)
    })
}

/// `init(Context)` on one of the linking protocol classes.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and context references.
pub unsafe fn protocol_init(native: *mut c_void, class_name: &str) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref(class_name)?;
        let context = jnivm::new_opaque_object("android/content/Context")?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (Landroid/content/Context;)V
        // JNI method and references belong to this Rust VM local frame.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                context,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// A static native taking two `String`s and returning `String`.
///
/// `MessageBus.getMessageId(protocolName, methodId)` composes a bus id this
/// way. Asking the engine to compose it is the point: a subscriber that
/// spelled the id itself would be guessing at a constant the engine owns,
/// and would find out by never receiving anything.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string references.
pub unsafe fn call_static_two_strings_ret_string(
    native: *mut c_void,
    class_name: &str,
    a: &str,
    b: &str,
) -> Result<String, String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref(class_name)?;
        let a_ref = jnivm::new_string_ref(a)?;
        let b_ref = jnivm::new_string_ref(b)?;
        let mut result = std::ptr::null_mut();
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static
        // (Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String; JNI method.
        let rc = unsafe {
            roblox_jni_invoke_two_strings_ret_object(
                native,
                env,
                class,
                a_ref,
                b_ref,
                &mut result,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
        Ok(java_string_from_ref(result))
    })
}

/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string references.
pub unsafe fn call_static_string_ret_string(
    native: *mut c_void,
    class_name: &str,
    arg: &str,
) -> Result<String, String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref(class_name)?;
        let arg_ref = jnivm::new_string_ref(arg)?;
        let mut result = std::ptr::null_mut();
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static
        // (Ljava/lang/String;)Ljava/lang/String; JNI method.
        let rc = unsafe {
            roblox_jni_invoke_string_ret_object(
                native,
                env,
                class,
                arg_ref,
                &mut result,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
        Ok(java_string_from_ref(result))
    })
}

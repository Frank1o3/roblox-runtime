/// Tell the framework layer the real window size.
///
/// The C++ setter behind this had no `extern "C"` and therefore no caller,
/// so `DisplayMetrics`, the User-Agent resolution fields and the
/// `AConfiguration` screen size have all been reporting the compiled
/// 1280x720 regardless of the window. Call it as soon as the window's
/// geometry is known, and again whenever it changes.
/// The desktop's dark/light preference, as Android's `uiMode` night field.
///
/// roblox-runtime hardcoded "night: no" and Roblox believed it, which is why the
/// client stayed light however the desktop was set. Anything above zero
/// reports night mode on; `-1` means nobody said and leaves the old
/// behaviour, because a runtime started without the shell has no better
/// answer and guessing dark would be as wrong as guessing light.
pub fn set_ui_mode_night(night: i32) {
    crate::hooks::set_ui_mode_night(night);
}

pub fn set_display_size(width: i32, height: i32) {
    crate::hooks::set_display_size(width, height);
}

/// The display's physical size in millimetres, for
/// `DeviceUtils.getScreenPhysicalSizeInMillimeters`.
pub fn set_display_physical_mm(width_mm: i32, height_mm: i32) {
    crate::hooks::set_display_physical_mm(width_mm, height_mm);
}

/// `FlagJniInterface.nativeGetFInt(String, int)I` — ask the engine what a
/// flag actually holds, rather than inferring it from behaviour.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string references.
pub unsafe fn get_fint(native: *mut c_void, name: &str, fallback: i32) -> Result<i32, String> {
    if native.is_null() {
        return Err("no JavaVM, or nativeGetFInt is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref("com/roblox/client/flags/FlagJniInterface")?;
        let name_ref = jnivm::new_string_ref(name)?;
        let mut out = 0i32;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (Ljava/lang/String;I)I method.
        let rc = unsafe {
            roblox_jni_invoke_string_int_ret_int(
                native,
                env,
                class,
                name_ref,
                fallback,
                &mut out,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
        Ok(out)
    })
}

/// `NativeGLInterface.nativePostClientSettingsLoadedInitialization3(List)V`
/// — the finishing step of the client-settings handshake, called with an
/// empty `ArrayList`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and list references.
pub unsafe fn post_client_settings_loaded(native: *mut c_void) -> Result<(), String> {
    if native.is_null() {
        return Err(
            "no JavaVM, or nativePostClientSettingsLoadedInitialization3 is not exported".into(),
        );
    }
    with_rust_local_frame(8, |env| {
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let list = jnivm::new_opaque_object("java/util/ArrayList")?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (Ljava/util/List;)V method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                list,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// `MainGameActivity.nativePreloadFlagOverrides(String)V` — takes whatever
/// JSON text is given and hands it straight through.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, instance, and string refs.
pub unsafe fn preload_flag_overrides(native: *mut c_void, json: &str) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or nativePreloadFlagOverrides is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let activity = jnivm::new_opaque_object("android/app/Activity")?;
        let json_ref = jnivm::new_string_ref(json)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported instance (Ljava/lang/String;)V method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                activity,
                json_ref,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// `NativeGLInterface.nativeAppBridgeV2InitWithParams` — the real app-bridge
/// entry.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and InitParams refs.
pub unsafe fn appbridge_init(
    native: *mut c_void,
    assets: &str,
    width: i32,
    height: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the app-bridge native is not exported".into());
    }
    with_rust_local_frame(32, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let params = crate::hooks::new_init_params(vm, &thread, assets, width, height)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (InitParams)V method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                params.raw() as usize as *mut c_void,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// A `NativeGLInterface` native taking no arguments — `nativeAppBridgeStartLuaAppDM`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn appbridge_call_bare(native: *mut c_void) -> Result<(), String> {
    // SAFETY: The caller must provide a native pointer satisfying
    // the safety requirements of call_bare_on.
    unsafe { call_bare_on(native, "com/roblox/engine/jni/NativeGLInterface") }
}

/// `nativeAppBridgeV2UpdateSurfaceApp/GameWithPlatformParams`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and object refs.
pub unsafe fn appbridge_update_surface(
    native: *mut c_void,
    assets: &str,
    width: i32,
    height: i32,
    game: bool,
) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the UpdateSurface native is not exported".into());
    }
    with_rust_local_frame(32, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let surface = jnivm::new_opaque_object("android/view/Surface")?;
        let params = crate::hooks::new_platform_params(vm, &thread, assets, width, height)?;
        let mut err = [0u8; 512];
        let rc = if game {
            let activity = jnivm::new_opaque_object("android/app/Activity")?;
            // SAFETY: `native` is (Surface, PlatformParams, Activity)V.
            unsafe {
                roblox_jni_invoke_object_object_object_void(
                    native,
                    env,
                    class,
                    surface,
                    params.raw() as usize as *mut c_void,
                    activity,
                    err.as_mut_ptr() as *mut c_char,
                    err.len(),
                )
            }
        } else {
            // SAFETY: `native` is (Surface, PlatformParams)V.
            unsafe {
                roblox_jni_invoke_object_object_void(
                    native,
                    env,
                    class,
                    surface,
                    params.raw() as usize as *mut c_void,
                    err.as_mut_ptr() as *mut c_char,
                    err.len(),
                )
            }
        };
        checked_native_call(rc, &err)
    })
}

/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and StartAppParams refs.
pub unsafe fn appbridge_start_app(
    native: *mut c_void,
    assets: &str,
    width: i32,
    height: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or StartAppWithParams is not exported".into());
    }
    with_rust_local_frame(32, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let surface_class = vm
            .find_or_define_class("android/view/Surface")
            .map_err(|error| error.to_string())?;
        let surface = vm
            .new_local_object(&thread, surface_class, jnivm::ObjectValue::Opaque)
            .map_err(|error| error.to_string())?;
        let params =
            crate::hooks::new_start_app_params(vm, &thread, assets, width, height, surface)?;
        let mut err = [0u8; 512];
        // SAFETY: `native` is the exported static (StartAppParams)V method.
        let rc = unsafe {
            roblox_jni_invoke_object_void(
                native,
                env,
                class,
                params.raw() as usize as *mut c_void,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// One of `JNIActivityLifecycleCallbacks`' natives.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv`, class, and string refs.
pub unsafe fn activity_lifecycle(native: *mut c_void, activity: &str) -> Result<(), String> {
    // SAFETY: caller guarantees the live static (Ljava/lang/String;)V export.
    unsafe {
        call_static_strings(
            native,
            "com/roblox/universalapp/activitylifecyclecallbacks/JNIActivityLifecycleCallbacks",
            &[activity],
        )
    }
}

/// A native taking nothing but the JNI pair — `nativeRetryInit`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv` and object reference.
pub unsafe fn call_bare(native: *mut c_void) -> Result<(), String> {
    if native.is_null() {
        return Err("no JavaVM, or the native is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let receiver = jnivm::new_opaque_object("java/lang/Object")?;
        let mut err = [0u8; 512];
        // SAFETY: `native` takes (JNIEnv*, jobject).
        let rc = unsafe {
            roblox_jni_invoke_void0(
                native,
                env,
                receiver,
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)
    })
}

/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The C shim supplies the `JNIEnv`/`jobject` it invokes the
/// native with from the process's own `JavaVM`, not from anything passed
/// here -- so the one thing this call cannot check is that `native` really
/// is that resolved export and not a stale, null-masked, or wrong pointer.
pub unsafe fn initialize(
    native: *mut c_void,
    internal_path: &str,
    obb_path: &str,
    external_path: &str,
) -> Result<i64, String> {
    if native.is_null() {
        return Err("no JavaVM or no initializeNativeCode".into());
    }
    let activity = rust_game_activity_ref()?;
    with_rust_local_frame(16, |env| {
        let internal = jnivm::new_string_ref(internal_path)?;
        let obb = jnivm::new_string_ref(obb_path)?;
        let external = jnivm::new_string_ref(external_path)?;
        let assets = jnivm::new_opaque_object("android/content/res/AssetManager")?;
        let configuration = jnivm::new_configuration(0, 0)?;
        // SAFETY: caller guarantees `native` is the live initializeNativeCode
        // export and every reference belongs to the Rust VM's local frame.
        unsafe {
            initialize_with_vm_refs(
                native,
                env,
                activity,
                internal,
                obb,
                external,
                assets,
                configuration,
            )
        }
    })
}

/// Call GameActivity initialization with all Java references allocated by the
/// Rust VM.
///
/// # Safety
/// `native` must be the mapped `initializeNativeCode` export, and each handle
/// must be a live reference belonging to `env`'s JavaVM for the duration of
/// this call.
#[allow(clippy::too_many_arguments)] // Mirrors initializeNativeCode's JNI parameter list.
pub unsafe fn initialize_with_vm_refs(
    native: *mut c_void,
    env: *mut c_void,
    activity: *mut c_void,
    internal: *mut c_void,
    obb: *mut c_void,
    external: *mut c_void,
    assets: *mut c_void,
    configuration: *mut c_void,
) -> Result<i64, String> {
    if native.is_null()
        || env.is_null()
        || activity.is_null()
        || internal.is_null()
        || obb.is_null()
        || external.is_null()
        || assets.is_null()
        || configuration.is_null()
    {
        return Err("Rust JNI GameActivity initialization received a null VM reference".into());
    }
    let mut handle = 0i64;
    let mut err = vec![0u8; 512];
    // SAFETY: the caller guarantees that the JNI environment, objects and
    // mapped native all remain valid for this synchronous call; the C++
    // trampoline catches native exceptions.
    let rc = unsafe {
        roblox_jni_invoke_init(
            native,
            env,
            activity,
            internal,
            obb,
            external,
            assets,
            configuration,
            &mut handle,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    if rc != 0 {
        return Err(take_err(err));
    }
    if handle == 0 {
        let error = take_err(err);
        Err(if error.is_empty() {
            "initializeNativeCode returned a null handle".into()
        } else {
            error
        })
    } else {
        Ok(handle)
    }
}

unsafe extern "C" {
    fn roblox_jni_invoke_init(
        native: *mut c_void,
        env: *mut c_void,
        activity: *mut c_void,
        internal: *mut c_void,
        obb: *mut c_void,
        external: *mut c_void,
        assets: *mut c_void,
        configuration: *mut c_void,
        result: *mut i64,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
}

unsafe extern "C" {
    fn roblox_jni_invoke_void0(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_ret_bool0(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        result: *mut u8,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_object_object_void(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        first: *mut c_void,
        second: *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_object_object_object_void(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        first: *mut c_void,
        second: *mut c_void,
        third: *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_object_ret_object(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        arg: *mut c_void,
        result: *mut *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_bool_string_void(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        flag: u8,
        text: *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_float_void(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        value: f32,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_string_int_ret_int(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        text: *mut c_void,
        fallback: c_int,
        result: *mut c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_three_strings_ret_int(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        first: *mut c_void,
        second: *mut c_void,
        third: *mut c_void,
        result: *mut c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    #[allow(clippy::too_many_arguments)]
    fn roblox_jni_invoke_cached_settings(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        bytes: *mut c_void,
        first: *mut c_void,
        second: *mut c_void,
        third: *mut c_void,
        when: i64,
        flag: u8,
        result: *mut c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_object_void(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        object: *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_string_ret_bool(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        text: *mut c_void,
        result: *mut u8,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_string_ret_object(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        text: *mut c_void,
        result: *mut *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_two_strings_ret_object(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        first: *mut c_void,
        second: *mut c_void,
        result: *mut *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_long(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_long_bool(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        flag: u8,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_surface_changed(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        surface: *mut c_void,
        format: c_int,
        width: c_int,
        height: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_rect(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        left: c_int,
        top: c_int,
        right: c_int,
        bottom: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    #[allow(clippy::too_many_arguments)]
    fn roblox_jni_invoke_touch(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        event: *mut c_void,
        pointer_count: c_int,
        history_size: c_int,
        device_id: c_int,
        source: c_int,
        action: c_int,
        event_time: i64,
        down_time: i64,
        flags: c_int,
        meta_state: c_int,
        action_button: c_int,
        button_state: c_int,
        classification: c_int,
        edge_flags: c_int,
        precision_x: f32,
        precision_y: f32,
        consumed: *mut u8,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_key_event(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        event: *mut c_void,
        consumed: *mut u8,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_long_object(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        object: *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_string_int(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        text: *mut c_void,
        cursor: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_long_string_bool_int(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        handle: i64,
        text: *mut c_void,
        flag: u8,
        cursor: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_key(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        down: u8,
        scan_code: c_int,
        key_code: c_int,
        repeat: u8,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_keyboard_size(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        visible: u8,
        x: c_int,
        y: c_int,
        width: c_int,
        height: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_mouse_move(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_mouse_button(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        x: f32,
        y: f32,
        down: u8,
        button: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_mouse_wheel(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        x: f32,
        y: f32,
        delta: f32,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_input(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        pointer_id: c_int,
        x: f32,
        y: f32,
        action: c_int,
        width: c_int,
        height: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_int1(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        value: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_int2(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        first: c_int,
        second: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_int3(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        first: c_int,
        second: c_int,
        third: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_axis(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        id: c_int,
        axis: c_int,
        x: f32,
        y: f32,
        z: f32,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_supported_key(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        id: c_int,
        key_code: c_int,
        supported: u8,
        gamepad_type: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn roblox_jni_invoke_supported_motion(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        id: c_int,
        axis: c_int,
        source: c_int,
        supported: u8,
        gamepad_type: c_int,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
}

fn java_string_from_ref(reference: *mut c_void) -> String {
    if reference.is_null() {
        return String::new();
    }
    let Some(vm) = jnivm::process_vm() else {
        return String::new();
    };
    let vm_env = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
    match vm.object_value(&vm_env, jnivm::ObjectId::from_raw(reference as usize as u64)) {
        Ok(jnivm::ObjectValue::String(units)) => String::from_utf16_lossy(&units),
        _ => String::new(),
    }
}

fn checked_native_call(rc: c_int, error: &[u8]) -> Result<(), String> {
    if rc == 0 {
        Ok(())
    } else {
        Err(take_err_buf(error))
    }
}

fn with_rust_local_frame<T>(
    capacity: i32,
    call: impl FnOnce(*mut c_void) -> Result<T, String>,
) -> Result<T, String> {
    let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
    let vm_env = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
    vm.push_local_frame(&vm_env, capacity)
        .map_err(|error| format!("could not open JNI local frame: {error}"))?;
    let result = match jnivm::current_env() {
        Some(env) => call(env),
        None => Err("Rust JNIEnv is unavailable".into()),
    };
    let pop = vm.pop_local_frame(&vm_env, None);
    match (result, pop) {
        (Ok(value), Ok(_)) => Ok(value),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(format!("could not close JNI local frame: {error}")),
    }
}

/// Re-drive `onSurfaceChangedNative` and `onContentRectChangedNative` after
/// the host window is resized.
pub fn surface_resized(handle: i64, format: i32, width: i32, height: i32) -> Result<(), String> {
    let env = jnivm::current_env().ok_or("no JavaVM")?;
    let activity = rust_game_activity_ref()?;
    let surface = rust_surface_ref(false)?;
    let mut err = [0u8; 512];
    if let Some(changed) = jnivm::registered_native(
        "com/google/androidgamesdk/GameActivity",
        "onSurfaceChangedNative",
    ) {
        // SAFETY: registered (JLandroid/view/Surface;III)V native with live
        // Rust-VM env, activity, and existing surface references.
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
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
    }
    if let Some(rect) = jnivm::registered_native(
        "com/google/androidgamesdk/GameActivity",
        "onContentRectChangedNative",
    ) {
        // SAFETY: registered (JIIII)V native with live Rust-VM references.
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
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        checked_native_call(rc, &err)?;
    }
    Ok(())
}

/// `NativeGLInterface.updateKeyboardSize` — tells the engine an editor is
/// up. Without it the engine focuses a box but never starts capturing.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeGLInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn update_keyboard_size(
    native: *mut c_void,
    visible: bool,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("updateKeyboardSize is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeGLInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` has the dex descriptor above; env/class are references
    // from this Rust VM. The C++ trampoline catches exceptions from the call.
    let rc = unsafe {
        roblox_jni_invoke_keyboard_size(
            native,
            env,
            class,
            u8::from(visible),
            x,
            y,
            w,
            h,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `NativeGLInterface.syncTextboxTextAndCursorPosition2` — the per-keystroke
/// text update. Takes no box handle: it applies to whatever has focus.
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
pub unsafe fn sync_textbox(native: *mut c_void, text: &str, cursor: i32) -> Result<(), String> {
    if native.is_null() {
        return Err("syncTextboxTextAndCursorPosition2 is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let receiver = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let text = jnivm::new_string_ref(text)?;
        let mut error = [0u8; 512];
        // SAFETY: native has descriptor (Ljava/lang/String;I)V and its JNI
        // references are allocated in this Rust VM's local frame.
        let rc = unsafe {
            roblox_jni_invoke_string_int(
                native,
                env,
                receiver,
                text,
                cursor,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        checked_native_call(rc, &error)
    })
}

/// `NativeGLInterface.nativePassText` — text entered into a focused box.
///
/// `which` is the handle from `showKeyboard`, which is how the engine knows
/// which box the text belongs to.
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
pub unsafe fn pass_text(
    native: *mut c_void,
    which: i64,
    text: &str,
    flag: bool,
    cursor: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativePassText is not exported".into());
    }
    with_rust_local_frame(8, |env| {
        let receiver = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let text = jnivm::new_string_ref(text)?;
        let mut error = [0u8; 512];
        // SAFETY: native has descriptor (JLjava/lang/String;ZI)V and its JNI
        // references are allocated in this Rust VM's local frame.
        let rc = unsafe {
            roblox_jni_invoke_long_string_bool_int(
                native,
                env,
                receiver,
                which,
                text,
                u8::from(flag),
                cursor,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        checked_native_call(rc, &error)
    })
}

fn native_interface(class_name: &str) -> Result<(*mut c_void, *mut c_void), String> {
    let env = jnivm::current_env().ok_or("Rust JavaVM has not been created")?;
    let class = jnivm::class_ref(class_name)?;
    Ok((env, class))
}

fn rust_game_activity_ref() -> Result<*mut c_void, String> {
    static ACTIVITY: std::sync::OnceLock<Result<usize, String>> = std::sync::OnceLock::new();
    ACTIVITY
        .get_or_init(|| {
            jnivm::new_global_opaque_object("com/google/androidgamesdk/GameActivity")
                .map(|object| object as usize)
        })
        .clone()
        .map(|object| object as *mut c_void)
}

/// Process-wide `GameActivity` global reference owned by the Rust VM.
pub fn shared_activity_ref() -> Result<*mut c_void, String> {
    rust_game_activity_ref()
}

fn rust_surface_ref(make_new: bool) -> Result<*mut c_void, String> {
    static SURFACE: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
    let mut guard = SURFACE
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if make_new || guard.is_none() {
        let next = jnivm::new_global_opaque_object("android/view/Surface")?;
        if let Some(old) = guard.replace(next as usize)
            && let Some(vm) = jnivm::process_vm()
        {
            let _ = vm.delete_global_ref(jnivm::ObjectId::from_raw(old as u64));
        }
    }
    Ok(guard.expect("surface ref initialized") as *mut c_void)
}

/// `NativeInputInterface.nativePassMouseMove` — the path Roblox's interface
/// actually reads, as distinct from AGDK's `onTouchEventNative`.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn pass_mouse_move(
    native: *mut c_void,
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativePassMouseMove is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: same live-native and Rust-reference contract as above.
    let rc = unsafe {
        roblox_jni_invoke_mouse_move(
            native,
            env,
            class,
            x,
            y,
            dx,
            dy,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `NativeInputInterface.nativePassMouseButton`.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn pass_mouse_button(
    native: *mut c_void,
    x: f32,
    y: f32,
    down: bool,
    button: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativePassMouseButton is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_mouse_button(
            native,
            env,
            class,
            x,
            y,
            u8::from(down),
            button,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `NativeInputInterface.nativePassMouseWheel(F,F,F)` — the wheel's
/// equivalent of [`pass_mouse_button`]. `delta` is in detents, positive away
/// from the user.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn pass_mouse_wheel(
    native: *mut c_void,
    x: f32,
    y: f32,
    delta: f32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativePassMouseWheel is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_mouse_wheel(
            native,
            env,
            class,
            x,
            y,
            delta,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// Tell `PlatformParams`/`Configuration` whether this host has a
/// touchscreen, before the engine is initialised and asks.
///
/// `android::input::report_touchscreen` is the only caller and owns the
/// policy — the seat's answer, and what `RBX_RUNTIME_INPUT_TOUCH` and
/// `RBX_RUNTIME_NO_TOUCH` do to it. This is only the wire into Rust-owned
/// runtime state; `DeviceParams`/`PlatformParams` construction snapshots it, so
/// reporting must happen before engine initialization.
pub fn set_touchscreen_present(present: bool) {
    crate::hooks::set_touchscreen_present(present);
}

/// `NativeInputInterface.nativePassInput(I,F,F,I,I,I)` — one finger, one
/// call.
///
/// The descriptor is read out of this build's dex; the three `action`
/// values are `INFERRED` from mocktail. See `android::input::TOUCH_*` for
/// the constants themselves.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn pass_input(
    native: *mut c_void,
    pointer_id: i32,
    x: f32,
    y: f32,
    action: i32,
    width: i32,
    height: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativePassInput is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_input(
            native,
            env,
            class,
            pointer_id,
            x,
            y,
            action,
            width,
            height,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

// `NativeInputInterface`'s six gamepad natives. Descriptors read from the
// shipping APK's dex, not guessed; what the integer arguments *mean* is
// INFERRED and is argued out here and in `roblox_runtime::android::gamepad`.
// Callers should go through that module rather than these directly -- it is
// what holds the all-or-nothing resolution gate and the off switch.

/// `nativeGamepadConnectEventWithGamepadType(I id, I gamepadType)`.
///
/// **This build ships no type-less connect**, so there is no way to announce
/// a pad without naming a type, and no evidence available here says what the
/// ordinals are. See `android::gamepad::gamepad_type`.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn gamepad_connect(
    native: *mut c_void,
    id: i32,
    gamepad_type: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativeGamepadConnectEventWithGamepadType is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_int2(
            native,
            env,
            class,
            id,
            gamepad_type,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `nativeGamepadDisconnectEvent(I id)` — no type, because the engine kept
/// the one it was given at connect.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn gamepad_disconnect(native: *mut c_void, id: i32) -> Result<(), String> {
    if native.is_null() {
        return Err("nativeGamepadDisconnectEvent is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_int1(
            native,
            env,
            class,
            id,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `nativeGamepadButtonEvent(I id, I keyCode, I action)`.
///
/// `key_code` is read as an Android `KeyEvent.KEYCODE_BUTTON_*` and `action`
/// as `ACTION_DOWN`/`ACTION_UP`. INFERRED from the Android platform contract
/// the Java caller would have been working to; nothing observed it.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn gamepad_button(
    native: *mut c_void,
    id: i32,
    key_code: i32,
    action: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativeGamepadButtonEvent is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_int3(
            native,
            env,
            class,
            id,
            key_code,
            action,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `nativeGamepadAxisEvent(I id, I axis, F x, F y, F z)`.
///
/// Three floats read as a `Vector3`, which is what Roblox's Lua
/// `InputObject.Position` is for a thumbstick. INFERRED with no control
/// behind it — the TV-remote family has no axis method to difference against.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn gamepad_axis(
    native: *mut c_void,
    id: i32,
    axis: i32,
    x: f32,
    y: f32,
    z: f32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativeGamepadAxisEvent is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_axis(
            native,
            env,
            class,
            id,
            axis,
            x,
            y,
            z,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `nativeSetGamepadSupportedKeyWithGamepadType(I id, I keyCode, Z supported, I gamepadType)`
/// — one call per button, before any button event.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn gamepad_supported_key(
    native: *mut c_void,
    id: i32,
    key_code: i32,
    supported: bool,
    gamepad_type: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativeSetGamepadSupportedKeyWithGamepadType is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_supported_key(
            native,
            env,
            class,
            id,
            key_code,
            u8::from(supported),
            gamepad_type,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

/// `nativeSetGamepadSupportedMotionWithGamepadType(I id, I axis, I source, Z supported, I gamepadType)`.
///
/// The middle pair is read as Android's `(axis, source)` motion-range key.
/// The least established of the six: `(IIIZI)` has one more `int` than the
/// key variant and nothing to difference it against.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeInputInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn gamepad_supported_motion(
    native: *mut c_void,
    id: i32,
    axis: i32,
    source: i32,
    supported: bool,
    gamepad_type: i32,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativeSetGamepadSupportedMotionWithGamepadType is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeInputInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` and the JNI references satisfy the trampoline contract.
    let rc = unsafe {
        roblox_jni_invoke_supported_motion(
            native,
            env,
            class,
            id,
            axis,
            source,
            u8::from(supported),
            gamepad_type,
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    checked_native_call(rc, &error)
}

pub fn window_focus(handle: i64, focused: bool) -> Result<Option<()>, String> {
    if handle == 0 {
        return Err("no JavaVM, or no native handle".into());
    }
    let env = jnivm::current_env().ok_or("no JavaVM, or no native handle")?;
    let Some(native) = jnivm::registered_native(
        "com/google/androidgamesdk/GameActivity",
        "onWindowFocusChangedNative",
    ) else {
        return Ok(None);
    };
    let activity = rust_game_activity_ref()?;
    let mut err = [0u8; 512];
    // SAFETY: registered (JZ)V native with live Rust-VM references.
    let rc = unsafe {
        roblox_jni_invoke_long_bool(
            native,
            env,
            activity,
            handle,
            u8::from(focused),
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    checked_native_call(rc, &err).map(Some)
}

/// `onSurfaceRedrawNeededNative` — the "repaint now" nudge, driven from
/// X11 `Expose`.
pub fn surface_redraw_needed(handle: i64) -> Result<Option<()>, String> {
    if handle == 0 {
        return Err("no JavaVM, or no native handle".into());
    }
    let env = jnivm::current_env().ok_or("no JavaVM, or no native handle")?;
    let Some(native) = jnivm::registered_native(
        "com/google/androidgamesdk/GameActivity",
        "onSurfaceRedrawNeededNative",
    ) else {
        return Ok(None);
    };
    let activity = rust_game_activity_ref()?;
    let surface = rust_surface_ref(false)?;
    let mut err = [0u8; 512];
    // SAFETY: registered (JLandroid/view/Surface;)V native with live Rust refs.
    let rc = unsafe {
        roblox_jni_invoke_long_object(
            native,
            env,
            activity,
            handle,
            surface,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    checked_native_call(rc, &err).map(Some)
}

/// `GameActivity.setInputConnectionNative` — hands the engine the
/// `InputConnection` it will later call `setState`/`setSoftKeyboardActive`/
/// `restartInput` on. Meant to be driven once, early (see the call site in
/// `load.rs`), not per frame — the engine keeps the first object it receives.
pub fn set_input_connection(handle: i64) -> Result<Option<()>, String> {
    let Some(native) = jnivm::registered_native(
        "com/google/androidgamesdk/GameActivity",
        "setInputConnectionNative",
    ) else {
        return Ok(None);
    };
    let activity = rust_game_activity_ref()?;
    with_rust_local_frame(8, |env| {
        let connection =
            jnivm::new_opaque_object("com/google/androidgamesdk/gametextinput/InputConnection")?;
        let mut error = [0u8; 512];
        // SAFETY: the callback pointer came from this Rust VM's native table;
        // both jobjects belong to this VM, with connection scoped to this frame.
        let rc = unsafe {
            roblox_jni_invoke_long_object(
                native,
                env,
                activity,
                handle,
                connection,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        if rc == 0 {
            Ok(Some(()))
        } else {
            Err(take_err_buf(&error))
        }
    })
}

/// Bumped on every `InputConnection.setState`/`restartInput` the engine has
/// made — the outbound half of the IME contract, as distinct from
/// [`textbox_generation`]'s focus-change counter driven by `showKeyboard`.
pub fn ime_state_generation() -> u32 {
    ime_snapshot().generation
}

/// Whether the engine last asked for a soft keyboard via
/// `InputConnection.setSoftKeyboardActive`. Not currently wired to
/// anything — `updateKeyboardSize` remains the outbound acknowledgement
/// path (see `android::input`'s `keyboard_report_enabled` doc) — kept
/// available for whichever future change replaces it, so that decision
/// does not also have to rediscover how to read this flag.
pub fn ime_soft_keyboard_active() -> bool {
    ime_snapshot().soft_keyboard_active
}

/// The text `InputConnection.setState` last reported, i.e. what the engine
/// itself currently believes the focused field contains — the "real"
/// contents `android::input`'s reseed should prefer over `showKeyboard`'s
/// one-shot byte array once a `setState` has actually been observed for
/// the current focus.
pub fn ime_state_text() -> String {
    ime_snapshot().text
}

/// The selection `InputConnection.setState` last reported, as a
/// `(start, end)` char-offset pair. Roblox's own text boxes are
/// single-caret in practice, so `android::input` collapses this to
/// `end` for its own caret; the pair is returned as-is in case a future
/// caller needs a real selection range.
pub fn ime_state_selection() -> (i32, i32) {
    let state = ime_snapshot();
    (state.selection_start, state.selection_end)
}

pub fn test_focus_textbox(handle: i64, text: &str, info: RawTextBoxInfo) {
    crate::hooks::textbox_focused(
        handle,
        text,
        Some(crate::hooks::NativeTextBoxInfo {
            x: info.x,
            y: info.y,
            width: info.width,
            height: info.height,
            font_size: info.font_size,
            multiline: info.multiline,
            x_alignment: info.x_alignment,
            y_alignment: info.y_alignment,
            text_color: info.text_color,
            font: info.font,
            text_input_type: info.text_input_type,
            return_key_type: info.return_key_type,
            manual_focus_release: info.manual_focus_release,
            text_wrapped: info.text_wrapped,
            editable: info.editable,
            padding_left: info.padding_left,
            padding_top: info.padding_top,
            padding_right: info.padding_right,
            padding_bottom: info.padding_bottom,
        }),
    );
}

/// Clear whatever [`test_focus_textbox`] focused.
pub fn test_blur_textbox() {
    crate::hooks::textbox_blurred();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textbox_info_arrives_slot_for_slot() {
        test_focus_textbox(
            42,
            "hello",
            RawTextBoxInfo {
                x: 1.5,
                y: 2.5,
                width: 3.5,
                height: 4.5,
                font_size: 5.5,
                multiline: 1,
                x_alignment: 6,
                y_alignment: 7,
                text_color: 8,
                font: 9,
                text_input_type: 10,
                return_key_type: 11,
                manual_focus_release: 0,
                text_wrapped: 1,
                editable: 0,
                padding_left: 0.0,
                padding_top: 0.0,
                padding_right: 0.0,
                padding_bottom: 0.0,
            },
        );

        assert_eq!(focused_textbox(), Some(42));
        assert_eq!(
            focused_textbox_info(),
            Some(RawTextBoxInfo {
                x: 1.5,
                y: 2.5,
                width: 3.5,
                height: 4.5,
                font_size: 5.5,
                multiline: 1,
                x_alignment: 6,
                y_alignment: 7,
                text_color: 8,
                font: 9,
                text_input_type: 10,
                return_key_type: 11,
                manual_focus_release: 0,
                text_wrapped: 1,
                editable: 0,
                padding_left: 0.0,
                padding_top: 0.0,
                padding_right: 0.0,
                padding_bottom: 0.0,
            })
        );

        test_blur_textbox();
        assert_eq!(focused_textbox(), None);
        assert_eq!(focused_textbox_info(), None);

        crate::hooks::textbox_focused(7, "hello", None);
        assert_eq!(focused_textbox(), Some(7));
        assert_eq!(focused_textbox_info(), None);

        test_blur_textbox();
    }
}

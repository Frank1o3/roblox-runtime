const SOURCE_MOUSE: i32 = 0x0000_2002;
const SOURCE_TOUCHSCREEN: i32 = 0x0000_1002;
const SOURCE_KEYBOARD: i32 = 0x0000_0101;
const TOOL_TYPE_FINGER: i32 = 1;
const TOOL_TYPE_MOUSE: i32 = 3;

fn deliver_motion(
    handle: i64,
    event: crate::hooks::MotionEventData,
) -> Result<Option<bool>, String> {
    if handle == 0 {
        return Err("no JavaVM, or no native handle".into());
    }
    let Some(native) = jnivm::registered_native(
        "com/google/androidgamesdk/GameActivity",
        "onTouchEventNative",
    ) else {
        return Ok(None);
    };
    let activity = rust_game_activity_ref()?;
    with_rust_local_frame(8, |env| {
        let event_ref = jnivm::new_opaque_object("android/view/MotionEvent")?;
        let event_id = jnivm::ObjectId::from_raw(event_ref as usize as u64);
        let pointer_count = event.pointers.len() as i32;
        let device_id = event.device_id;
        let source = event.source;
        let action = event.action;
        let event_time = event.event_time;
        let down_time = event.down_time;
        let flags = event.flags;
        let meta_state = event.meta_state;
        let action_button = event.action_button;
        let button_state = event.button_state;
        crate::hooks::insert_motion_event(event_id, event);
        let mut consumed = 0u8;
        let mut error = [0u8; 512];
        // SAFETY: native is the registered GameActivity onTouchEventNative
        // callback; env, activity, and event_ref belong to this Rust VM.
        let rc = unsafe {
            roblox_jni_invoke_touch(
                native,
                env,
                activity,
                handle,
                event_ref,
                pointer_count,
                0,
                device_id,
                source,
                action,
                event_time,
                down_time,
                flags,
                meta_state,
                action_button,
                button_state,
                0,
                0,
                1.0,
                1.0,
                &mut consumed,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        crate::hooks::remove_motion_event(event_id);
        checked_native_call(rc, &error)?;
        Ok(Some(consumed != 0))
    })
}

/// Deliver a synthesised mouse pointer event through `onTouchEventNative`.
///
/// `action` is an Android `MotionEvent.ACTION_*` constant. Returns
/// `Ok(Some(consumed))` on success; `Ok(None)` if `onTouchEventNative` has
/// not been registered yet, which happens for every call that arrives
/// before `initializeNativeCode` has finished — a normal race during
/// startup, not a failure. `x`/`y` are window-relative pixels, matching the
/// `dpiScale = 1.0` roblox-runtime reports in `PlatformParams`.
#[allow(clippy::too_many_arguments)]
pub fn touch(
    handle: i64,
    action: i32,
    x: f32,
    y: f32,
    button_state: i32,
    action_button: i32,
    event_time_ms: i64,
    down_time_ms: i64,
) -> Result<Option<bool>, String> {
    deliver_motion(
        handle,
        crate::hooks::MotionEventData {
            device_id: 1,
            source: SOURCE_MOUSE,
            action,
            event_time: event_time_ms,
            down_time: down_time_ms,
            flags: 0,
            meta_state: 0,
            action_button,
            button_state,
            tool_type: TOOL_TYPE_MOUSE,
            vscroll: 0.0,
            hscroll: 0.0,
            pointers: vec![crate::hooks::MotionPointer { id: 0, x, y }],
        },
    )
}

/// One finger on the glass.
///
/// `id` is Android's stable *pointer id*, not the position of this contact in
/// the slice — the slice's order is the pointer *index*, and the two stop
/// agreeing the moment a finger that is not the last one lifts.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchContact {
    pub id: i32,
    pub x: f32,
    pub y: f32,
}

/// Deliver a set of finger contacts through `onTouchEventNative`.
///
/// `contacts` is every contact still on the glass in pointer-index order,
/// including the one being lifted on an up action — Android reports a
/// departing pointer in the array of the event that says it left. `action`
/// is already packed with the pointer index for `ACTION_POINTER_DOWN`/`_UP`;
/// `android::input` owns that arithmetic. See `touch`'s doc comment for the
/// `Ok(None)` convention.
pub fn touch_multi(
    handle: i64,
    action: i32,
    contacts: &[TouchContact],
    event_time_ms: i64,
    down_time_ms: i64,
) -> Result<Option<bool>, String> {
    if contacts.is_empty() {
        return Err("a touch event with no contacts".into());
    }
    let pointers = contacts
        .iter()
        .map(|contact| crate::hooks::MotionPointer {
            id: contact.id,
            x: contact.x,
            y: contact.y,
        })
        .collect();
    deliver_motion(
        handle,
        crate::hooks::MotionEventData {
            device_id: 1,
            source: SOURCE_TOUCHSCREEN,
            action,
            event_time: event_time_ms,
            down_time: down_time_ms,
            flags: 0,
            meta_state: 0,
            action_button: 0,
            button_state: 0,
            tool_type: TOOL_TYPE_FINGER,
            vscroll: 0.0,
            hscroll: 0.0,
            pointers,
        },
    )
}

/// Deliver a wheel movement through `onTouchEventNative` as ACTION_SCROLL.
///
/// `hscroll`/`vscroll` are detents, positive right and positive away from
/// the user, which is what `MotionEvent.AXIS_HSCROLL`/`AXIS_VSCROLL`
/// document. See `touch`'s doc comment for the `Ok(None)` convention.
pub fn scroll(
    handle: i64,
    x: f32,
    y: f32,
    hscroll: f32,
    vscroll: f32,
    event_time_ms: i64,
) -> Result<Option<bool>, String> {
    deliver_motion(
        handle,
        crate::hooks::MotionEventData {
            device_id: 1,
            source: SOURCE_MOUSE,
            // AMOTION_EVENT_ACTION_SCROLL.
            action: 8,
            event_time: event_time_ms,
            down_time: event_time_ms,
            flags: 0,
            meta_state: 0,
            action_button: 0,
            button_state: 0,
            tool_type: TOOL_TYPE_MOUSE,
            vscroll,
            hscroll,
            pointers: vec![crate::hooks::MotionPointer { id: 0, x, y }],
        },
    )
}

/// Deliver a synthesised key event through `onKeyDownNative`/`onKeyUpNative`.
///
/// See `touch`'s doc comment for the `Ok(None)` convention.
#[allow(clippy::too_many_arguments)]
pub fn key(
    handle: i64,
    down: bool,
    key_code: i32,
    scan_code: i32,
    meta_state: i32,
    repeat_count: i32,
    unicode_char: i32,
    event_time_ms: i64,
    down_time_ms: i64,
) -> Result<Option<bool>, String> {
    if handle == 0 {
        return Err("no JavaVM, or no native handle".into());
    }
    let name = if down {
        "onKeyDownNative"
    } else {
        "onKeyUpNative"
    };
    let Some(native) = jnivm::registered_native("com/google/androidgamesdk/GameActivity", name)
    else {
        return Ok(None);
    };
    let activity = rust_game_activity_ref()?;
    with_rust_local_frame(8, |env| {
        let event_ref = jnivm::new_opaque_object("android/view/KeyEvent")?;
        let event_id = jnivm::ObjectId::from_raw(event_ref as usize as u64);
        crate::hooks::insert_key_event(
            event_id,
            crate::hooks::KeyEventData {
                device_id: 1,
                source: SOURCE_KEYBOARD,
                action: if down { 0 } else { 1 },
                event_time: event_time_ms,
                down_time: down_time_ms,
                flags: 0,
                meta_state,
                modifiers: meta_state,
                repeat_count,
                key_code,
                scan_code,
                unicode_char,
            },
        );
        let mut consumed = 0u8;
        let mut error = [0u8; 512];
        // SAFETY: native is the registered GameActivity key callback; env,
        // activity, and event_ref belong to this Rust VM.
        let rc = unsafe {
            roblox_jni_invoke_key_event(
                native,
                env,
                activity,
                handle,
                event_ref,
                &mut consumed,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        crate::hooks::remove_key_event(event_id);
        checked_native_call(rc, &error)?;
        Ok(Some(consumed != 0))
    })
}

unsafe extern "C" {
    fn roblox_registered_natives(class_name: *const c_char, out: *mut c_char, n: usize) -> c_int;
    fn roblox_jni_invoke_object0(
        function: *mut c_void,
        env: *mut c_void,
        receiver: *mut c_void,
        result: *mut *mut c_void,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
}

/// Record the game's NativeHelper callback in the runtime's shared join state.
pub fn note_game_loaded(place_id: i64) {
    crate::hooks::note_game_loaded(place_id);
}

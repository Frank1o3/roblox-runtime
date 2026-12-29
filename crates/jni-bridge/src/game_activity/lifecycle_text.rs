/// One `GameActivity` native shaped `(J)V` — `onPauseNative`,
/// `onStopNative`, `onSurfaceDestroyedNative`, and `terminateNativeCode`
/// at teardown. `Ok(None)` when `native_name` was never registered —
/// treated as "did not happen" rather than an error, matching
/// `touch`/`key`'s convention.
pub fn lifecycle(handle: i64, native_name: &str) -> Result<Option<()>, String> {
    if handle == 0 {
        return Err("no JavaVM, or no native handle".into());
    }
    let env = jnivm::current_env().ok_or("no JavaVM, or no native handle")?;
    let Some(native) =
        jnivm::registered_native("com/google/androidgamesdk/GameActivity", native_name)
    else {
        return Ok(None);
    };
    let activity = rust_game_activity_ref()?;
    let mut err = [0u8; 512];
    // SAFETY: registered (J)V GameActivity native called with live Rust-VM
    // env and global activity reference.
    let rc = unsafe {
        roblox_jni_invoke_long(
            native,
            env,
            activity,
            handle,
            err.as_mut_ptr() as *mut c_char,
            err.len(),
        )
    };
    checked_native_call(rc, &err).map(Some)
}

/// `onWindowFocusChangedNative(hasFocus)`. `start` already drives the
/// `true` case inline at bring-up; this is for the `false` case Android
/// sends immediately before `onPauseNative` when a run ends.
/// `GameActivity.onTextInputEventNative` — the whole field contents.
///
/// Android text fields receive state, not keystrokes, which is why keys
/// alone left the login form's boxes empty.
pub fn text_input(handle: i64, text: &str, sel_start: i32, sel_end: i32) -> Result<(), String> {
    let native = jnivm::registered_native(
        "com/google/androidgamesdk/GameActivity",
        "onTextInputEventNative",
    )
    .ok_or("onTextInputEventNative was never registered")?;
    let activity = rust_game_activity_ref()?;
    with_rust_local_frame(8, |env| {
        let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
        let thread = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
        let state_class = vm
            .find_or_define_class("com/google/androidgamesdk/gametextinput/State")
            .map_err(|error| error.to_string())?;
        let state = vm
            .new_local_object(&thread, state_class, jnivm::ObjectValue::Opaque)
            .map_err(|error| error.to_string())?;
        let string_class = vm
            .find_or_define_class("java/lang/String")
            .map_err(|error| error.to_string())?;
        let text = vm
            .new_local_object(
                &thread,
                string_class,
                jnivm::ObjectValue::String(text.encode_utf16().collect()),
            )
            .map_err(|error| error.to_string())?;
        for (name, descriptor, value) in [
            (
                "text",
                "Ljava/lang/String;",
                jnivm::JniValue::Object(Some(text)),
            ),
            ("selectionStart", "I", jnivm::JniValue::Int(sel_start)),
            ("selectionEnd", "I", jnivm::JniValue::Int(sel_end)),
            ("composingRegionStart", "I", jnivm::JniValue::Int(-1)),
            ("composingRegionEnd", "I", jnivm::JniValue::Int(-1)),
        ] {
            let field = vm
                .find_field(state_class, name, descriptor, false)
                .map_err(|error| error.to_string())?;
            vm.set_field_value(field, Some(state), value)
                .map_err(|error| error.to_string())?;
        }
        let mut error = [0u8; 512];
        // SAFETY: native is the registered (J, State) callback; the activity
        // reference is global and the State belongs to this local frame.
        let rc = unsafe {
            roblox_jni_invoke_long_object(
                native,
                env,
                activity,
                handle,
                state.raw() as usize as *mut c_void,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(take_err_buf(&error))
        }
    })
}

/// `NativeGLInterface.nativePassKeyEvent` — Roblox's own keyboard path.
/// The native takes the physical scan code followed by the Android keycode.
///
/// # Safety
///
/// `native` must be the live exported JNI native for `NativeGLInterface`,
/// obtained from the mapped `libroblox.so`, which the runtime does not unload.
/// The Rust VM supplies the `JNIEnv` and class reference.
pub unsafe fn pass_key_event(
    native: *mut c_void,
    down: bool,
    scan_code: i32,
    key_code: i32,
    is_repeat: bool,
) -> Result<(), String> {
    if native.is_null() {
        return Err("nativePassKeyEvent is not exported".into());
    }
    let (env, class) = native_interface("com/roblox/engine/jni/NativeGLInterface")?;
    let mut error = [0u8; 512];
    // SAFETY: `native` has the dex descriptor above and env/class belong to the
    // Rust VM. The C++ boundary preserves the former forwarder's catch behavior.
    let rc = unsafe {
        roblox_jni_invoke_key(
            native,
            env,
            class,
            u8::from(down),
            scan_code,
            key_code,
            u8::from(is_repeat),
            error.as_mut_ptr() as *mut c_char,
            error.len(),
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(take_err_buf(&error))
    }
}

/// Which text box the engine has focus in, learned from `showKeyboard`.
/// `None` when nothing is focused — text must then not be sent at all,
/// rather than sent to handle 0, which is what left the login form empty.
pub fn focused_textbox() -> Option<i64> {
    match crate::hooks::textbox_handle() {
        0 => None,
        h => Some(h),
    }
}

pub fn textbox_generation() -> u32 {
    crate::hooks::textbox_generation()
}

pub fn textbox_property_generation() -> u32 {
    crate::hooks::textbox_property_generation()
}

/// The spec for the editor that has to be drawn over the focused text box,
/// as the engine handed it to `showKeyboard`.
///
/// Layout must match `RobloxRuntimeTextBoxInfo` in `crates/native-sys/native/android_classes.cpp`
/// field-for-field — this is a `#[repr(C)]` mirror, not a coincidence.
///
/// The fourteen values are `NativeTextBoxInfo`'s constructor arguments,
/// `(FFFFFZIIIIIIZZ)`. Slots that have been identified by watching real
/// boxes on the Login screen carry a name; the rest keep their slot number,
/// because the APK's declarations give the class's field list sorted by
/// name and never say which order the constructor takes them in. The long
/// comment on `RobloxRuntimeTextBoxInfo` in `crates/native-sys/native/android_classes.cpp` has the
/// captured numbers and the argument from each of them; read it before
/// renaming anything here.
///
/// Do not assume a numbered slot means what the field list's reading order
/// would suggest. That guess put `textColor` at slot 7 and it is at slot 8.
///
/// **`x_alignment`/`y_alignment` (slots 6/7) are confirmed, not
/// `INFERRED`, as of 2026-08-30** -- corroborated rather than guessed, by
/// mocktail's `NativeTextBoxInfo` constructor
/// (`~/Projects/mocktail/src/jnivm/jnivm.cc:4016-4024`, Apache-2.0), which
/// declares the same six ints in the order `xAlignment, yAlignment,
/// textColor, font, textInputType, returnKeyType`. That order is a fact
/// about Roblox's platform API and is taken as one; the values this
/// struct actually carries were captured from roblox-runtime's own boxes and are
/// not mocktail's. See the long comment on `RobloxRuntimeTextBoxInfo` in
/// `crates/native-sys/native/android_classes.cpp` for the rest of the reasoning, and for
/// what these names are evidence of: two positional readings of the same
/// constructor agreeing, not a reflection of the real Java class.
///
/// Every slot but the fifteenth carries a name as of 2026-09-04.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawTextBoxInfo {
    /// Left edge in surface pixels. Observed 470 for two boxes on a
    /// 1280-wide surface, one of them 340 wide, and 470 = (1280-340)/2.
    pub x: f32,
    /// Top edge in surface pixels; the coordinate that differed between two
    /// vertically stacked login fields.
    pub y: f32,
    pub width: f32,
    /// `INFERRED`. Observed 22 against a `font_size` of 16, and a 22px line
    /// box holding 16pt text is a text field where the reverse is not
    /// anything. Slots 3 and 4 are the two floats no observation has yet
    /// told apart.
    pub height: f32,
    /// `INFERRED`; see [`RawTextBoxInfo::height`].
    pub font_size: f32,
    /// Roblox's `TextBox.MultiLine`. Slot 5, settled 2026-09-04 by
    /// mocktail's constructor placing `textWrapped` at slot 13 -- which
    /// leaves 5 as the only candidate this project's own captures could
    /// not rule out. See `RobloxRuntimeTextBoxInfo` for both halves.
    pub multiline: i32,
    /// Roblox's `Enum.TextXAlignment`: `Left` = 0, `Right` = 1,
    /// `Center` = 2. Confirmed as slot 6 by mocktail's constructor field
    /// order; see this struct's own doc comment.
    ///
    /// **The ordinal-to-name mapping was wrong here until 2026-09-26.**
    /// This comment used to read `Left = 0, Center = 1, Right = 2` --
    /// alphabetical order, not Roblox's -- and nothing in this project had
    /// ever caught it: every real box captured so far reports `0`
    /// (`create.roblox.com/docs/reference/engine/enums/TextXAlignment`
    /// and `robloxapi.github.io/ref/enum/TextXAlignment.html`, checked
    /// against each other, both give `Left=0, Right=1, Center=2` -- the
    /// enum was reindexed at some point in Roblox's history, swapping
    /// `Right` and `Center`, and this struct's comment had the pre-reindex
    /// order). Fixed alongside `gtk_xalign` in
    /// `crates/roblox-runtime-shell/src/host_window.rs`, which is where the wrong
    /// ordinal actually reached a pixel: it drew `Right`-styled boxes
    /// centred and `Center`-styled boxes flush right.
    pub x_alignment: i32,
    /// Roblox's `Enum.TextYAlignment`: `Top` = 0, `Center` = 1,
    /// `Bottom` = 2. Confirmed as slot 7 alongside `x_alignment`.
    pub y_alignment: i32,
    /// Packed ARGB. Observed `0xffd5d5dd` on both login boxes, which is
    /// what identified this slot: nothing else in the class is a colour.
    pub text_color: i32,
    /// Roblox's font id for this box. Slot 9, which is what
    /// `editor_font::font_slot` already defaulted to.
    pub font: i32,
    /// Roblox's own input-type enum, not Android's `InputType`: the two
    /// login boxes reported 5 and 7, which are far too small for Android's
    /// packed class-plus-variation words. Slot 10.
    pub text_input_type: i32,
    /// Which action key the box asks for -- the two login boxes differed
    /// here, Next against Done. Slot 11.
    pub return_key_type: i32,
    /// Observed 1 on two single-line login fields, so this is *not*
    /// `multiline` — that is slot 5 or slot 13. Settling which wants a box
    /// that genuinely differs, such as an in-experience chat entry.
    /// Slot 12. Both login boxes reported 1.
    pub manual_focus_release: i32,
    /// Slot 13, which is what settles [`RawTextBoxInfo::multiline`].
    pub text_wrapped: i32,
    /// The fifteenth constructor slot. The dex signature is
    /// `(FFFFFZIIIIIIZZZ)` -- three trailing booleans, not two -- and
    /// omitting this one made the whole hook fail to match. Unnamed
    /// because nothing has established what it means, only that it exists.
    pub z14: i32,
}

/// The focused box's spec, or `None` when nothing is focused or the engine
/// gave roblox-runtime no `NativeTextBoxInfo` for it.
///
/// `None` is not a zeroed box. A caller must not fall back to drawing an
/// editor at the origin: an editor in the wrong place reads as a layout bug
/// and hides the fact that the value never arrived.
/// How many times the engine has announced that it is starting an experience.
pub fn experiences_started() -> u32 {
    crate::hooks::experiences_started()
}

/// How many times the engine has reported a nonzero place finished loading.
pub fn games_loaded() -> u32 {
    crate::hooks::games_loaded()
}

/// The most recent nonzero loaded place id, or 0 if none has been reported.
pub fn last_place() -> i64 {
    crate::hooks::last_place()
}

#[cfg(test)]
mod join_completion_tests {
    #[test]
    fn app_shell_place_zero_does_not_count_as_an_experience_load() {
        let before_count = super::games_loaded();
        let before_place = super::last_place();

        super::note_game_loaded(0);
        assert_eq!(super::games_loaded(), before_count);
        assert_eq!(super::last_place(), before_place);

        super::note_game_loaded(123_456_789);
        assert_eq!(super::games_loaded(), before_count + 1);
        assert_eq!(super::last_place(), 123_456_789);
    }
}

/// `NativeGLInterface.nativeGetTextBoxInfo()` — the focused box's geometry
/// asked for now, rather than remembered from `showKeyboard`.
///
/// **Not a replacement for [`focused_textbox_info`], a second opinion when
/// that one is unusable.** The engine volunteers a spec at focus time and
/// sometimes volunteers it too early: Roblox's search modal is focused with
/// `w=0 h=0` and this call returns real geometry for the same box about a
/// second later. It is also null for the whole of the sign-in page, so
/// `Ok(None)` is an ordinary answer and not a failure.
///
/// `native` is `Java_com_roblox_engine_jni_NativeGLInterface_nativeGetTextBoxInfo`,
/// resolved by the loader. Calling this costs a JNI call and a Java object,
/// so the caller owns the decision about how often — see `sync_text_overlay`.
///
/// # Safety
///
/// `native` must be a live pointer to the exported JNI native this call
/// names, obtained via [`Library::symbol`] (or the module-level dlsym
/// equivalent) against a `libroblox.so` roblox-runtime has `dlopen`'d and never
/// `dlclose`s. The Rust VM supplies the `JNIEnv` and class reference; the
/// native's returned object must be a Rust VM reference created by the
/// registered `NativeTextBoxInfo` factory.
pub unsafe fn textbox_info_now(native: *mut c_void) -> Result<Option<RawTextBoxInfo>, String> {
    if native.is_null() {
        return Err("nativeGetTextBoxInfo is not exported".into());
    }

    let vm = jnivm::process_vm().ok_or("Rust JavaVM has not been created")?;
    let vm_env = vm.get_env().unwrap_or_else(|| vm.attach_current_thread());
    vm.push_local_frame(&vm_env, 16)
        .map_err(|error| format!("could not open JNI local frame: {error}"))?;

    let result = (|| {
        let env = jnivm::current_env().ok_or("Rust JNIEnv is unavailable")?;
        let class = jnivm::class_ref("com/roblox/engine/jni/NativeGLInterface")?;
        let mut object = std::ptr::null_mut();
        let mut error = [0u8; 512];
        // SAFETY: caller guarantees the live JNI native; env/class belong to
        // this Rust VM, and the C++ trampoline catches native exceptions.
        let rc = unsafe {
            roblox_jni_invoke_object0(
                native,
                env,
                class,
                &mut object,
                error.as_mut_ptr() as *mut c_char,
                error.len(),
            )
        };
        if rc != 0 {
            return Err(take_err_buf(&error));
        }
        if object.is_null() {
            return Ok(None);
        }
        let Some(info) = crate::hooks::take_native_text_box_info(jnivm::ObjectId::from_raw(
            object as usize as u64,
        )) else {
            return Ok(None);
        };
        Ok(Some(RawTextBoxInfo {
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
            z14: info.z14,
        }))
    })();

    let pop = vm.pop_local_frame(&vm_env, None);
    match (result, pop) {
        (Ok(info), Ok(_)) => Ok(info),
        (Err(error), _) => Err(error),
        (Ok(_), Err(error)) => Err(format!("could not close JNI local frame: {error}")),
    }
}

pub fn focused_textbox_info() -> Option<RawTextBoxInfo> {
    crate::hooks::textbox_info().map(|info| RawTextBoxInfo {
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
        z14: info.z14,
    })
}

/// Every native the engine has registered on `class_name`, and where each
/// points, or an empty list when it has registered none.
///
/// **This answers a question that has been argued rather than looked up.**
/// A native registered through `RegisterNatives` never appears in `nm -D`,
/// so an exported-symbol table says nothing about whether the engine drives
/// a class -- and `docs/HANDOVER.md` concluded for weeks that voice chat's
/// downlink "cannot be written" from exactly that absence. roblox-runtime has
/// depended on the distinction since `terminateNativeCode` (see
/// `crates/native-sys/native/game_activity.cpp`) without being able to see it.
///
/// The pointer is reported beside the name because "registered" and
/// "registered to something real" are different claims.
pub fn registered_natives(class_name: &str) -> String {
    let Ok(c) = CString::new(class_name) else {
        return String::new();
    };
    let mut buf = vec![0u8; 8192];
    // SAFETY: both buffers outlive the call and their lengths are passed.
    let n = unsafe {
        roblox_registered_natives(c.as_ptr(), buf.as_mut_ptr() as *mut c_char, buf.len())
    };
    if n < 0 {
        return String::new();
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// The focused box's contents, as the engine reported them at focus time.
pub fn textbox_text() -> String {
    crate::hooks::textbox_text()
}

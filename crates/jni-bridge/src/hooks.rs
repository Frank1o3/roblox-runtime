//! Rust implementations of the Android and Roblox Java hooks required by the
//! observed compatibility surface.

use jnivm::{JniValue, ObjectValue, ThreadEnv, Vm};
use std::collections::HashMap;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32, Ordering};

use std::sync::{Mutex, Once, OnceLock};

static MICROPHONE_PERMISSION_GRANTED: AtomicBool = AtomicBool::new(false);

pub fn microphone_permission_granted() -> bool {
    MICROPHONE_PERMISSION_GRANTED.load(std::sync::atomic::Ordering::Acquire)
}

pub fn set_microphone_permission_granted(granted: bool) {
    MICROPHONE_PERMISSION_GRANTED.store(granted, std::sync::atomic::Ordering::Release);
}

fn attached_thread_env(vm: &Vm) -> ThreadEnv {
    vm.get_env().unwrap_or_else(|| vm.attach_current_thread())
}

include!("hooks/runtime_state.rs");
include!("hooks/init_params.rs");
include!("hooks/builtins.rs");
include!("hooks/flags.rs");
include!("hooks/platform.rs");
include!("hooks/audio.rs");
include!("hooks/native_helper.rs");

/// Register the runtime-owned Android and Roblox Java methods in the Rust VM.
pub fn register(vm: &Vm) -> Result<(), String> {
    install_builtin_methods(vm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_android_and_roblox_hooks_register_in_the_bridge() {
        let vm = Vm::new();
        let _env = vm.attach_current_thread();
        register(&vm).unwrap();

        let locale = vm
            .find_class("com/roblox/engine/jni/locale/NativeLocaleJavaInterface")
            .unwrap();
        let get_locale = vm
            .find_method(locale, "getLocale", "()Ljava/lang/String;", true)
            .unwrap();
        assert!(vm.method_info(get_locale).unwrap().4);

        let activity = vm.find_class("android/app/ActivityThread").unwrap();
        let current = vm
            .find_method(
                activity,
                "currentActivityThread",
                "()Landroid/app/ActivityThread;",
                true,
            )
            .unwrap();
        assert!(vm.method_info(current).unwrap().4);
    }

    #[test]
    fn shell_flag_callback_returns_a_non_null_string_array() {
        let vm = Vm::new();
        let env = vm.attach_current_thread();
        register(&vm).unwrap();

        let helper_class = vm
            .find_class("com/roblox/client/startup/NativeHelper")
            .unwrap();
        let helper = vm
            .new_local_object(&env, helper_class, ObjectValue::Opaque)
            .unwrap();
        let method = vm
            .find_method(
                helper_class,
                "gameActivity_getShellFlagKeys",
                "()[Ljava/lang/String;",
                false,
            )
            .unwrap();
        let JniValue::Object(Some(array)) = vm.invoke_method(method, Some(helper), &[]).unwrap()
        else {
            panic!("shell flag callback returned null");
        };
        assert_eq!(vm.object_array_length(&env, array).unwrap(), 0);

        let populated = new_shell_flag_keys_array(
            &vm,
            &env,
            &["FFlagExample".to_owned(), "FIntExample".to_owned()],
        )
        .unwrap();
        assert_eq!(vm.object_array_length(&env, populated).unwrap(), 2);
        let first = vm
            .object_array_element(&env, populated, 0)
            .unwrap()
            .unwrap();
        assert_eq!(
            vm.object_value(&env, first).unwrap(),
            ObjectValue::String("FFlagExample".encode_utf16().collect())
        );
    }

    #[test]
    fn init_params_pioneer_place_id_defaults_to_no_pioneer_launch() {
        let vm = Vm::new();
        let env = vm.attach_current_thread();
        register(&vm).unwrap();

        let class = vm
            .find_class("com/roblox/engine/jni/autovalue/InitParams")
            .unwrap();
        let object = vm
            .new_local_object(&env, class, ObjectValue::Opaque)
            .unwrap();
        let method = vm
            .find_method(class, "pioneerPlaceId", "()J", false)
            .unwrap();
        assert_eq!(
            vm.invoke_method(method, Some(object), &[]).unwrap(),
            JniValue::Long(0)
        );
    }

    #[test]
    fn motion_and_key_event_hooks_serve_rust_owned_event_data() {
        let vm = Vm::new();
        let env = vm.attach_current_thread();
        register(&vm).unwrap();

        let motion_class = vm.find_class("android/view/MotionEvent").unwrap();
        let motion = vm
            .new_local_object(&env, motion_class, ObjectValue::Opaque)
            .unwrap();
        insert_motion_event(
            motion,
            MotionEventData {
                device_id: 1,
                source: 0x0000_1002,
                action: 5,
                event_time: 100,
                down_time: 50,
                flags: 0,
                meta_state: 0,
                action_button: 0,
                button_state: 0,
                tool_type: 1,
                vscroll: -1.5,
                hscroll: 2.0,
                pointers: vec![
                    MotionPointer {
                        id: 4,
                        x: 10.0,
                        y: 20.0,
                    },
                    MotionPointer {
                        id: 9,
                        x: 30.0,
                        y: 40.0,
                    },
                ],
            },
        );
        assert_eq!(
            motion_get_source(&vm, Some(motion), &[]),
            JniValue::Int(0x0000_1002)
        );
        assert_eq!(
            motion_get_pointer_count(&vm, Some(motion), &[]),
            JniValue::Int(2)
        );
        assert_eq!(
            motion_get_pointer_id(&vm, Some(motion), &[JniValue::Int(1)]),
            JniValue::Int(9)
        );
        assert_eq!(
            motion_get_pointer_id(&vm, Some(motion), &[JniValue::Int(99)]),
            JniValue::Int(4)
        );
        assert_eq!(
            motion_get_axis_value(&vm, Some(motion), &[JniValue::Int(1), JniValue::Int(1)]),
            JniValue::Float(40.0)
        );
        assert_eq!(
            motion_get_axis_value(&vm, Some(motion), &[JniValue::Int(9), JniValue::Int(0)]),
            JniValue::Float(-1.5)
        );
        assert_eq!(
            motion_get_axis_value(&vm, Some(motion), &[JniValue::Int(10), JniValue::Int(0)]),
            JniValue::Float(2.0)
        );
        remove_motion_event(motion);
        assert_eq!(
            motion_get_pointer_count(&vm, Some(motion), &[]),
            JniValue::Int(0)
        );

        let key_class = vm.find_class("android/view/KeyEvent").unwrap();
        let key = vm
            .new_local_object(&env, key_class, ObjectValue::Opaque)
            .unwrap();
        insert_key_event(
            key,
            KeyEventData {
                device_id: 1,
                source: 0x0000_0101,
                action: 0,
                event_time: 200,
                down_time: 180,
                flags: 0,
                meta_state: 1,
                modifiers: 1,
                repeat_count: 2,
                key_code: 29,
                scan_code: 30,
                unicode_char: 'a' as i32,
            },
        );
        assert_eq!(
            key_get_source(&vm, Some(key), &[]),
            JniValue::Int(0x0000_0101)
        );
        assert_eq!(key_get_key_code(&vm, Some(key), &[]), JniValue::Int(29));
        assert_eq!(key_get_scan_code(&vm, Some(key), &[]), JniValue::Int(30));
        assert_eq!(
            key_get_unicode_char(&vm, Some(key), &[]),
            JniValue::Int('a' as i32)
        );
        remove_key_event(key);
        assert_eq!(key_get_key_code(&vm, Some(key), &[]), JniValue::Int(0));
    }

    #[test]
    fn cookie_host_extraction_drops_credentials_port_path_and_query() {
        assert_eq!(
            cookie_host_of("https://user:pass@apis.roblox.com:443/v1/x?token=secret#frag"),
            "apis.roblox.com"
        );
        assert_eq!(cookie_host_of("https://[::1]:8080/path"), "[::1]:8080");
        assert_eq!(cookie_host_of("roblox.com/a?b=c"), "roblox.com");
    }
}

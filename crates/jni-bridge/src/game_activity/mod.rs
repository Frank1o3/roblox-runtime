/// Drive AGDK `GameActivity` bring-up.
///
/// The module keeps lifecycle, settings, input and surface calls separate in
/// source files while preserving one shared FFI state and public API.
pub mod game_activity {
    use std::ffi::{CString, c_char, c_int, c_void};
    use std::sync::{Mutex, OnceLock};

    #[derive(Default)]
    struct ImeState {
        text: String,
        selection_start: i32,
        selection_end: i32,
        composing_start: i32,
        composing_end: i32,
        generation: u32,
        soft_keyboard_active: bool,
        soft_keyboard_flags: i32,
    }

    static IME_STATE: OnceLock<Mutex<ImeState>> = OnceLock::new();

    fn ime_state() -> &'static Mutex<ImeState> {
        IME_STATE.get_or_init(|| {
            Mutex::new(ImeState {
                composing_start: -1,
                composing_end: -1,
                ..ImeState::default()
            })
        })
    }

    pub(crate) fn update_ime_state(
        text: String,
        selection_start: i32,
        selection_end: i32,
        composing_start: i32,
        composing_end: i32,
    ) {
        if std::env::var_os("RBX_RUNTIME_TRACE_TEXT").is_some() {
            eprintln!(
                "[runtime] InputConnection.setState text={} bytes sel=[{selection_start},{selection_end}) composing=[{composing_start},{composing_end})",
                text.len()
            );
        }
        let mut state = ime_state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.text = text;
        state.selection_start = selection_start;
        state.selection_end = selection_end;
        state.composing_start = composing_start;
        state.composing_end = composing_end;
        state.generation = state.generation.wrapping_add(1);
    }

    pub(crate) fn set_ime_soft_keyboard_active(active: bool, flags: i32) {
        if std::env::var_os("RBX_RUNTIME_TRACE_TEXT").is_some() {
            eprintln!(
                "[runtime] InputConnection.setSoftKeyboardActive({}, flags={flags})",
                i32::from(active)
            );
        }
        let mut state = ime_state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.soft_keyboard_active = active;
        state.soft_keyboard_flags = flags;
    }

    pub(crate) fn restart_ime_input() {
        if std::env::var_os("RBX_RUNTIME_TRACE_TEXT").is_some() {
            eprintln!("[runtime] InputConnection.restartInput");
        }
        let mut state = ime_state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.generation = state.generation.wrapping_add(1);
    }

    fn ime_snapshot() -> ImeStateSnapshot {
        let state = ime_state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        ImeStateSnapshot {
            text: state.text.clone(),
            selection_start: state.selection_start,
            selection_end: state.selection_end,
            generation: state.generation,
            soft_keyboard_active: state.soft_keyboard_active,
        }
    }

    struct ImeStateSnapshot {
        text: String,
        selection_start: i32,
        selection_end: i32,
        generation: u32,
        soft_keyboard_active: bool,
    }

    /// Android's client registers these native flag names during startup.
    /// Captured from the matching APK's startup trace; absent names are
    /// harmlessly reported as unknown by the engine.
    pub const NATIVE_FLAG_NAMES: &str = include_str!("../../data/native-flag-names.txt");

    pub use crate::battery::{
        BatteryStatusFields, report_battery_state_changed, report_battery_status,
        state_changed_args,
    };

    include!("bootstrap.rs");
    include!("services.rs");
    include!("display.rs");
    include!("input.rs");
    include!("lifecycle_text.rs");
    include!("surface.rs");
}

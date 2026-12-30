//! JNI C ABI tables and process/thread handles.
//!
//! The Rust VM owns the JNI ABI table and dispatches methods and fields only
//! to Rust registrations. Missing methods and fields return descriptor-correct
//! defaults and can be recorded for later hook coverage.

#![allow(unsafe_code)]

use crate::{ClassId, JniValue, MethodId, ObjectValue, Vm};
use jni_sys as jni;
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr;
use std::sync::{Mutex, OnceLock};

static VM: OnceLock<Vm> = OnceLock::new();
static ENV_TABLE: OnceLock<usize> = OnceLock::new();
static VM_TABLE: OnceLock<usize> = OnceLock::new();
static VM_HANDLE: OnceLock<usize> = OnceLock::new();
// JNI char pointers remain valid until the matching ReleaseString*Chars call.
// Never reclaim them from GC or by a size threshold: native code may still hold
// a returned pointer. A caller that omits Release leaks memory, but background
// reclamation here would turn that misuse into a use-after-free.
static UTF8_BUFFERS: OnceLock<Mutex<HashMap<usize, CString>>> = OnceLock::new();
static UTF16_BUFFERS: OnceLock<Mutex<HashMap<usize, Box<[u16]>>>> = OnceLock::new();

thread_local! {
    /// Points to a boxed `JNIEnv` table pointer, the layout expected by JNI.
    static THREAD_ENV: ThreadEnvHandle = const { ThreadEnvHandle(Cell::new(0)) };
}

struct ThreadEnvHandle(Cell<usize>);

impl Drop for ThreadEnvHandle {
    fn drop(&mut self) {
        let raw = self.0.replace(0);
        if raw == 0 {
            return;
        }
        // SAFETY: `thread_env` stores a boxed JNI table pointer in this
        // thread-local slot, and this destructor runs once on its owning thread.
        unsafe { drop(Box::from_raw(raw as *mut jni::JNIEnv)) };
        if let Some(vm) = vm() {
            let _ = vm.detach_current_thread();
        }
    }
}

fn vm() -> Option<&'static Vm> {
    VM.get()
}

/// Return the process VM after [`create_vm`] succeeds.
pub fn process_vm() -> Option<&'static Vm> {
    vm()
}

/// Return a registered JNI native from the Rust-owned VM.
pub fn registered_native(class_name: &str, name: &str) -> Option<*mut c_void> {
    vm()?
        .find_registered_native(class_name, name)
        .map(|function| function as *mut c_void)
}

/// Return the most recently registered native function for a class/name pair.
///
/// # Safety
/// Both arguments must point to valid NUL-terminated UTF-8 strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn roblox_jnivm_find_native(
    class_name: *const c_char,
    name: *const c_char,
) -> *mut c_void {
    let Some(vm) = vm() else {
        return ptr::null_mut();
    };
    if class_name.is_null() || name.is_null() {
        return ptr::null_mut();
    }
    // SAFETY: the C++ caller passes null-terminated class and method names.
    let (Ok(class_name), Ok(name)) = (
        unsafe { CStr::from_ptr(class_name) }.to_str(),
        unsafe { CStr::from_ptr(name) }.to_str(),
    ) else {
        return ptr::null_mut();
    };
    vm.find_registered_native(class_name, name)
        .map_or(ptr::null_mut(), |function| function as *mut c_void)
}

/// Copy a class's registered native names and addresses into a bounded buffer.
///
/// # Safety
/// `class_name` must point to a valid NUL-terminated UTF-8 string. `out` must
/// point to `out_len` writable bytes and must not overlap `class_name`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn roblox_registered_natives(
    class_name: *const c_char,
    out: *mut c_char,
    out_len: usize,
) -> i32 {
    if class_name.is_null() || out.is_null() || out_len == 0 {
        return -1;
    }
    // SAFETY: the caller provides a writable output region of `out_len` bytes.
    unsafe { *out = 0 };

    let Some(vm) = vm() else {
        // SAFETY: the early checks above guarantee `out` is writable for
        // `out_len` bytes.
        unsafe { copy_c_string("no JNI VM yet", out, out_len) };
        return -1;
    };
    // SAFETY: the caller passes a null-terminated class name.
    let Ok(class_name) = unsafe { CStr::from_ptr(class_name) }.to_str() else {
        // SAFETY: the early checks above guarantee `out` is writable for
        // `out_len` bytes.
        unsafe { copy_c_string("invalid class name", out, out_len) };
        return -1;
    };
    let Ok(class) = vm.find_class(class_name) else {
        // SAFETY: the early checks above guarantee `out` is writable for
        // `out_len` bytes.
        unsafe { copy_c_string("class not registered", out, out_len) };
        return 0;
    };
    let Some(natives) = vm.registered_natives(class) else {
        // SAFETY: the early checks above guarantee `out` is writable for
        // `out_len` bytes.
        unsafe { copy_c_string("class not registered", out, out_len) };
        return 0;
    };
    let listing = natives
        .iter()
        .map(|(name, function)| format!("{name}@{function:#x}"))
        .collect::<Vec<_>>()
        .join(" ");
    // SAFETY: the early checks above guarantee `out` is writable for
    // `out_len` bytes.
    unsafe { copy_c_string(&listing, out, out_len) };
    i32::try_from(natives.len()).unwrap_or(i32::MAX)
}

unsafe fn copy_c_string(text: &str, out: *mut c_char, out_len: usize) {
    let count = text.len().min(out_len.saturating_sub(1));
    if count > 0 {
        // SAFETY: `out` has `out_len` writable bytes and source and destination
        // are independent buffers for the duration of this call.
        unsafe { ptr::copy_nonoverlapping(text.as_ptr(), out.cast::<u8>(), count) };
    }
    // SAFETY: the output length is nonzero at every call site.
    unsafe { *out.add(count) = 0 };
}

include!("abi/arrays.rs");
include!("abi/direct_buffer.rs");

fn env_table() -> *const jni::JNINativeInterface_ {
    *ENV_TABLE.get_or_init(|| {
        // SAFETY: all-zero is a valid initial value for a C function table:
        // null function pointers mean an entry has not been implemented yet.
        let mut table: jni::JNINativeInterface_ = unsafe { std::mem::zeroed() };
        // SAFETY: jni-sys 0.4 exposes each versioned prefix as a union member
        // and stores plain C function pointers rather than Option<fn>; the
        // zeroed table is live and this method overwrites every slot below.
        let slots = unsafe { &mut table.v24 };
        slots.GetVersion = get_version;
        slots.FindClass = find_class;
        slots.GetObjectClass = get_object_class;
        slots.GetMethodID = get_method_id;
        slots.GetStaticMethodID = get_static_method_id;
        slots.GetFieldID = get_field_id;
        slots.GetStaticFieldID = get_static_field_id;
        slots.GetObjectField = get_object_field;
        slots.GetBooleanField = get_boolean_field;
        slots.GetByteField = get_byte_field;
        slots.GetCharField = get_char_field;
        slots.GetShortField = get_short_field;
        slots.GetIntField = get_int_field;
        slots.GetLongField = get_long_field;
        slots.GetFloatField = get_float_field;
        slots.GetDoubleField = get_double_field;
        slots.SetObjectField = set_object_field;
        slots.SetBooleanField = set_boolean_field;
        slots.SetByteField = set_byte_field;
        slots.SetCharField = set_char_field;
        slots.SetShortField = set_short_field;
        slots.SetIntField = set_int_field;
        slots.SetLongField = set_long_field;
        slots.SetFloatField = set_float_field;
        slots.SetDoubleField = set_double_field;
        slots.GetStaticObjectField = get_static_object_field;
        slots.GetStaticBooleanField = get_static_boolean_field;
        slots.GetStaticByteField = get_static_byte_field;
        slots.GetStaticCharField = get_static_char_field;
        slots.GetStaticShortField = get_static_short_field;
        slots.GetStaticIntField = get_static_int_field;
        slots.GetStaticLongField = get_static_long_field;
        slots.GetStaticFloatField = get_static_float_field;
        slots.GetStaticDoubleField = get_static_double_field;
        slots.SetStaticObjectField = set_static_object_field;
        slots.SetStaticBooleanField = set_static_boolean_field;
        slots.SetStaticByteField = set_static_byte_field;
        slots.SetStaticCharField = set_static_char_field;
        slots.SetStaticShortField = set_static_short_field;
        slots.SetStaticIntField = set_static_int_field;
        slots.SetStaticLongField = set_static_long_field;
        slots.SetStaticFloatField = set_static_float_field;
        slots.SetStaticDoubleField = set_static_double_field;
        slots.RegisterNatives = register_natives;
        slots.Throw = throw;
        slots.ThrowNew = throw_new;
        slots.ExceptionOccurred = exception_occurred;
        slots.ExceptionDescribe = exception_describe;
        slots.PushLocalFrame = push_local_frame;
        slots.PopLocalFrame = pop_local_frame;
        slots.NewLocalRef = new_local_ref;
        slots.DeleteLocalRef = delete_local_ref;
        slots.NewGlobalRef = new_global_ref;
        slots.DeleteGlobalRef = delete_global_ref;
        slots.NewWeakGlobalRef = new_weak_global_ref;
        slots.DeleteWeakGlobalRef = delete_weak_global_ref;
        slots.IsSameObject = is_same_object;
        slots.ExceptionCheck = exception_check;
        slots.ExceptionClear = exception_clear;
        slots.NewString = new_string;
        slots.NewStringUTF = new_string_utf;
        slots.GetStringLength = get_string_length;
        slots.GetStringUTFLength = get_string_utf_length;
        slots.GetStringChars = get_string_chars;
        slots.ReleaseStringChars = release_string_chars;
        slots.GetStringUTFChars = get_string_utf_chars;
        slots.ReleaseStringUTFChars = release_string_utf_chars;
        slots.GetJavaVM = get_java_vm;
        slots.AllocObject = alloc_object;
        slots.NewObjectV = new_object_v;
        slots.NewObjectA = new_object_a;
        slots.GetArrayLength = get_array_length;
        slots.NewByteArray = new_byte_array;
        slots.GetByteArrayElements = get_byte_array_elements;
        slots.ReleaseByteArrayElements = release_byte_array_elements;
        slots.GetByteArrayRegion = get_byte_array_region;
        slots.SetByteArrayRegion = set_byte_array_region;
        slots.NewBooleanArray = new_boolean_array;
        slots.GetBooleanArrayElements = get_boolean_array_elements;
        slots.ReleaseBooleanArrayElements = release_boolean_array_elements;
        slots.GetBooleanArrayRegion = get_boolean_array_region;
        slots.SetBooleanArrayRegion = set_boolean_array_region;
        slots.NewCharArray = new_char_array;
        slots.GetCharArrayElements = get_char_array_elements;
        slots.ReleaseCharArrayElements = release_char_array_elements;
        slots.GetCharArrayRegion = get_char_array_region;
        slots.SetCharArrayRegion = set_char_array_region;
        slots.NewShortArray = new_short_array;
        slots.GetShortArrayElements = get_short_array_elements;
        slots.ReleaseShortArrayElements = release_short_array_elements;
        slots.GetShortArrayRegion = get_short_array_region;
        slots.SetShortArrayRegion = set_short_array_region;
        slots.NewIntArray = new_int_array;
        slots.GetIntArrayElements = get_int_array_elements;
        slots.ReleaseIntArrayElements = release_int_array_elements;
        slots.GetIntArrayRegion = get_int_array_region;
        slots.SetIntArrayRegion = set_int_array_region;
        slots.NewLongArray = new_long_array;
        slots.GetLongArrayElements = get_long_array_elements;
        slots.ReleaseLongArrayElements = release_long_array_elements;
        slots.GetLongArrayRegion = get_long_array_region;
        slots.SetLongArrayRegion = set_long_array_region;
        slots.NewFloatArray = new_float_array;
        slots.GetFloatArrayElements = get_float_array_elements;
        slots.ReleaseFloatArrayElements = release_float_array_elements;
        slots.GetFloatArrayRegion = get_float_array_region;
        slots.SetFloatArrayRegion = set_float_array_region;
        slots.NewDoubleArray = new_double_array;
        slots.GetDoubleArrayElements = get_double_array_elements;
        slots.ReleaseDoubleArrayElements = release_double_array_elements;
        slots.GetDoubleArrayRegion = get_double_array_region;
        slots.SetDoubleArrayRegion = set_double_array_region;
        slots.NewDirectByteBuffer = new_direct_byte_buffer;
        slots.GetDirectBufferAddress = get_direct_buffer_address;
        slots.GetDirectBufferCapacity = get_direct_buffer_capacity;
        slots.GetObjectRefType = get_object_ref_type;
        slots.NewObjectArray = new_object_array;
        slots.GetObjectArrayElement = get_object_array_element;
        slots.SetObjectArrayElement = set_object_array_element;
        slots.CallObjectMethodV = call_object_v;
        slots.CallBooleanMethodV = call_boolean_v;
        slots.CallIntMethodV = call_int_v;
        slots.CallLongMethodV = call_long_v;
        slots.CallVoidMethodV = call_void_v;
        slots.CallCharMethodV = call_char_v;
        slots.CallShortMethodV = call_short_v;
        slots.CallFloatMethodV = call_float_v;
        slots.CallDoubleMethodV = call_double_v;
        slots.CallStaticObjectMethodV = call_static_object_v;
        slots.CallStaticBooleanMethodV = call_static_boolean_v;
        slots.CallStaticIntMethodV = call_static_int_v;
        slots.CallStaticLongMethodV = call_static_long_v;
        slots.CallStaticVoidMethodV = call_static_void_v;
        slots.CallStaticCharMethodV = call_static_char_v;
        slots.CallStaticShortMethodV = call_static_short_v;
        slots.CallStaticFloatMethodV = call_static_float_v;
        slots.CallStaticDoubleMethodV = call_static_double_v;
        slots.CallObjectMethodA = call_object_a;
        slots.CallBooleanMethodA = call_boolean_a;
        slots.CallIntMethodA = call_int_a;
        slots.CallLongMethodA = call_long_a;
        slots.CallVoidMethodA = call_void_a;
        slots.CallCharMethodA = call_char_a;
        slots.CallShortMethodA = call_short_a;
        slots.CallFloatMethodA = call_float_a;
        slots.CallDoubleMethodA = call_double_a;
        slots.CallStaticObjectMethodA = call_static_object_a;
        slots.CallStaticBooleanMethodA = call_static_boolean_a;
        slots.CallStaticIntMethodA = call_static_int_a;
        slots.CallStaticLongMethodA = call_static_long_a;
        slots.CallStaticVoidMethodA = call_static_void_a;
        slots.CallStaticCharMethodA = call_static_char_a;
        slots.CallStaticShortMethodA = call_static_short_a;
        slots.CallStaticFloatMethodA = call_static_float_a;
        slots.CallStaticDoubleMethodA = call_static_double_a;
        Box::into_raw(Box::new(table)) as usize
    }) as *const jni::JNINativeInterface_
}

fn vm_table() -> *const jni::JNIInvokeInterface_ {
    *VM_TABLE.get_or_init(|| {
        // SAFETY: all-zero is a valid initial C function table; every slot
        // used below is overwritten before the table is published.
        let mut table: jni::JNIInvokeInterface_ = unsafe { std::mem::zeroed() };
        // SAFETY: the table is live and the v1_4 union member is the versioned
        // prefix jni-sys expects callers to populate.
        let slots = unsafe { &mut table.v1_4 };
        slots.DestroyJavaVM = destroy_vm;
        slots.AttachCurrentThread = attach_current_thread;
        slots.AttachCurrentThreadAsDaemon = attach_current_thread;
        slots.DetachCurrentThread = detach_current_thread;
        slots.GetEnv = get_env;
        Box::into_raw(Box::new(table)) as usize
    }) as *const jni::JNIInvokeInterface_
}

/// Create the Rust JavaVM and attach the calling thread.
pub fn create_vm() -> Result<*mut c_void, String> {
    if VM.get().is_some() {
        return Err("a Rust JavaVM already exists".into());
    }
    VM.set(Vm::new())
        .map_err(|_| "a Rust JavaVM already exists")?;
    let _ = env_table();
    let _ = vm_table();
    let _ = thread_env(vm().expect("VM was just initialized"));
    let handle = Box::new(vm_table() as jni::JavaVM);
    let raw = Box::into_raw(handle) as usize;
    VM_HANDLE
        .set(raw)
        .map_err(|_| "a Rust JavaVM already exists")?;
    eprintln!("[jnivm] experimental pure Rust JavaVM initialized");
    Ok(raw as *mut c_void)
}

pub fn vm_exists() -> bool {
    VM_HANDLE.get().is_some()
}

/// Return the current thread's `JNIEnv*` handle, attaching it if necessary.
pub fn current_env() -> Option<*mut c_void> {
    let vm = vm()?;
    Some(thread_env(vm) as *mut c_void)
}

/// Allocate an opaque Java object in the Rust VM for a native entry point
/// which must be called with a VM-owned reference.
pub fn new_opaque_object(class_name: &str) -> Result<*mut c_void, String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let class = vm
        .find_or_define_class(class_name)
        .map_err(|error| error.to_string())?;
    let env = attached_thread_env(vm);
    let object = vm
        .new_local_object(&env, class, crate::ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    Ok(object.0 as usize as *mut c_void)
}

/// Allocate a process-lifetime opaque object reference in the Rust VM.
pub fn new_global_opaque_object(class_name: &str) -> Result<*mut c_void, String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let class = vm
        .find_or_define_class(class_name)
        .map_err(|error| error.to_string())?;
    let env = attached_thread_env(vm);
    let local = vm
        .new_local_object(&env, class, ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    let global = vm
        .new_global_ref(&env, local)
        .map_err(|error| error.to_string())?;
    let _ = vm.delete_local_ref(&env, local);
    Ok(global.raw() as usize as *mut c_void)
}

/// Return a class reference from the Rust VM, creating the class placeholder
/// when the Android class is supplied by the loaded client.
pub fn class_ref(class_name: &str) -> Result<*mut c_void, String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let class = vm
        .find_or_define_class(class_name)
        .map_err(|error| error.to_string())?;
    Ok(class.0 as usize as *mut c_void)
}

/// Install a Rust implementation for an instance method on a client class.
pub fn register_method_handler(
    class_name: &str,
    name: &str,
    descriptor: &str,
    handler: crate::MethodHandler,
) -> Result<(), String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let class = vm
        .find_or_define_class(class_name)
        .map_err(|error| error.to_string())?;
    let method = vm
        .register_method(class, name, descriptor, false)
        .map_err(|error| error.to_string())?;
    vm.install_method_handler(method, handler)
        .map_err(|error| error.to_string())
}

/// Install a Rust implementation for a static method on a client class.
/// Read a Rust VM string object supplied to a Rust method handler.
pub fn string_object(object: crate::ObjectId) -> Result<String, String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let env = attached_thread_env(vm);
    match vm
        .object_value(&env, object)
        .map_err(|error| error.to_string())?
    {
        crate::ObjectValue::String(value) => Ok(String::from_utf16_lossy(&value)),
        _ => Err("JNI object is not a String".into()),
    }
}

/// Allocate a Java string in the Rust VM for a native entry point.
pub fn new_string_ref(value: &str) -> Result<*mut c_void, String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let class = vm
        .find_or_define_class("java/lang/String")
        .map_err(|error| error.to_string())?;
    let env = attached_thread_env(vm);
    let object = vm
        .new_local_object(
            &env,
            class,
            crate::ObjectValue::String(value.encode_utf16().collect()),
        )
        .map_err(|error| error.to_string())?;
    Ok(object.0 as usize as *mut c_void)
}

/// Create GameActivity's Configuration in the selected Rust VM and populate
/// the fields Android's Configuration class supplies to the engine.
pub fn new_configuration(width: i32, height: i32) -> Result<*mut c_void, String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let object = new_opaque_object("android/content/res/Configuration")?;
    let receiver = crate::ObjectId(object as usize as u64);
    let class = vm
        .find_or_define_class("android/content/res/Configuration")
        .map_err(|error| error.to_string())?;
    let orientation = if width >= height { 2 } else { 1 };
    let values = [
        ("colorMode", "I", JniValue::Int(1)),
        ("densityDpi", "I", JniValue::Int(160)),
        ("fontScale", "F", JniValue::Float(1.0)),
        ("fontWeightAdjustment", "I", JniValue::Int(0)),
        ("hardKeyboardHidden", "I", JniValue::Int(1)),
        ("keyboard", "I", JniValue::Int(2)),
        ("keyboardHidden", "I", JniValue::Int(1)),
        ("mcc", "I", JniValue::Int(0)),
        ("mnc", "I", JniValue::Int(0)),
        ("navigation", "I", JniValue::Int(1)),
        ("navigationHidden", "I", JniValue::Int(1)),
        ("orientation", "I", JniValue::Int(orientation)),
        ("screenHeightDp", "I", JniValue::Int(height)),
        ("screenLayout", "I", JniValue::Int(0x13)),
        ("screenWidthDp", "I", JniValue::Int(width)),
        (
            "smallestScreenWidthDp",
            "I",
            JniValue::Int(width.min(height)),
        ),
        ("touchscreen", "I", JniValue::Int(1)),
        ("uiMode", "I", JniValue::Int(1)),
    ];
    for (name, descriptor, value) in values {
        let field = vm
            .resolve_field(class, name, descriptor, false)
            .map_err(|error| error.to_string())?;
        vm.set_field_value(field, Some(receiver), value)
            .map_err(|error| error.to_string())?;
    }
    Ok(object)
}

/// Build a Java String[] whose references belong to the Rust VM for native
/// runtime entry points that call engine JNI exports directly.
pub fn new_string_array_ref(values: &[String]) -> Result<*mut c_void, String> {
    let vm = vm().ok_or("Rust JavaVM has not been created")?;
    let env = attached_thread_env(vm);
    let string_class = vm
        .find_or_define_class("java/lang/String")
        .map_err(|e| e.to_string())?;
    let array = vm
        .new_local_object_array(&env, values.len(), None)
        .map_err(|e| e.to_string())?;
    for (index, value) in values.iter().enumerate() {
        let object = vm
            .new_local_object(
                &env,
                string_class,
                ObjectValue::String(value.encode_utf16().collect()),
            )
            .map_err(|e| e.to_string())?;
        vm.set_object_array_element(&env, array, index, Some(object))
            .map_err(|e| e.to_string())?;
    }
    Ok(array.0 as usize as *mut c_void)
}

/// C ABI adapter for runtime-owned startup code that needs a Java array in the
/// selected Rust VM. `values` points to `count` NUL-terminated UTF-8 strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn roblox_jnivm_new_string_array(
    values: *const *const c_char,
    count: i32,
) -> *mut c_void {
    if count < 0 || (count > 0 && values.is_null()) {
        return ptr::null_mut();
    }
    // SAFETY: the C caller promises an array of `count` string pointers for
    // this synchronous call.
    let raw_values = if count == 0 {
        &[]
    } else {
        // SAFETY: positive count implies a non-null pointer and the caller
        // promises an array of that many entries.
        unsafe { std::slice::from_raw_parts(values, count as usize) }
    };
    let mut owned = Vec::with_capacity(raw_values.len());
    for value in raw_values {
        // SAFETY: each entry is promised to be a NUL-terminated C string.
        let Some(value) = (unsafe { c_string(*value) }) else {
            return ptr::null_mut();
        };
        owned.push(value);
    }
    match new_string_array_ref(&owned) {
        Ok(array) => array,
        Err(error) => {
            eprintln!("[jnivm] Java String[] allocation failed: {error}");
            ptr::null_mut()
        }
    }
}

/// Invoke the engine's native flag initializer with JNI handles owned by the
/// Rust VM.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn roblox_jnivm_call_native_flags(
    function: *mut c_void,
    values: *const *const c_char,
    count: i32,
) -> i32 {
    if function.is_null() || count < 0 || (count > 0 && values.is_null()) {
        eprintln!("[jnivm] native flag call received an invalid function or argument array");
        return -1;
    }
    let Some(vm) = vm() else {
        eprintln!("[jnivm] native flag call requested before VM initialization");
        return -2;
    };
    // Build both the Java array and receiver class in this VM. The function
    // pointer is the mapped engine export and remains live for the process.
    // SAFETY: the null/count checks above validate the input array contract.
    let array = unsafe { roblox_jnivm_new_string_array(values, count) };
    if array.is_null() {
        return -3;
    }
    let class = match vm.find_or_define_class("com/roblox/client/flags/FlagJniInterface") {
        Ok(class) => class,
        Err(error) => {
            eprintln!("[jnivm] could not resolve FlagJniInterface: {error}");
            return -4;
        }
    };
    type NativeFlags =
        unsafe extern "system" fn(*mut jni::JNIEnv, jni::jclass, jni::jobjectArray) -> jni::jobject;
    // SAFETY: caller passes the mapped engine's nativeInitializeNativeFlags
    // export, whose signature is the JNI signature above.
    let native: NativeFlags = unsafe { std::mem::transmute(function) };
    let env = thread_env(vm);
    eprintln!("[jnivm] calling nativeInitializeNativeFlags with {count} flag names");
    // SAFETY: env, class and array all belong to this Rust VM and stay live
    // through this synchronous native call.
    let _result = unsafe {
        native(
            env,
            class.0 as usize as jni::jclass,
            array as jni::jobjectArray,
        )
    };
    eprintln!("[jnivm] nativeInitializeNativeFlags returned");
    0
}

/// Invoke a mapped engine's `JNI_OnLoad` with the experimental JavaVM.
///
/// # Safety
/// `function` must point to the mapped engine's JNI_OnLoad export.
pub unsafe fn call_on_load(function: *mut c_void) -> Result<i32, String> {
    let vm = VM_HANDLE
        .get()
        .copied()
        .ok_or("Rust JavaVM has not been created")?;
    if function.is_null() {
        return Err("JNI_OnLoad pointer is null".into());
    }
    type OnLoad = unsafe extern "system" fn(*mut jni::JavaVM, *mut c_void) -> jni::jint;
    // SAFETY: caller guarantees this is the engine's JNI_OnLoad export.
    let on_load: OnLoad = unsafe { std::mem::transmute(function) };
    // SAFETY: handle was allocated as a live JavaVM table pointer above.
    Ok(unsafe { on_load(vm as *mut jni::JavaVM, ptr::null_mut()) })
}

fn thread_env(vm: &Vm) -> *mut jni::JNIEnv {
    THREAD_ENV.with(|slot| {
        let existing = slot.0.get();
        if existing != 0 {
            return existing as *mut jni::JNIEnv;
        }
        vm.attach_current_thread();
        let handle = Box::new(env_table() as jni::JNIEnv);
        let handle = Box::into_raw(handle);
        slot.0.set(handle as usize);
        handle
    })
}

/// Attach the current thread through the JavaVM entry path so it receives a
/// `JNIEnv` handle and its local references are cleared on detach or thread exit.
fn attached_thread_env(vm: &Vm) -> crate::ThreadEnv {
    let _ = thread_env(vm);
    vm.get_env()
        .expect("thread_env attaches the current thread before returning")
}

unsafe extern "system" fn get_version(_env: *mut jni::JNIEnv) -> jni::jint {
    jni::JNI_VERSION_1_6
}

unsafe extern "system" fn find_class(_env: *mut jni::JNIEnv, name: *const c_char) -> jni::jclass {
    // SAFETY: JNI passes a NUL-terminated class name or null.
    let (Some(vm), Some(name)) = (vm(), unsafe { c_string(name) }) else {
        return ptr::null_mut();
    };
    match vm.find_or_define_class(&name) {
        Ok(class) => class.0 as usize as jni::jclass,
        Err(error) => {
            eprintln!("[jnivm] FindClass({name}) failed: {error}");
            ptr::null_mut()
        }
    }
}

unsafe extern "system" fn get_object_class(
    _env: *mut jni::JNIEnv,
    object: jni::jobject,
) -> jni::jclass {
    let Some(vm) = vm() else {
        return ptr::null_mut();
    };
    if vm.class_name(ClassId(object as usize as u64)).is_some() {
        return match vm.find_or_define_class("java/lang/Class") {
            Ok(class) => class.0 as usize as jni::jclass,
            Err(error) => {
                eprintln!("[jnivm] GetObjectClass(java class) failed: {error}");
                ptr::null_mut()
            }
        };
    }
    let object_id = object as usize as u64;
    let Some(name) = vm.object_class_name(object_id) else {
        if object.is_null() {
            // libjnivm deliberately maps GetObjectClass(null) to Invalid.
            // Roblox's startup parameter bridge relies on this behavior for
            // absent parameter objects, so distinguish it from a foreign or
            // otherwise untracked non-null handle in diagnostics.
            eprintln!("[jnivm] GetObjectClass(null) -> Invalid (libjnivm compatibility)");
        } else {
            eprintln!(
                "[jnivm] GetObjectClass on untracked reference {object_id:#x}; using libjnivm-compatible Invalid class"
            );
        }
        return match vm.find_or_define_class("Invalid") {
            Ok(class) => class.0 as usize as jni::jclass,
            Err(error) => {
                eprintln!("[jnivm] GetObjectClass fallback failed: {error}");
                ptr::null_mut()
            }
        };
    };
    match vm.find_or_define_class(&name) {
        Ok(class) => class.0 as usize as jni::jclass,
        Err(error) => {
            eprintln!("[jnivm] GetObjectClass failed: {error}");
            ptr::null_mut()
        }
    }
}

unsafe extern "system" fn get_method_id(
    _env: *mut jni::JNIEnv,
    class: jni::jclass,
    name: *const c_char,
    signature: *const c_char,
) -> jni::jmethodID {
    // SAFETY: the JNI caller guarantees both names point to NUL-terminated
    // strings for this call.
    unsafe { resolve_method(class, name, signature, false) }
}

unsafe extern "system" fn get_static_method_id(
    _env: *mut jni::JNIEnv,
    class: jni::jclass,
    name: *const c_char,
    signature: *const c_char,
) -> jni::jmethodID {
    // SAFETY: the JNI caller guarantees both names point to NUL-terminated
    // strings for this call.
    unsafe { resolve_method(class, name, signature, true) }
}

unsafe fn resolve_method(
    class: jni::jclass,
    name: *const c_char,
    signature: *const c_char,
    is_static: bool,
) -> jni::jmethodID {
    // SAFETY: JNI method lookup passes NUL-terminated name and signature
    // strings or null.
    let (Some(vm), Some(name), Some(signature)) = (vm(), unsafe { c_string(name) }, unsafe {
        c_string(signature)
    }) else {
        return ptr::null_mut();
    };
    let class = if class.is_null() {
        match vm.find_or_define_class("Invalid") {
            Ok(class) => class,
            Err(error) => {
                eprintln!("[jnivm] method ID resolution class fallback failed: {error}");
                return ptr::null_mut();
            }
        }
    } else {
        ClassId(class as usize as u64)
    };
    if !is_static && name == "<init>" {
        let Some(close_paren) = signature.find(')') else {
            eprintln!("[jnivm] constructor has an invalid method descriptor: {signature}");
            return ptr::null_mut();
        };
        let Some(class_name) = vm.class_name(class) else {
            eprintln!("[jnivm] constructor lookup used an unknown class ID");
            return ptr::null_mut();
        };
        let factory_signature = format!("{}L{class_name};", &signature[..=close_paren]);
        return match vm.resolve_method(class, &name, &factory_signature, true) {
            Ok(method) => method.0 as usize as jni::jmethodID,
            Err(error) => {
                eprintln!("[jnivm] constructor factory lookup failed: {error}");
                ptr::null_mut()
            }
        };
    }
    match vm.resolve_method(class, &name, &signature, is_static) {
        Ok(method) => method.0 as usize as jni::jmethodID,
        Err(error) => {
            eprintln!("[jnivm] method ID resolution failed: {error}");
            ptr::null_mut()
        }
    }
}

unsafe extern "system" fn get_field_id(
    _env: *mut jni::JNIEnv,
    class: jni::jclass,
    name: *const c_char,
    signature: *const c_char,
) -> jni::jfieldID {
    // SAFETY: the JNI caller guarantees both names point to NUL-terminated
    // strings for this call.
    unsafe { resolve_field(class, name, signature, false) }
}

unsafe extern "system" fn get_static_field_id(
    _env: *mut jni::JNIEnv,
    class: jni::jclass,
    name: *const c_char,
    signature: *const c_char,
) -> jni::jfieldID {
    // SAFETY: the JNI caller guarantees both names point to NUL-terminated
    // strings for this call.
    unsafe { resolve_field(class, name, signature, true) }
}

unsafe fn resolve_field(
    class: jni::jclass,
    name: *const c_char,
    signature: *const c_char,
    is_static: bool,
) -> jni::jfieldID {
    // SAFETY: JNI field lookup passes NUL-terminated name and signature
    // strings or null.
    let (Some(vm), Some(name), Some(signature)) = (vm(), unsafe { c_string(name) }, unsafe {
        c_string(signature)
    }) else {
        return ptr::null_mut();
    };
    let class = if class.is_null() {
        match vm.find_or_define_class("Invalid") {
            Ok(class) => class,
            Err(error) => {
                eprintln!("[jnivm] field ID resolution class fallback failed: {error}");
                return ptr::null_mut();
            }
        }
    } else {
        ClassId(class as usize as u64)
    };
    match vm.resolve_field(class, &name, &signature, is_static) {
        Ok(field) => field.0 as usize as jni::jfieldID,
        Err(error) => {
            eprintln!("[jnivm] field ID resolution failed: {error}");
            ptr::null_mut()
        }
    }
}

unsafe extern "system" fn register_natives(
    _env: *mut jni::JNIEnv,
    class: jni::jclass,
    methods: *const jni::JNINativeMethod,
    count: jni::jint,
) -> jni::jint {
    let Some(vm) = vm() else { return jni::JNI_ERR };
    if count < 0 || (count > 0 && methods.is_null()) {
        eprintln!("[jnivm] RegisterNatives received an invalid method array");
        return jni::JNI_ERR;
    }
    let class = ClassId(class as usize as u64);
    // SAFETY: JNI specifies `methods` as an array of `count` entries.
    let methods = unsafe { std::slice::from_raw_parts(methods, count as usize) };
    for method in methods {
        // SAFETY: JNI requires each JNINativeMethod name and signature to be a
        // NUL-terminated string (or null, which c_string maps to None).
        let (Some(name), Some(signature)) = (unsafe { c_string(method.name) }, unsafe {
            c_string(method.signature)
        }) else {
            return jni::JNI_ERR;
        };
        if let Err(error) = vm.register_native(class, &name, &signature, method.fnPtr as usize) {
            eprintln!("[jnivm] RegisterNatives {name}{signature} failed: {error}");
            return jni::JNI_ERR;
        }
    }
    jni::JNI_OK
}

unsafe extern "system" fn new_local_ref(
    env: *mut jni::JNIEnv,
    object: jni::jobject,
) -> jni::jobject {
    if object.is_null() {
        return ptr::null_mut();
    }
    let Some(vm) = vm() else {
        return ptr::null_mut();
    };
    let Some(env) = env_token(vm, env) else {
        return ptr::null_mut();
    };
    if vm.class_name(ClassId(object as usize as u64)).is_some() {
        return object;
    }
    match vm.clone_local_ref(&env, object as usize as u64) {
        Ok(reference) => reference.0 as usize as jni::jobject,
        Err(error) => {
            if error == crate::JniError::ClearedWeakReference {
                return ptr::null_mut();
            }
            eprintln!("[jnivm] NewLocalRef failed: {error}");
            ptr::null_mut()
        }
    }
}

unsafe extern "system" fn push_local_frame(
    env: *mut jni::JNIEnv,
    capacity: jni::jint,
) -> jni::jint {
    let Some(vm) = vm() else {
        return jni::JNI_ERR;
    };
    let Some(env) = env_token(vm, env) else {
        return jni::JNI_ERR;
    };
    if vm.push_local_frame(&env, capacity).is_err() {
        return jni::JNI_ERR;
    }
    jni::JNI_OK
}

unsafe extern "system" fn pop_local_frame(
    env: *mut jni::JNIEnv,
    result: jni::jobject,
) -> jni::jobject {
    let Some(vm) = vm() else {
        return result;
    };
    let Some(env) = env_token(vm, env) else {
        return result;
    };
    let res_id = (!result.is_null()).then_some(crate::ObjectId(result as usize as u64));
    match vm.pop_local_frame(&env, res_id) {
        Ok(Some(id)) => id.0 as usize as jni::jobject,
        Ok(None) => ptr::null_mut(),
        Err(_) => result,
    }
}

unsafe extern "system" fn delete_local_ref(env: *mut jni::JNIEnv, object: jni::jobject) {
    if object.is_null() {
        return;
    }
    let Some(vm) = vm() else { return };
    if vm.class_name(ClassId(object as usize as u64)).is_some() {
        return;
    }
    let Some(env) = env_token(vm, env) else {
        return;
    };
    let id = crate::ObjectId(object as usize as u64);
    if let Err(error) = vm.delete_local_ref(&env, id) {
        eprintln!("[jnivm] DeleteLocalRef failed: {error}");
    }
}

unsafe extern "system" fn new_global_ref(
    env: *mut jni::JNIEnv,
    object: jni::jobject,
) -> jni::jobject {
    if object.is_null() {
        return ptr::null_mut();
    }
    let Some(vm) = vm() else {
        return ptr::null_mut();
    };
    if vm.class_name(ClassId(object as usize as u64)).is_some() {
        return object;
    }
    let Some(env) = env_token(vm, env) else {
        return ptr::null_mut();
    };
    let id = crate::ObjectId(object as usize as u64);
    if vm.is_cleared_weak_ref(id) {
        return ptr::null_mut();
    }
    match vm.new_global_ref(&env, id) {
        Ok(reference) => reference.0 as usize as jni::jobject,
        Err(error) => {
            let class = vm
                .object_class_name(id.0)
                .unwrap_or_else(|| "<unknown>".into());
            eprintln!(
                "[jnivm] NewGlobalRef failed for {class} ref {}: {error}",
                id.0
            );
            ptr::null_mut()
        }
    }
}

unsafe extern "system" fn new_weak_global_ref(
    env: *mut jni::JNIEnv,
    object: jni::jobject,
) -> jni::jweak {
    if object.is_null() {
        return ptr::null_mut();
    }
    let Some(vm) = vm() else {
        return ptr::null_mut();
    };
    if vm.class_name(ClassId(object as usize as u64)).is_some() {
        return object;
    }
    let Some(env) = env_token(vm, env) else {
        return ptr::null_mut();
    };
    let id = crate::ObjectId(object as usize as u64);
    match vm.new_weak_global_ref(&env, id) {
        Ok(reference) => reference.0 as usize as jni::jweak,
        Err(error) => {
            eprintln!("[jnivm] NewWeakGlobalRef failed: {error}");
            ptr::null_mut()
        }
    }
}

unsafe extern "system" fn delete_weak_global_ref(_env: *mut jni::JNIEnv, object: jni::jweak) {
    if object.is_null() {
        return;
    }
    let Some(vm) = vm() else { return };
    if vm.class_name(ClassId(object as usize as u64)).is_some() {
        return;
    }
    if let Err(error) = vm.delete_weak_global_ref(crate::ObjectId(object as usize as u64)) {
        eprintln!("[jnivm] DeleteWeakGlobalRef failed: {error}");
    }
}

unsafe extern "system" fn delete_global_ref(_env: *mut jni::JNIEnv, object: jni::jobject) {
    if object.is_null() {
        return;
    }
    if let Some(vm) = vm() {
        if vm.class_name(ClassId(object as usize as u64)).is_some() {
            return;
        }
        let id = crate::ObjectId(object as usize as u64);
        if let Err(error) = vm.delete_global_ref(id) {
            eprintln!("[jnivm] DeleteGlobalRef failed: {error}");
        }
    }
}

unsafe extern "system" fn is_same_object(
    _env: *mut jni::JNIEnv,
    left: jni::jobject,
    right: jni::jobject,
) -> jni::jboolean {
    if left == right {
        return jni::JNI_TRUE;
    }
    let Some(vm) = vm() else {
        return jni::JNI_FALSE;
    };
    if left.is_null() || right.is_null() {
        let reference = if left.is_null() { right } else { left };
        return vm
            .is_cleared_weak_ref(crate::ObjectId(reference as usize as u64))
            .then_some(jni::JNI_TRUE)
            .unwrap_or(jni::JNI_FALSE);
    }
    let left_raw = left as usize as u64;
    let right_raw = right as usize as u64;
    let left_is_class = vm.class_name(ClassId(left_raw)).is_some();
    let right_is_class = vm.class_name(ClassId(right_raw)).is_some();
    if left_is_class || right_is_class {
        // Class handles are Rust VM IDs, not JNI object references.
        return (left_is_class && right_is_class && left_raw == right_raw) as jni::jboolean;
    }
    if vm.same_object(crate::ObjectId(left_raw), crate::ObjectId(right_raw)) {
        return jni::JNI_TRUE;
    }
    jni::JNI_FALSE
}

unsafe extern "system" fn get_object_ref_type(
    env: *mut jni::JNIEnv,
    object: jni::jobject,
) -> jni::jobjectRefType {
    if object.is_null() {
        return jni::jobjectRefType::JNIInvalidRefType;
    }
    let Some(vm) = vm() else {
        return jni::jobjectRefType::JNIInvalidRefType;
    };
    let id = crate::ObjectId(object as usize as u64);
    if vm.is_weak_global_ref(id) {
        return jni::jobjectRefType::JNIWeakGlobalRefType;
    }
    if vm.class_name(ClassId(id.0)).is_some() || vm.is_global_ref(id) {
        return jni::jobjectRefType::JNIGlobalRefType;
    }
    let Some(env) = env_token(vm, env) else {
        return jni::jobjectRefType::JNIInvalidRefType;
    };
    if vm.is_local_ref(&env, id) {
        jni::jobjectRefType::JNILocalRefType
    } else {
        jni::jobjectRefType::JNIInvalidRefType
    }
}

unsafe extern "system" fn exception_check(_env: *mut jni::JNIEnv) -> jni::jboolean {
    let Some(vm) = vm() else {
        return jni::JNI_FALSE;
    };
    let env = attached_thread_env(vm);
    if vm.pending_exception(&env).is_some() {
        jni::JNI_TRUE
    } else {
        jni::JNI_FALSE
    }
}

unsafe extern "system" fn exception_occurred(_env: *mut jni::JNIEnv) -> jni::jthrowable {
    let Some(vm) = vm() else {
        return ptr::null_mut();
    };
    let env = attached_thread_env(vm);
    // The same identity handle is returned on repeated calls: this VM's
    // object handles are stable identities, so unlike a duplicating VM there
    // is exactly one local reference to delete.
    vm.pending_exception(&env)
        .map(|id| id.0 as usize as jni::jthrowable)
        .unwrap_or_else(ptr::null_mut)
}

unsafe extern "system" fn exception_describe(_env: *mut jni::JNIEnv) {
    let Some(vm) = vm() else {
        return;
    };
    let env = attached_thread_env(vm);
    let Some(exception) = vm.pending_exception(&env) else {
        eprintln!("[jnivm] ExceptionDescribe called with no pending exception");
        return;
    };
    match vm.exception_description(exception) {
        Some(description) => {
            // No backtrace exists in this VM: hooks run as Rust handlers, so
            // the throwable's class and message are the available report.
            eprintln!("[jnivm] Exception in thread: {description}");
        }
        None => {
            eprintln!(
                "[jnivm] ExceptionDescribe on non-throwable {:#x}",
                exception.0
            );
        }
    }
    // OpenJDK's ExceptionDescribe prints the exception and then clears the
    // pending status; keep the same behavior.
    vm.clear_pending_exception(&env);
}

unsafe extern "system" fn throw(_env: *mut jni::JNIEnv, exception: jni::jthrowable) -> jni::jint {
    let Some(vm) = vm() else {
        return jni::JNI_ERR;
    };
    if exception.is_null() {
        eprintln!("[jnivm] Throw(null) rejected");
        return jni::JNI_ERR;
    }
    let env = attached_thread_env(vm);
    let exception = ObjectId(exception as usize as u64);
    match vm.throw(&env, exception) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("[jnivm] Throw failed: {error}");
            jni::JNI_ERR
        }
    }
}

unsafe extern "system" fn throw_new(
    _env: *mut jni::JNIEnv,
    class: jni::jclass,
    message: *const c_char,
) -> jni::jint {
    let Some(vm) = vm() else {
        return jni::JNI_ERR;
    };
    if class.is_null() {
        eprintln!("[jnivm] ThrowNew(null class) rejected");
        return jni::JNI_ERR;
    }
    let env = attached_thread_env(vm);
    // A null message pointer is valid JNI: it throws without a detail
    // message, mirroring `new Exception((String) null)`.
    // SAFETY: JNI passes a NUL-terminated message string or null.
    let message = unsafe { c_string(message) };
    match vm.throw_new(&env, ClassId(class as usize as u64), message.as_deref()) {
        Ok(_) => 0,
        Err(error) => {
            eprintln!("[jnivm] ThrowNew failed: {error}");
            jni::JNI_ERR
        }
    }
}

unsafe extern "system" fn exception_clear(_env: *mut jni::JNIEnv) {
    let Some(vm) = vm() else {
        return;
    };
    let env = attached_thread_env(vm);
    if !vm.clear_pending_exception(&env) {
        eprintln!("[jnivm] ExceptionClear called with no pending exception");
    }
}

include!("abi/strings.rs");
include!("abi/fields.rs");

unsafe extern "system" fn get_java_vm(
    _env: *mut jni::JNIEnv,
    output: *mut *mut jni::JavaVM,
) -> jni::jint {
    let Some(vm) = VM_HANDLE.get().copied() else {
        return jni::JNI_ERR;
    };
    if output.is_null() {
        return jni::JNI_EINVAL;
    }
    // SAFETY: JNI specifies a writable output pointer on JNI_OK.
    unsafe { *output = vm as *mut jni::JavaVM };
    jni::JNI_OK
}

include!("abi/calls.rs");

fn env_token(vm: &Vm, env: *mut jni::JNIEnv) -> Option<crate::ThreadEnv> {
    let current = THREAD_ENV.with(|slot| slot.0.get());
    if current == 0 || env as usize != current {
        return None;
    }
    vm.get_env()
}

unsafe fn c_string(pointer: *const c_char) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    // SAFETY: JNI strings are NUL-terminated for the duration of the call.
    Some(
        unsafe { CStr::from_ptr(pointer) }
            .to_string_lossy()
            .into_owned(),
    )
}

unsafe extern "system" fn destroy_vm(_vm: *mut jni::JavaVM) -> jni::jint {
    eprintln!("[jnivm] DestroyJavaVM is unsupported; keeping the process VM alive");
    jni::JNI_ERR
}

unsafe extern "system" fn attach_current_thread(
    _vm: *mut jni::JavaVM,
    output: *mut *mut c_void,
    _args: *mut c_void,
) -> jni::jint {
    let Some(env) = current_env() else {
        return jni::JNI_ERR;
    };
    if output.is_null() {
        return jni::JNI_EINVAL;
    }
    // SAFETY: JavaVM specifies a writable output pointer when Attach succeeds.
    unsafe { *output = env };
    jni::JNI_OK
}

unsafe extern "system" fn detach_current_thread(_vm: *mut jni::JavaVM) -> jni::jint {
    THREAD_ENV.with(|slot| {
        let raw = slot.0.replace(0);
        if raw == 0 {
            return jni::JNI_EDETACHED;
        }
        // SAFETY: this thread owns the boxed JNI table-pointer slot.
        unsafe { drop(Box::from_raw(raw as *mut jni::JNIEnv)) };
        if let Some(vm) = vm() {
            let _ = vm.detach_current_thread();
        }
        jni::JNI_OK
    })
}

unsafe extern "system" fn get_env(
    _vm: *mut jni::JavaVM,
    output: *mut *mut c_void,
    version: jni::jint,
) -> jni::jint {
    if output.is_null() {
        return jni::JNI_EINVAL;
    }
    if version != jni::JNI_VERSION_1_1
        && version != jni::JNI_VERSION_1_2
        && version != jni::JNI_VERSION_1_4
        && version != jni::JNI_VERSION_1_6
    {
        return jni::JNI_EVERSION;
    }
    let env = THREAD_ENV.with(|slot| slot.0.get());
    if env == 0 {
        return jni::JNI_EDETACHED;
    }
    // SAFETY: JavaVM specifies a writable output pointer on JNI_OK.
    unsafe { *output = env as *mut c_void };
    jni::JNI_OK
}

/// Run a garbage collection cycle on the active pure Rust JavaVM if one exists.
pub fn gc() -> crate::GcStats {
    let Some(vm) = vm() else {
        return crate::GcStats::default();
    };
    let (stats, _) = vm.gc();
    stats
}

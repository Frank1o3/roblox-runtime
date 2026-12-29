//! A small, pure Rust implementation of the JNI VM surface needed by the
//! Roblox runtime. The implementation is being built against the observed
//! surface in [`OBSERVED_SURFACE.md`](../OBSERVED_SURFACE.md).

macro_rules! eprintln {
    () => {{
        roblox_logging::emit(String::new());
    }};
    ($($arg:tt)*) => {{
        roblox_logging::emit(format!($($arg)*));
    }};
}

mod abi;
mod descriptor;
mod unresolved;
mod vm;

pub use abi::{
    call_on_load, class_ref, create_vm, current_env, gc, new_configuration,
    new_global_opaque_object, new_opaque_object, new_string_array_ref, new_string_ref, process_vm,
    register_method_handler, registered_native, string_object, vm_exists,
};
pub use descriptor::{
    DescriptorError, MethodDescriptor, Type, parse_field_descriptor, parse_method_descriptor,
};
pub use vm::{
    ClassId, FieldId, GcStats, JniError, JniValue, MethodHandler, MethodId, ObjectId, ObjectValue,
    ThreadEnv, Vm,
};

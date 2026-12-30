/// JNI entry points for the Rust-owned JavaVM.
pub mod jni {
    use std::ffi::c_void;

    /// Call Roblox's `JNI_OnLoad` with the Rust-owned JavaVM.
    ///
    /// # Safety
    /// `f` must point to the live `JNI_OnLoad` export of the mapped Roblox
    /// library.
    pub unsafe fn call_on_load(f: *mut c_void) -> Result<i32, String> {
        // SAFETY: the caller guarantees this is the mapped library's live
        // JNI_OnLoad export; jnivm contains panics at its JNI boundaries.
        unsafe { jnivm::call_on_load(f) }
    }

    /// Create the process JavaVM. Returns `None` when one already exists.
    pub fn create_vm() -> Option<*mut c_void> {
        jnivm::create_vm().ok()
    }

    /// The calling thread's Rust `JNIEnv*`.
    pub fn env() -> Option<*mut c_void> {
        jnivm::current_env()
    }
}

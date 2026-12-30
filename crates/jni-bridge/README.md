# roblox-jni-bridge

Rust-side integration between Roblox's Android native code and the runtime's
Java VM. The public `roblox_runtime::jni` facade is backed by this crate.

The accessibility and GameActivity modules live here because they implement
JNI-facing callbacks and compatibility state. The `jnivm` crate owns the Rust
VM and its object model. Platform services such as audio, battery, storage,
and system paths belong to their platform crates.

JNI and GameActivity behavior is Rust-owned over the single `jnivm` VM. Narrow
native bindings remain only where the host ABI requires C++: `va_list` decoding,
typed C++ exception boundaries around direct native calls, and legacy stdio.

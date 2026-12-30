# Client integration status

`rusty-blox` consumes the runtime through `roblox-runtime` and
`roblox-logging`. It does not depend directly on the runtime's internal linker
or JNI implementation crates.

## Current state

### Re-verified client build ownership (2026-11-15)

The parent repository's current `Cargo.toml` depends on the runtime by path and
declares no build script, CMake target, or C/C++ source outside the runtime
submodule. A scoped source/build-file search excluding `references/`, generated
output, and `roblox-runtime/` found no client-owned `.c/.cc/.cpp/.h/.hpp` files,
`CMakeLists.txt`, or `build.rs`. `.gitmodules` contains only the
`roblox-runtime` submodule. This establishes the client's direct project-owned
source/build status; it does not establish a C/C++-free transitive dependency
graph. Rust dependencies and host system libraries may use native build steps
and are tracked separately from code owned by this repository.

The client is not independently C++-free to build today because its path
dependency pulls in `roblox-abi` and `roblox-jni-bridge`, which depend on
`roblox-native-sys`; that crate configures CMake/Clang and builds the runtime's
native targets. No separate client CI/package workflow files were found in the
current checkout, so there are no such instructions to update yet.

- Engine ELF inspection and loading use the Rust implementation in
  `crates/linker`. The C++ bionic linker, its shim, patch, binding crate, and
  submodule have been removed.
- The JavaVM, `JNI_OnLoad` path, Roblox Android hooks, and GameActivity drivers
  all run on the single pure-Rust `jnivm` VM. The former companion libjnivm VM
  and its cross-VM reference fallbacks have been removed.
- Native build support remains for the runtime's C++ ABI, logging, and audio
  libraries plus narrow JNI host-ABI helpers (`va_list` decoding, typed
  exception boundaries, and legacy stdio), so Clang and CMake are still needed.
  The runtime checkout no longer requires a `third_party/libjnivm` submodule.
- OpenSL symbol registration and seven IID data exports are now Rust-owned in
  `roblox-abi`; the Java audio hooks are Rust-owned in `roblox-jni-bridge`, while
  `slCreateEngine`, object vtables, and native host audio backends remain C++.
- The bionic `getaddrinfo` and `freeaddrinfo` compatibility exports are now
  Rust-owned and tested in `roblox-abi`; `crates/native-sys/native/netdb_compat.cpp` has been
  removed from the CMake target.
- The client settings UI no longer offers a C++ linker/JNI backend selection
  or a C++ fallback toggle. `RuntimeOptions.host_libc` remains an independent,
  ABI-unsafe diagnostic option.

## Client API surface

The client uses `RuntimeConfig`, `RuntimeOptions`, `LoadedEngine`, session,
graphics, permissions, WebView, deeplink, logging, and
`roblox_runtime::jni::game_activity` APIs. The facade paths are unchanged by
the linker removal. The engine import types are now re-exported from
`crates/linker::imports` as `roblox_runtime::EngineImports` and
`ImportBinding`.

The `roblox_runtime::jni` path remains stable and is backed by the
`roblox-jni-bridge` crate. JNI hook modules such as accessibility and
GameActivity live in that bridge; the pure Rust `jnivm` crate owns VM state and
thread attachment. Native C++ bindings in the JNI bridge are limited to narrow
host-ABI helpers; JNI behavior and object lifetimes are Rust-owned.

## Follow-up

1. Complete the manual runtime checks listed in `porting-plan.md`, including
   live input, text/IME, and lifecycle parity. Live parity remains unverified.
2. Remove the remaining native compatibility libraries and update packaging
   requirements after their Rust replacements have build and runtime evidence.

//! Host Vulkan loader bridge and Android-to-desktop WSI translation.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

mod dispatch;
mod instance;
mod loader;
mod platform;
mod surface;
mod swapchain;

static ENABLED: AtomicBool = AtomicBool::new(false);

pub use loader::{LIBRARY_NAMES, available_for_surface, loader_symbol};
pub use platform::Surface;

/// Enable or disable exposing the host Vulkan loader to Roblox.
///
/// The runtime selects the backend before loading the engine. Keeping Vulkan
/// disabled by default prevents a caller that has not prepared graphics from
/// accidentally advertising a partially configured Vulkan implementation.
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

/// Configure the directory where intercepted SPIR-V shader modules are saved.
pub fn set_shader_capture_dir(path: &Path) {
    dispatch::set_shader_capture_dir(path);
}

/// Enable or disable capture of subsequently created shader modules.
pub fn set_shader_capture_enabled(enabled: bool) {
    dispatch::set_shader_capture_enabled(enabled);
}

/// Replace Vulkan SPIR-V by the digest of the shader Roblox originally requested.
pub fn set_shader_replacements(replacements: Vec<(String, String, Vec<u8>)>) {
    dispatch::set_shader_replacements(replacements);
}

/// Whether interception of new Vulkan/OpenGL shader inputs is currently active.
pub fn shader_capture_enabled() -> bool {
    dispatch::shader_capture_enabled()
}

/// Save an intercepted OpenGL ES shader source when shader capture is enabled.
pub fn capture_gl_shader_source(shader: u32, shader_type: u32, source: &[u8]) {
    dispatch::capture_gl_shader_source(shader, shader_type, source);
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Set the preferred present mode for this process (`auto`, `mailbox`,
/// `immediate`, `fifo`, `fifo-relaxed`, or `off`). Disabling VSync requests
/// immediate presentation. Unsupported modes are left to the engine's mode.
pub fn set_present_mode(mode: Option<&str>, vsync: bool, fps_limit: Option<u32>) {
    swapchain::set_present_mode(mode, vsync, fps_limit);
}

pub fn set_surface(surface: Option<Surface>) {
    platform::set_surface(surface);
}

pub fn resize_surface(width: u32, height: u32) {
    platform::resize_surface(width, height);
}

/// Export table for a virtual `libvulkan.so` loaded by the guest bionic linker.
pub fn library_symbols() -> Vec<(String, *mut c_void)> {
    vec![(
        "vkGetInstanceProcAddr".to_owned(),
        loader_symbol().unwrap_or(std::ptr::null_mut()),
    )]
}

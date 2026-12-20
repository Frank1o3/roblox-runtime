use ash::vk::{self, Handle};
use serde_json::json;
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};

pub(crate) static INSTANCE: AtomicUsize = AtomicUsize::new(0);
pub(crate) static PHYSICAL_DEVICE: AtomicUsize = AtomicUsize::new(0);
static HOST_GET_DEVICE_PROC_ADDR: AtomicUsize = AtomicUsize::new(0);
pub(crate) static HOST_CREATE_SWAPCHAIN: AtomicUsize = AtomicUsize::new(0);
pub(crate) static HOST_GET_SURFACE_CAPABILITIES: AtomicUsize = AtomicUsize::new(0);
pub(crate) static HOST_QUEUE_PRESENT: AtomicUsize = AtomicUsize::new(0);
static HOST_CREATE_DEVICE: AtomicUsize = AtomicUsize::new(0);
static HOST_CREATE_SHADER_MODULE: AtomicUsize = AtomicUsize::new(0);
static HOST_CREATE_GRAPHICS_PIPELINES: AtomicUsize = AtomicUsize::new(0);
static HOST_CREATE_COMPUTE_PIPELINES: AtomicUsize = AtomicUsize::new(0);
static HOST_BEGIN_COMMAND_BUFFER: AtomicUsize = AtomicUsize::new(0);
static HOST_CMD_BIND_PIPELINE: AtomicUsize = AtomicUsize::new(0);
static HOST_CMD_DRAW: AtomicUsize = AtomicUsize::new(0);
static HOST_CMD_DRAW_INDEXED: AtomicUsize = AtomicUsize::new(0);
static HOST_CMD_DRAW_INDIRECT: AtomicUsize = AtomicUsize::new(0);
static HOST_CMD_DRAW_INDEXED_INDIRECT: AtomicUsize = AtomicUsize::new(0);
static HOST_CMD_EXECUTE_COMMANDS: AtomicUsize = AtomicUsize::new(0);
static HOST_CMD_DISPATCH: AtomicUsize = AtomicUsize::new(0);
static HOST_QUEUE_SUBMIT: AtomicUsize = AtomicUsize::new(0);
static HOST_QUEUE_SUBMIT2: AtomicUsize = AtomicUsize::new(0);
static SHADER_CAPTURE_ENABLED: AtomicBool = AtomicBool::new(false);
static SHADER_REPLACEMENTS_ACTIVE: AtomicBool = AtomicBool::new(false);
static TRACKING_LIMIT_WARNING_EMITTED: AtomicBool = AtomicBool::new(false);
static SHADER_CAPTURE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);
static OPENGL_CAPTURE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);
static PIPELINE_CAPTURE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);
static SHADER_CAPTURE_DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
static PIPELINE_CAPTURE_RUN_ID: OnceLock<String> = OnceLock::new();
static SHADER_MODULES: OnceLock<Mutex<HashMap<u64, ShaderModuleRecord>>> = OnceLock::new();
static SHADER_REPLACEMENTS: OnceLock<RwLock<HashMap<String, HashMap<String, Vec<u8>>>>> =
    OnceLock::new();
static COMMAND_BUFFER_USAGE: OnceLock<Mutex<HashMap<u64, CommandBufferUsage>>> = OnceLock::new();
static PIPELINE_USAGE: OnceLock<Mutex<HashMap<u64, PipelineUsage>>> = OnceLock::new();
static PIPELINE_USAGE_SUBMITS: AtomicUsize = AtomicUsize::new(0);
static PIPELINE_CAPTURE_LOCK: Mutex<()> = Mutex::new(());
static OPENGL_CAPTURE_LOCK: Mutex<()> = Mutex::new(());

const MAX_TRACKED_SHADER_MODULES: usize = 4096;
const MAX_TRACKED_COMMAND_BUFFERS: usize = 1024;
const MAX_TRACKED_PIPELINES_PER_COMMAND_BUFFER: usize = 64;
const MAX_TRACKED_PIPELINES: usize = 4096;

#[derive(Clone, Default)]
struct ShaderModuleRecord {
    digest: String,
    file_name: Option<String>,
    byte_len: usize,
}

#[derive(Clone, Copy, Default)]
struct PipelineUsage {
    draw_calls: u64,
    indexed_draw_calls: u64,
    dispatch_calls: u64,
    command_buffer_submissions: u64,
    vertices: u64,
    indices: u64,
    workgroups: u64,
}

#[derive(Default)]
struct CommandBufferUsage {
    graphics_pipeline: u64,
    compute_pipeline: u64,
    by_pipeline: HashMap<u64, PipelineUsage>,
}

pub(crate) fn set_shader_capture_dir(path: &Path) {
    let _ = SHADER_CAPTURE_DIR.set(path.to_path_buf());
}

pub(crate) fn set_shader_capture_enabled(enabled: bool) {
    if !enabled {
        SHADER_CAPTURE_ENABLED.store(false, Ordering::Relaxed);
        flush_pipeline_usage("capture_disabled");
        if let Some(states) = COMMAND_BUFFER_USAGE.get() {
            states
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clear();
        }
        if let Some(usage) = PIPELINE_USAGE.get() {
            usage
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clear();
        }
        PIPELINE_USAGE_SUBMITS.store(0, Ordering::Relaxed);
    } else {
        SHADER_CAPTURE_ENABLED.store(true, Ordering::Relaxed);
    }
    eprintln!(
        "[graphics] shader capture {}",
        if enabled { "enabled" } else { "disabled" }
    );
}

pub(crate) fn shader_capture_enabled() -> bool {
    SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed)
}

pub(crate) fn set_shader_replacements(replacements: Vec<(String, String, Vec<u8>)>) {
    let mut map = HashMap::<String, HashMap<String, Vec<u8>>>::new();
    for (digest, stage, bytes) in replacements {
        map.entry(digest).or_default().insert(stage, bytes);
    }
    SHADER_REPLACEMENTS_ACTIVE.store(!map.is_empty(), Ordering::Relaxed);
    *SHADER_REPLACEMENTS
        .get_or_init(|| RwLock::new(HashMap::new()))
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = map;
}

fn raw(function: vk::PFN_vkVoidFunction) -> *mut c_void {
    super::loader::function_pointer(function)
}

pub(crate) extern "system" fn get_instance_proc_addr(
    instance: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    if !instance.is_null() {
        INSTANCE.store(instance.as_raw() as usize, Ordering::Relaxed);
    }
    if name.is_null() {
        return None;
    }
    // SAFETY: Vulkan requires a NUL-terminated function name.
    let bytes = unsafe { CStr::from_ptr(name) }.to_bytes();
    let wrapper = match bytes {
        b"vkGetInstanceProcAddr" => Some(get_instance_proc_addr as *const () as *mut c_void),
        b"vkCreateInstance" => Some(super::instance::create_instance as *const () as *mut c_void),
        b"vkEnumerateInstanceExtensionProperties" => Some(
            super::instance::enumerate_instance_extension_properties as *const () as *mut c_void,
        ),
        b"vkCreateAndroidSurfaceKHR" => {
            Some(super::surface::create_android_surface as *const () as *mut c_void)
        }
        b"vkGetDeviceProcAddr" => {
            let function = super::loader::host_proc(instance, c"vkGetDeviceProcAddr");
            HOST_GET_DEVICE_PROC_ADDR.store(raw(function) as usize, Ordering::Relaxed);
            Some(get_device_proc_addr as *const () as *mut c_void)
        }
        b"vkCreateDevice" => {
            let function = super::loader::host_proc(instance, c"vkCreateDevice");
            HOST_CREATE_DEVICE.store(raw(function) as usize, Ordering::Relaxed);
            Some(create_device as *const () as *mut c_void)
        }
        b"vkCreateShaderModule" => {
            HOST_CREATE_SHADER_MODULE.store(
                raw(super::loader::host_proc(instance, c"vkCreateShaderModule")) as usize,
                Ordering::Relaxed,
            );
            Some(create_shader_module as *const () as *mut c_void)
        }
        b"vkCreateGraphicsPipelines" => {
            HOST_CREATE_GRAPHICS_PIPELINES.store(
                raw(super::loader::host_proc(
                    instance,
                    c"vkCreateGraphicsPipelines",
                )) as usize,
                Ordering::Relaxed,
            );
            Some(create_graphics_pipelines as *const () as *mut c_void)
        }
        b"vkCreateComputePipelines" => {
            HOST_CREATE_COMPUTE_PIPELINES.store(
                raw(super::loader::host_proc(
                    instance,
                    c"vkCreateComputePipelines",
                )) as usize,
                Ordering::Relaxed,
            );
            Some(create_compute_pipelines as *const () as *mut c_void)
        }
        b"vkCreateSwapchainKHR" => {
            let function = super::loader::host_proc(instance, c"vkCreateSwapchainKHR");
            HOST_CREATE_SWAPCHAIN.store(raw(function) as usize, Ordering::Relaxed);
            Some(super::swapchain::create_swapchain as *const () as *mut c_void)
        }
        b"vkGetPhysicalDeviceSurfaceCapabilitiesKHR" => {
            let function =
                super::loader::host_proc(instance, c"vkGetPhysicalDeviceSurfaceCapabilitiesKHR");
            HOST_GET_SURFACE_CAPABILITIES.store(raw(function) as usize, Ordering::Relaxed);
            Some(super::swapchain::get_surface_capabilities as *const () as *mut c_void)
        }
        b"vkGetPhysicalDeviceSurfacePresentModesKHR" => {
            Some(super::swapchain::get_surface_present_modes as *const () as *mut c_void)
        }
        b"vkQueuePresentKHR" => {
            let function = super::loader::host_proc(instance, c"vkQueuePresentKHR");
            HOST_QUEUE_PRESENT.store(raw(function) as usize, Ordering::Relaxed);
            Some(super::swapchain::queue_present as *const () as *mut c_void)
        }
        _ => return super::loader::host_proc(instance, unsafe { CStr::from_ptr(name) }),
    };
    // SAFETY: every address in `wrapper` is a Vulkan system-ABI trampoline.
    wrapper.map(|address| unsafe { std::mem::transmute(address) })
}

extern "system" fn get_device_proc_addr(
    device: vk::Device,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let address = HOST_GET_DEVICE_PROC_ADDR.load(Ordering::Relaxed);
    if address == 0 || name.is_null() {
        return None;
    }
    type Function = unsafe extern "system" fn(vk::Device, *const c_char) -> vk::PFN_vkVoidFunction;
    // SAFETY: the pointer is the host loader's vkGetDeviceProcAddr.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: Vulkan requires a NUL-terminated function name.
    let c_name = unsafe { CStr::from_ptr(name) };
    match c_name.to_bytes() {
        b"vkCreateShaderModule" => {
            HOST_CREATE_SHADER_MODULE.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(create_shader_module as *const ()) })
        }
        b"vkCreateGraphicsPipelines" => {
            HOST_CREATE_GRAPHICS_PIPELINES.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(create_graphics_pipelines as *const ()) })
        }
        b"vkCreateComputePipelines" => {
            HOST_CREATE_COMPUTE_PIPELINES.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(create_compute_pipelines as *const ()) })
        }
        b"vkBeginCommandBuffer" => {
            HOST_BEGIN_COMMAND_BUFFER.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(begin_command_buffer as *const ()) })
        }
        b"vkCmdBindPipeline" => {
            HOST_CMD_BIND_PIPELINE.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(cmd_bind_pipeline as *const ()) })
        }
        b"vkCmdDraw" => {
            HOST_CMD_DRAW.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(cmd_draw as *const ()) })
        }
        b"vkCmdDrawIndexed" => {
            HOST_CMD_DRAW_INDEXED.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(cmd_draw_indexed as *const ()) })
        }
        b"vkCmdDrawIndirect" => {
            HOST_CMD_DRAW_INDIRECT.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(cmd_draw_indirect as *const ()) })
        }
        b"vkCmdDrawIndexedIndirect" => {
            HOST_CMD_DRAW_INDEXED_INDIRECT.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(cmd_draw_indexed_indirect as *const ()) })
        }
        b"vkCmdExecuteCommands" => {
            HOST_CMD_EXECUTE_COMMANDS.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(cmd_execute_commands as *const ()) })
        }
        b"vkCmdDispatch" => {
            HOST_CMD_DISPATCH.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(cmd_dispatch as *const ()) })
        }
        b"vkQueueSubmit" => {
            HOST_QUEUE_SUBMIT.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(queue_submit as *const ()) })
        }
        b"vkQueueSubmit2" | b"vkQueueSubmit2KHR" => {
            HOST_QUEUE_SUBMIT2.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(queue_submit2 as *const ()) })
        }
        b"vkCreateSwapchainKHR" => {
            HOST_CREATE_SWAPCHAIN.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(super::swapchain::create_swapchain as *const ()) })
        }
        b"vkQueuePresentKHR" => {
            HOST_QUEUE_PRESENT.store(
                raw(unsafe { function(device, name) }) as usize,
                Ordering::Relaxed,
            );
            Some(unsafe { std::mem::transmute(super::swapchain::queue_present as *const ()) })
        }
        _ => {
            // SAFETY: host GDeviceProcAddr is called with the original device/name.
            unsafe { function(device, name) }
        }
    }
}

extern "system" fn create_shader_module(
    device: vk::Device,
    info: *const vk::ShaderModuleCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::ShaderModule,
) -> vk::Result {
    let address = HOST_CREATE_SHADER_MODULE.load(Ordering::Relaxed);
    if address == 0 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    type Function = unsafe extern "system" fn(
        vk::Device,
        *const vk::ShaderModuleCreateInfo<'_>,
        *const vk::AllocationCallbacks<'_>,
        *mut vk::ShaderModule,
    ) -> vk::Result;
    // SAFETY: the pointer was resolved by the host loader for this Vulkan command.
    let function: Function = unsafe { std::mem::transmute(address) };
    let capture_enabled = SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed);
    let mut module_record = None;
    let mut replacement_words = None;
    let mut replacement_info = None;
    if !info.is_null() {
        // SAFETY: Vulkan's synchronous call contract requires a valid create-info pointer.
        let create_info = unsafe { &*info };
        let byte_len = create_info.code_size;
        let code = create_info.p_code;
        if !code.is_null()
            && byte_len >= 4
            && byte_len % 4 == 0
            && (capture_enabled || SHADER_REPLACEMENTS_ACTIVE.load(Ordering::Relaxed))
        {
            // SAFETY: p_code points to code_size bytes of SPIR-V for this call.
            let bytes = unsafe { std::slice::from_raw_parts(code.cast::<u8>(), byte_len) };
            // SPIR-V modules are little-endian words; reject unexpected payloads rather than
            // writing unrelated or malformed driver input with a .spv extension.
            if bytes.starts_with(&[0x03, 0x02, 0x23, 0x07]) {
                let digest = shader_digest(bytes);
                if capture_enabled {
                    module_record =
                        Some((bytes.to_vec(), digest.clone(), create_info.flags.as_raw()));
                }
                let replacement = if SHADER_REPLACEMENTS_ACTIVE.load(Ordering::Relaxed) {
                    let entry_stages = spirv_entry_stages(bytes);
                    let replacements = SHADER_REPLACEMENTS
                        .get_or_init(|| RwLock::new(HashMap::new()))
                        .read()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    replacements
                        .get(&digest)
                        .and_then(|by_stage| {
                            entry_stages.iter().find_map(|stage| {
                                by_stage
                                    .get(*stage)
                                    .filter(|_| replacement_stage_matches(stage, &entry_stages))
                            })
                        })
                        .cloned()
                } else {
                    None
                };
                let replacement = replacement.filter(|replacement| {
                    replacement.len() >= 4
                        && replacement.len() % 4 == 0
                        && replacement.starts_with(&[0x03, 0x02, 0x23, 0x07])
                });
                if let Some(replacement) = replacement {
                    let words = replacement
                        .chunks_exact(4)
                        .map(|word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
                        .collect::<Vec<_>>();
                    let mut changed = create_info.clone();
                    changed.code_size = replacement.len();
                    changed.p_code = words.as_ptr();
                    replacement_words = Some(words);
                    replacement_info = Some(changed);
                    eprintln!("[graphics] substituting Vulkan shader module {digest}");
                }
            }
        }
    }
    // SAFETY: `replacement_info` points to owned replacement words for this call, or the
    // original create-info pointer is forwarded unchanged.
    let result = unsafe {
        function(
            device,
            replacement_info.as_ref().map_or(info, |changed| changed),
            allocator,
            output,
        )
    };
    drop(replacement_words);
    if result == vk::Result::SUCCESS && !output.is_null() {
        let Some((bytes, digest, flags)) = module_record else {
            return result;
        };
        // SAFETY: Vulkan filled the caller-provided shader-module handle on success.
        let handle = unsafe { (*output).as_raw() };
        let file_name = save_shader_module(&bytes, flags, &digest);
        let modules = SHADER_MODULES.get_or_init(|| Mutex::new(HashMap::new()));
        if let Ok(mut modules) = modules.lock() {
            if let Some(record) = bounded_entry(&mut modules, handle, MAX_TRACKED_SHADER_MODULES) {
                *record = ShaderModuleRecord {
                    digest,
                    file_name,
                    byte_len: bytes.len(),
                };
            }
        }
    }
    result
}

fn shader_digest(bytes: &[u8]) -> String {
    format!(
        "{:016x}",
        bytes.iter().fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
    )
}

fn bounded_entry<K, V>(map: &mut HashMap<K, V>, key: K, limit: usize) -> Option<&mut V>
where
    K: Eq + std::hash::Hash,
    V: Default,
{
    if !map.contains_key(&key) && map.len() >= limit {
        if !TRACKING_LIMIT_WARNING_EMITTED.swap(true, Ordering::Relaxed) {
            eprintln!("[graphics] Vulkan capture tracking reached its memory limit");
        }
        return None;
    }
    Some(map.entry(key).or_default())
}

/// Read only OpEntryPoint execution models. This is a stage compatibility check,
/// not full SPIR-V validation; the Vulkan driver remains responsible for validating
/// module structure and interfaces.
fn spirv_entry_stages(bytes: &[u8]) -> Vec<&'static str> {
    if bytes.len() < 20 || bytes.len() % 4 != 0 || !bytes.starts_with(&[0x03, 0x02, 0x23, 0x07]) {
        return Vec::new();
    }
    let word = |index: usize| {
        let start = index * 4;
        u32::from_le_bytes(bytes[start..start + 4].try_into().ok()?).into()
    };
    let word_count = bytes.len() / 4;
    let mut cursor = 5usize;
    let mut stages = Vec::new();
    while cursor < word_count {
        let Some(instruction) = word(cursor) else {
            return Vec::new();
        };
        let count = (instruction >> 16) as usize;
        let opcode = instruction as u16;
        if count == 0 || cursor.saturating_add(count) > word_count {
            return Vec::new();
        }
        if opcode == 15 && count >= 4 {
            let Some(model) = word(cursor + 1) else {
                return Vec::new();
            };
            let stage = match model {
                0 => Some("vertex"),
                1 => Some("tessellation_control"),
                2 => Some("tessellation_evaluation"),
                3 => Some("geometry"),
                4 => Some("fragment"),
                5 => Some("compute"),
                _ => None,
            };
            if let Some(stage) = stage {
                if !stages.contains(&stage) {
                    stages.push(stage);
                }
            }
        }
        cursor += count;
    }
    stages
}

fn replacement_stage_matches(stage: &str, entry_stages: &[&str]) -> bool {
    entry_stages.contains(&stage)
}

#[cfg(test)]
mod shader_stage_tests {
    use super::{bounded_entry, spirv_entry_stages};

    fn module(models: &[u32]) -> Vec<u8> {
        let mut words = vec![0x0723_0203, 0x0001_0000, 0, 2, 0];
        for model in models {
            // OpEntryPoint, execution model, result id, and a NUL-terminated name.
            words.extend([0x0004_000f, *model, 1, 0]);
        }
        words.into_iter().flat_map(u32::to_le_bytes).collect()
    }

    #[test]
    fn identifies_declared_execution_stages() {
        assert_eq!(spirv_entry_stages(&module(&[0, 4])), ["vertex", "fragment"]);
    }

    #[test]
    fn malformed_instruction_stream_cannot_match_a_stage() {
        let mut bytes = module(&[5]);
        bytes[20..24].copy_from_slice(&0x0000_000f_u32.to_le_bytes());
        assert!(spirv_entry_stages(&bytes).is_empty());
    }

    #[test]
    fn rejects_non_spirv_and_short_modules() {
        assert!(spirv_entry_stages(&[0, 0, 0, 0]).is_empty());
        assert!(spirv_entry_stages(&module(&[5])[..16]).is_empty());
    }

    #[test]
    fn replacement_requires_digest_stage_pair_to_match() {
        let stages = spirv_entry_stages(&module(&[4]));
        assert!(super::replacement_stage_matches("fragment", &stages));
        assert!(!super::replacement_stage_matches("vertex", &stages));
    }

    #[test]
    fn tracking_maps_accept_existing_keys_but_refuse_growth_past_limit() {
        let mut map = std::collections::HashMap::from([(1, 10)]);
        *bounded_entry(&mut map, 1, 1).expect("existing entry remains available") = 11;
        assert!(bounded_entry(&mut map, 2, 1).is_none());
        assert_eq!(map, [(1, 11)].into());
    }
}

pub(crate) fn capture_gl_shader_source(shader: u32, shader_type: u32, source: &[u8]) {
    if !SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let Some(directory) = SHADER_CAPTURE_DIR.get() else {
        return;
    };
    let (stage, extension) = match shader_type {
        0x8B31 => ("vertex", "vert"),
        0x8B30 => ("fragment", "frag"),
        0x8DD9 => ("geometry", "geom"),
        0x8E88 => ("tess_control", "tesc"),
        0x8E87 => ("tess_evaluation", "tese"),
        0x91B9 => ("compute", "comp"),
        _ => ("unknown", "glsl"),
    };
    let sequence = OPENGL_CAPTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let digest = shader_digest(source);
    let file_name = format!("gl-{stage}-{sequence:06}-{digest}.{extension}");
    let path = directory.join(&file_name);
    let result = std::fs::create_dir_all(directory).and_then(|()| std::fs::write(&path, source));
    let Ok(_guard) = OPENGL_CAPTURE_LOCK.lock() else {
        return;
    };
    match result {
        Ok(()) => eprintln!(
            "[graphics] captured OpenGL ES {stage} shader {} bytes: {}",
            source.len(),
            path.display()
        ),
        Err(error) => eprintln!(
            "[graphics] failed to save OpenGL ES shader {}: {error}",
            path.display()
        ),
    }
    let log_path = directory.join("opengl-shader-capture.jsonl");
    let record = json!({
        "sequence": sequence,
        "shader_handle": shader,
        "shader_type": shader_type,
        "stage": stage,
        "bytes": source.len(),
        "digest_fnv64": digest,
        "file": file_name
    });
    let Ok(mut line) = serde_json::to_vec(&record) else {
        return;
    };
    line.push(b'\n');
    use std::io::Write as _;
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        if let Err(error) = file.write_all(&line) {
            eprintln!("[graphics] failed to append OpenGL shader record: {error}");
        }
    }
}

fn save_shader_module(bytes: &[u8], flags: u32, digest: &str) -> Option<String> {
    let Some(directory) = SHADER_CAPTURE_DIR.get() else {
        return None;
    };
    let sequence = SHADER_CAPTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let file_name = format!("shader-{sequence:06}-{digest}.spv");
    let path = directory.join(&file_name);
    let result = std::fs::create_dir_all(directory).and_then(|()| std::fs::write(&path, bytes));
    match &result {
        Ok(()) => eprintln!(
            "[graphics] captured Vulkan SPIR-V {} bytes flags=0x{flags:x}: {}",
            bytes.len(),
            path.display()
        ),
        Err(error) => eprintln!(
            "[graphics] failed to save Vulkan SPIR-V {}: {error}",
            path.display()
        ),
    }
    result.ok().map(|()| file_name)
}

extern "system" fn create_graphics_pipelines(
    device: vk::Device,
    cache: vk::PipelineCache,
    count: u32,
    infos: *const vk::GraphicsPipelineCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    outputs: *mut vk::Pipeline,
) -> vk::Result {
    let address = HOST_CREATE_GRAPHICS_PIPELINES.load(Ordering::Relaxed);
    if address == 0 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    type Function = unsafe extern "system" fn(
        vk::Device,
        vk::PipelineCache,
        u32,
        *const vk::GraphicsPipelineCreateInfo<'_>,
        *const vk::AllocationCallbacks<'_>,
        *mut vk::Pipeline,
    ) -> vk::Result;
    // SAFETY: resolved from the host loader for vkCreateGraphicsPipelines.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: arguments are forwarded unchanged under Vulkan's contract.
    let result = unsafe { function(device, cache, count, infos, allocator, outputs) };
    if result == vk::Result::SUCCESS
        && SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed)
        && count > 0
        && !infos.is_null()
        && !outputs.is_null()
    {
        // SAFETY: Vulkan's count and pointers describe arrays valid for this call.
        let infos = unsafe { std::slice::from_raw_parts(infos, count as usize) };
        // SAFETY: successful creation filled one output handle per create-info.
        let outputs = unsafe { std::slice::from_raw_parts(outputs, count as usize) };
        for (info, pipeline) in infos.iter().zip(outputs) {
            if !pipeline.is_null() {
                record_graphics_pipeline(*pipeline, info);
            }
        }
    }
    result
}

extern "system" fn create_compute_pipelines(
    device: vk::Device,
    cache: vk::PipelineCache,
    count: u32,
    infos: *const vk::ComputePipelineCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    outputs: *mut vk::Pipeline,
) -> vk::Result {
    let address = HOST_CREATE_COMPUTE_PIPELINES.load(Ordering::Relaxed);
    if address == 0 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    type Function = unsafe extern "system" fn(
        vk::Device,
        vk::PipelineCache,
        u32,
        *const vk::ComputePipelineCreateInfo<'_>,
        *const vk::AllocationCallbacks<'_>,
        *mut vk::Pipeline,
    ) -> vk::Result;
    // SAFETY: resolved from the host loader for vkCreateComputePipelines.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: arguments are forwarded unchanged under Vulkan's contract.
    let result = unsafe { function(device, cache, count, infos, allocator, outputs) };
    if result == vk::Result::SUCCESS
        && SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed)
        && count > 0
        && !infos.is_null()
        && !outputs.is_null()
    {
        // SAFETY: Vulkan's count and pointers describe arrays valid for this call.
        let infos = unsafe { std::slice::from_raw_parts(infos, count as usize) };
        // SAFETY: successful creation filled one output handle per create-info.
        let outputs = unsafe { std::slice::from_raw_parts(outputs, count as usize) };
        for (info, pipeline) in infos.iter().zip(outputs) {
            if !pipeline.is_null() {
                record_compute_pipeline(*pipeline, info);
            }
        }
    }
    result
}

extern "system" fn begin_command_buffer(
    command_buffer: vk::CommandBuffer,
    info: *const vk::CommandBufferBeginInfo<'_>,
) -> vk::Result {
    let address = HOST_BEGIN_COMMAND_BUFFER.load(Ordering::Relaxed);
    if address == 0 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    type Function = unsafe extern "system" fn(
        vk::CommandBuffer,
        *const vk::CommandBufferBeginInfo<'_>,
    ) -> vk::Result;
    // SAFETY: resolved from the host loader for vkBeginCommandBuffer.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: arguments are forwarded unchanged under Vulkan's command contract.
    let result = unsafe { function(command_buffer, info) };
    if result == vk::Result::SUCCESS && SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed) {
        let mut states = COMMAND_BUFFER_USAGE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(state) = bounded_entry(
            &mut states,
            command_buffer.as_raw(),
            MAX_TRACKED_COMMAND_BUFFERS,
        ) {
            state.graphics_pipeline = 0;
            state.compute_pipeline = 0;
            state.by_pipeline.clear();
        }
    }
    result
}

extern "system" fn cmd_bind_pipeline(
    command_buffer: vk::CommandBuffer,
    bind_point: vk::PipelineBindPoint,
    pipeline: vk::Pipeline,
) {
    let address = HOST_CMD_BIND_PIPELINE.load(Ordering::Relaxed);
    if address == 0 {
        return;
    }
    type Function =
        unsafe extern "system" fn(vk::CommandBuffer, vk::PipelineBindPoint, vk::Pipeline);
    // SAFETY: resolved from the host loader for vkCmdBindPipeline.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: the command buffer and pipeline are passed through unchanged.
    unsafe { function(command_buffer, bind_point, pipeline) };
    if !SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let mut states = COMMAND_BUFFER_USAGE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(state) = bounded_entry(
        &mut states,
        command_buffer.as_raw(),
        MAX_TRACKED_COMMAND_BUFFERS,
    ) else {
        return;
    };
    match bind_point {
        vk::PipelineBindPoint::GRAPHICS => state.graphics_pipeline = pipeline.as_raw(),
        vk::PipelineBindPoint::COMPUTE => state.compute_pipeline = pipeline.as_raw(),
        _ => {}
    }
}

extern "system" fn cmd_draw(
    command_buffer: vk::CommandBuffer,
    vertex_count: u32,
    instance_count: u32,
    first_vertex: u32,
    first_instance: u32,
) {
    let address = HOST_CMD_DRAW.load(Ordering::Relaxed);
    if address == 0 {
        return;
    }
    type Function = unsafe extern "system" fn(vk::CommandBuffer, u32, u32, u32, u32);
    // SAFETY: resolved from the host loader for vkCmdDraw.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: command arguments are forwarded unchanged.
    unsafe {
        function(
            command_buffer,
            vertex_count,
            instance_count,
            first_vertex,
            first_instance,
        )
    };
    record_graphics_draw(
        command_buffer,
        1,
        u64::from(vertex_count).saturating_mul(u64::from(instance_count)),
        false,
    );
}

extern "system" fn cmd_draw_indexed(
    command_buffer: vk::CommandBuffer,
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    vertex_offset: i32,
    first_instance: u32,
) {
    let address = HOST_CMD_DRAW_INDEXED.load(Ordering::Relaxed);
    if address == 0 {
        return;
    }
    type Function = unsafe extern "system" fn(vk::CommandBuffer, u32, u32, u32, i32, u32);
    // SAFETY: resolved from the host loader for vkCmdDrawIndexed.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: command arguments are forwarded unchanged.
    unsafe {
        function(
            command_buffer,
            index_count,
            instance_count,
            first_index,
            vertex_offset,
            first_instance,
        )
    };
    record_graphics_draw(
        command_buffer,
        1,
        u64::from(index_count).saturating_mul(u64::from(instance_count)),
        true,
    );
}

extern "system" fn cmd_draw_indirect(
    command_buffer: vk::CommandBuffer,
    buffer: vk::Buffer,
    offset: vk::DeviceSize,
    draw_count: u32,
    stride: u32,
) {
    let address = HOST_CMD_DRAW_INDIRECT.load(Ordering::Relaxed);
    if address == 0 {
        return;
    }
    type Function =
        unsafe extern "system" fn(vk::CommandBuffer, vk::Buffer, vk::DeviceSize, u32, u32);
    // SAFETY: resolved from the host loader for vkCmdDrawIndirect.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: command arguments are forwarded unchanged.
    unsafe { function(command_buffer, buffer, offset, draw_count, stride) };
    record_graphics_draw(command_buffer, draw_count, 0, false);
}

extern "system" fn cmd_draw_indexed_indirect(
    command_buffer: vk::CommandBuffer,
    buffer: vk::Buffer,
    offset: vk::DeviceSize,
    draw_count: u32,
    stride: u32,
) {
    let address = HOST_CMD_DRAW_INDEXED_INDIRECT.load(Ordering::Relaxed);
    if address == 0 {
        return;
    }
    type Function =
        unsafe extern "system" fn(vk::CommandBuffer, vk::Buffer, vk::DeviceSize, u32, u32);
    // SAFETY: resolved from the host loader for vkCmdDrawIndexedIndirect.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: command arguments are forwarded unchanged.
    unsafe { function(command_buffer, buffer, offset, draw_count, stride) };
    record_graphics_draw(command_buffer, draw_count, 0, true);
}

fn record_graphics_draw(
    command_buffer: vk::CommandBuffer,
    draw_count: u32,
    elements: u64,
    indexed: bool,
) {
    if !SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let mut states = COMMAND_BUFFER_USAGE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(state) = bounded_entry(
        &mut states,
        command_buffer.as_raw(),
        MAX_TRACKED_COMMAND_BUFFERS,
    ) else {
        return;
    };
    if state.graphics_pipeline == 0 {
        return;
    }
    let pipeline = state.graphics_pipeline;
    let Some(usage) = bounded_entry(
        &mut state.by_pipeline,
        pipeline,
        MAX_TRACKED_PIPELINES_PER_COMMAND_BUFFER,
    ) else {
        return;
    };
    if indexed {
        usage.indexed_draw_calls = usage
            .indexed_draw_calls
            .saturating_add(u64::from(draw_count));
        usage.indices = usage.indices.saturating_add(elements);
    } else {
        usage.draw_calls = usage.draw_calls.saturating_add(u64::from(draw_count));
        usage.vertices = usage.vertices.saturating_add(elements);
    }
}

extern "system" fn cmd_execute_commands(
    command_buffer: vk::CommandBuffer,
    count: u32,
    secondary_command_buffers: *const vk::CommandBuffer,
) {
    let address = HOST_CMD_EXECUTE_COMMANDS.load(Ordering::Relaxed);
    if address == 0 {
        return;
    }
    type Function = unsafe extern "system" fn(vk::CommandBuffer, u32, *const vk::CommandBuffer);
    // SAFETY: resolved from the host loader for vkCmdExecuteCommands.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: command arguments are forwarded unchanged.
    unsafe { function(command_buffer, count, secondary_command_buffers) };
    if !SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed)
        || count == 0
        || secondary_command_buffers.is_null()
    {
        return;
    }
    // SAFETY: Vulkan's count and pointer describe the secondary command-buffer array.
    let secondary =
        unsafe { std::slice::from_raw_parts(secondary_command_buffers, count as usize) };
    let mut states = COMMAND_BUFFER_USAGE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut secondary_usage = HashMap::<u64, PipelineUsage>::new();
    for buffer in secondary {
        let Some(state) = states.get(&buffer.as_raw()) else {
            continue;
        };
        for (&pipeline, counts) in &state.by_pipeline {
            let Some(total) = bounded_entry(
                &mut secondary_usage,
                pipeline,
                MAX_TRACKED_PIPELINES_PER_COMMAND_BUFFER,
            ) else {
                continue;
            };
            total.draw_calls = total.draw_calls.saturating_add(counts.draw_calls);
            total.indexed_draw_calls = total
                .indexed_draw_calls
                .saturating_add(counts.indexed_draw_calls);
            total.dispatch_calls = total.dispatch_calls.saturating_add(counts.dispatch_calls);
            total.vertices = total.vertices.saturating_add(counts.vertices);
            total.indices = total.indices.saturating_add(counts.indices);
            total.workgroups = total.workgroups.saturating_add(counts.workgroups);
        }
    }
    let Some(primary) = bounded_entry(
        &mut states,
        command_buffer.as_raw(),
        MAX_TRACKED_COMMAND_BUFFERS,
    ) else {
        return;
    };
    for (pipeline, counts) in secondary_usage {
        let Some(target) = bounded_entry(
            &mut primary.by_pipeline,
            pipeline,
            MAX_TRACKED_PIPELINES_PER_COMMAND_BUFFER,
        ) else {
            continue;
        };
        target.draw_calls = target.draw_calls.saturating_add(counts.draw_calls);
        target.indexed_draw_calls = target
            .indexed_draw_calls
            .saturating_add(counts.indexed_draw_calls);
        target.dispatch_calls = target.dispatch_calls.saturating_add(counts.dispatch_calls);
        target.vertices = target.vertices.saturating_add(counts.vertices);
        target.indices = target.indices.saturating_add(counts.indices);
        target.workgroups = target.workgroups.saturating_add(counts.workgroups);
    }
}

extern "system" fn cmd_dispatch(
    command_buffer: vk::CommandBuffer,
    group_count_x: u32,
    group_count_y: u32,
    group_count_z: u32,
) {
    let address = HOST_CMD_DISPATCH.load(Ordering::Relaxed);
    if address == 0 {
        return;
    }
    type Function = unsafe extern "system" fn(vk::CommandBuffer, u32, u32, u32);
    // SAFETY: resolved from the host loader for vkCmdDispatch.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: command arguments are forwarded unchanged.
    unsafe { function(command_buffer, group_count_x, group_count_y, group_count_z) };
    if !SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let mut states = COMMAND_BUFFER_USAGE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(state) = bounded_entry(
        &mut states,
        command_buffer.as_raw(),
        MAX_TRACKED_COMMAND_BUFFERS,
    ) else {
        return;
    };
    if state.compute_pipeline == 0 {
        return;
    }
    let pipeline = state.compute_pipeline;
    let Some(usage) = bounded_entry(
        &mut state.by_pipeline,
        pipeline,
        MAX_TRACKED_PIPELINES_PER_COMMAND_BUFFER,
    ) else {
        return;
    };
    usage.dispatch_calls = usage.dispatch_calls.saturating_add(1);
    usage.workgroups = usage.workgroups.saturating_add(
        u64::from(group_count_x)
            .saturating_mul(u64::from(group_count_y))
            .saturating_mul(u64::from(group_count_z)),
    );
}

extern "system" fn queue_submit(
    queue: vk::Queue,
    submit_count: u32,
    submits: *const vk::SubmitInfo<'_>,
    fence: vk::Fence,
) -> vk::Result {
    let address = HOST_QUEUE_SUBMIT.load(Ordering::Relaxed);
    if address == 0 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    type Function = unsafe extern "system" fn(
        vk::Queue,
        u32,
        *const vk::SubmitInfo<'_>,
        vk::Fence,
    ) -> vk::Result;
    // SAFETY: resolved from the host loader for vkQueueSubmit.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: arguments are forwarded unchanged under Vulkan's queue submission contract.
    let result = unsafe { function(queue, submit_count, submits, fence) };
    if result == vk::Result::SUCCESS
        && SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed)
        && submit_count > 0
        && !submits.is_null()
    {
        record_submitted_command_buffers(submit_count, submits);
    }
    result
}

fn record_submitted_command_buffers(submit_count: u32, submits: *const vk::SubmitInfo<'_>) {
    // SAFETY: vkQueueSubmit's count and pointer describe valid submit-info records.
    let submits = unsafe { std::slice::from_raw_parts(submits, submit_count as usize) };
    let mut command_buffers = Vec::new();
    for submit in submits {
        if submit.command_buffer_count == 0 || submit.p_command_buffers.is_null() {
            continue;
        }
        // SAFETY: VkSubmitInfo's command-buffer count and pointer form a valid array.
        let buffers = unsafe {
            std::slice::from_raw_parts(
                submit.p_command_buffers,
                submit.command_buffer_count as usize,
            )
        };
        command_buffers.extend_from_slice(buffers);
    }
    record_submitted_buffers(&command_buffers);
}

extern "system" fn queue_submit2(
    queue: vk::Queue,
    submit_count: u32,
    submits: *const vk::SubmitInfo2<'_>,
    fence: vk::Fence,
) -> vk::Result {
    let address = HOST_QUEUE_SUBMIT2.load(Ordering::Relaxed);
    if address == 0 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    type Function = unsafe extern "system" fn(
        vk::Queue,
        u32,
        *const vk::SubmitInfo2<'_>,
        vk::Fence,
    ) -> vk::Result;
    // SAFETY: resolved from the host loader for vkQueueSubmit2 or its KHR alias.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: arguments are forwarded unchanged under Vulkan's queue submission contract.
    let result = unsafe { function(queue, submit_count, submits, fence) };
    if result == vk::Result::SUCCESS
        && SHADER_CAPTURE_ENABLED.load(Ordering::Relaxed)
        && submit_count > 0
        && !submits.is_null()
    {
        record_submitted_command_buffers2(submit_count, submits);
    }
    result
}

fn record_submitted_command_buffers2(submit_count: u32, submits: *const vk::SubmitInfo2<'_>) {
    // SAFETY: vkQueueSubmit2's count and pointer describe valid submit-info records.
    let submits = unsafe { std::slice::from_raw_parts(submits, submit_count as usize) };
    let mut command_buffers = Vec::new();
    for submit in submits {
        if submit.command_buffer_info_count == 0 || submit.p_command_buffer_infos.is_null() {
            continue;
        }
        // SAFETY: VkSubmitInfo2's count and pointer form a valid command-buffer-info array.
        let infos = unsafe {
            std::slice::from_raw_parts(
                submit.p_command_buffer_infos,
                submit.command_buffer_info_count as usize,
            )
        };
        command_buffers.extend(infos.iter().map(|info| info.command_buffer));
    }
    record_submitted_buffers(&command_buffers);
}

fn record_submitted_buffers(command_buffers: &[vk::CommandBuffer]) {
    let states = COMMAND_BUFFER_USAGE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut aggregate = PIPELINE_USAGE
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for command_buffer in command_buffers {
        let Some(state) = states.get(&command_buffer.as_raw()) else {
            continue;
        };
        for (&pipeline, counts) in &state.by_pipeline {
            let Some(total) = bounded_entry(&mut aggregate, pipeline, MAX_TRACKED_PIPELINES) else {
                continue;
            };
            total.draw_calls = total.draw_calls.saturating_add(counts.draw_calls);
            total.indexed_draw_calls = total
                .indexed_draw_calls
                .saturating_add(counts.indexed_draw_calls);
            total.dispatch_calls = total.dispatch_calls.saturating_add(counts.dispatch_calls);
            total.vertices = total.vertices.saturating_add(counts.vertices);
            total.indices = total.indices.saturating_add(counts.indices);
            total.workgroups = total.workgroups.saturating_add(counts.workgroups);
            total.command_buffer_submissions = total.command_buffer_submissions.saturating_add(1);
        }
    }
    drop(aggregate);
    drop(states);
    let submit_number = PIPELINE_USAGE_SUBMITS.fetch_add(1, Ordering::Relaxed) + 1;
    if submit_number % 120 == 0 {
        flush_pipeline_usage("periodic");
    }
}

fn flush_pipeline_usage(reason: &str) {
    let Some(directory) = SHADER_CAPTURE_DIR.get() else {
        return;
    };
    let Some(usage) = PIPELINE_USAGE.get() else {
        return;
    };
    let Ok(mut usage) = usage.lock() else {
        return;
    };
    if usage.is_empty() {
        PIPELINE_USAGE_SUBMITS.store(0, Ordering::Relaxed);
        return;
    }
    let mut pipelines = std::mem::take(&mut *usage)
        .into_iter()
        .map(|(pipeline, counts)| {
            json!({
                "pipeline": format!("0x{pipeline:x}"),
                "draw_calls": counts.draw_calls,
                "indexed_draw_calls": counts.indexed_draw_calls,
                "dispatch_calls": counts.dispatch_calls,
                "command_buffer_submissions": counts.command_buffer_submissions,
                "vertices": counts.vertices,
                "indices": counts.indices,
                "workgroups": counts.workgroups
            })
        })
        .collect::<Vec<_>>();
    pipelines.sort_by(|left, right| left["pipeline"].as_str().cmp(&right["pipeline"].as_str()));
    let submit_calls = PIPELINE_USAGE_SUBMITS.swap(0, Ordering::Relaxed);
    let record = json!({
        "kind": "pipeline_usage",
        "reason": reason,
        "submit_calls": submit_calls,
        "pipelines": pipelines
    });
    let Ok(mut line) = serde_json::to_vec(&record) else {
        return;
    };
    line.push(b'\n');
    let Ok(_guard) = PIPELINE_CAPTURE_LOCK.lock() else {
        return;
    };
    let run_id = PIPELINE_CAPTURE_RUN_ID.get_or_init(|| {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis());
        format!("{}-{timestamp}", std::process::id())
    });
    let path = directory.join(format!("pipeline-usage-{run_id}.jsonl"));
    let result = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(directory)?;
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        file.write_all(&line)
    })();
    if let Err(error) = result {
        eprintln!("[graphics] failed to append Vulkan pipeline usage record: {error}");
    }
}

fn module_json(module: vk::ShaderModule) -> serde_json::Value {
    let modules = SHADER_MODULES.get_or_init(|| Mutex::new(HashMap::new()));
    modules
        .lock()
        .ok()
        .and_then(|modules| modules.get(&module.as_raw()).cloned())
        .map_or_else(
            || json!({ "handle": format!("0x{:x}", module.as_raw()), "captured": false }),
            |record| {
                json!({
                    "handle": format!("0x{:x}", module.as_raw()),
                    "digest_fnv64": record.digest,
                    "file": record.file_name,
                    "bytes": record.byte_len,
                    "captured": record.file_name.is_some()
                })
            },
        )
}

fn stage_json(stage: &vk::PipelineShaderStageCreateInfo<'_>) -> serde_json::Value {
    let entry = if stage.p_name.is_null() {
        String::new()
    } else {
        // SAFETY: Vulkan requires pName to be a valid NUL-terminated string.
        unsafe { CStr::from_ptr(stage.p_name) }
            .to_string_lossy()
            .into_owned()
    };
    json!({
        "stage_bits": stage.stage.as_raw(),
        "stage_name": shader_stage_name(stage.stage),
        "entry_point": entry,
        "module": module_json(stage.module)
    })
}

fn shader_stage_name(stage: vk::ShaderStageFlags) -> &'static str {
    match stage {
        vk::ShaderStageFlags::VERTEX => "vertex",
        vk::ShaderStageFlags::TESSELLATION_CONTROL => "tessellation_control",
        vk::ShaderStageFlags::TESSELLATION_EVALUATION => "tessellation_evaluation",
        vk::ShaderStageFlags::GEOMETRY => "geometry",
        vk::ShaderStageFlags::FRAGMENT => "fragment",
        vk::ShaderStageFlags::COMPUTE => "compute",
        _ => "other",
    }
}

fn record_graphics_pipeline(pipeline: vk::Pipeline, info: &vk::GraphicsPipelineCreateInfo<'_>) {
    let stages = if info.stage_count == 0 || info.p_stages.is_null() {
        Vec::new()
    } else {
        // SAFETY: the create-info's paired count and pointer are valid for this call.
        unsafe { std::slice::from_raw_parts(info.p_stages, info.stage_count as usize) }
            .iter()
            .map(stage_json)
            .collect()
    };
    append_pipeline_record(json!({
        "kind": "graphics",
        "pipeline": format!("0x{:x}", pipeline.as_raw()),
        "layout": format!("0x{:x}", info.layout.as_raw()),
        "render_pass": format!("0x{:x}", info.render_pass.as_raw()),
        "subpass": info.subpass,
        "stages": stages
    }));
}

fn record_compute_pipeline(pipeline: vk::Pipeline, info: &vk::ComputePipelineCreateInfo<'_>) {
    append_pipeline_record(json!({
        "kind": "compute",
        "pipeline": format!("0x{:x}", pipeline.as_raw()),
        "layout": format!("0x{:x}", info.layout.as_raw()),
        "stage": stage_json(&info.stage)
    }));
}

fn append_pipeline_record(mut value: serde_json::Value) {
    let Some(directory) = SHADER_CAPTURE_DIR.get() else {
        return;
    };
    let sequence = PIPELINE_CAPTURE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    value["sequence"] = json!(sequence);
    let Ok(line) = serde_json::to_vec(&value) else {
        return;
    };
    let Ok(_guard) = PIPELINE_CAPTURE_LOCK.lock() else {
        return;
    };
    let run_id = PIPELINE_CAPTURE_RUN_ID.get_or_init(|| {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_millis());
        format!("{}-{timestamp}", std::process::id())
    });
    let path = directory.join(format!("pipeline-capture-{run_id}.jsonl"));
    let result = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(directory)?;
        use std::io::Write as _;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        file.write_all(&line)?;
        file.write_all(b"\n")
    })();
    if let Err(error) = result {
        eprintln!("[graphics] failed to append Vulkan pipeline record: {error}");
    }
}

extern "system" fn create_device(
    physical_device: vk::PhysicalDevice,
    info: *const vk::DeviceCreateInfo<'_>,
    allocator: *const vk::AllocationCallbacks<'_>,
    output: *mut vk::Device,
) -> vk::Result {
    let address = HOST_CREATE_DEVICE.load(Ordering::Relaxed);
    if address == 0 {
        return vk::Result::ERROR_INITIALIZATION_FAILED;
    }
    type Function = unsafe extern "system" fn(
        vk::PhysicalDevice,
        *const vk::DeviceCreateInfo<'_>,
        *const vk::AllocationCallbacks<'_>,
        *mut vk::Device,
    ) -> vk::Result;
    // SAFETY: the pointer was resolved from the host loader as vkCreateDevice.
    let function: Function = unsafe { std::mem::transmute(address) };
    // SAFETY: the arguments are forwarded unmodified under Vulkan's contract.
    let result = unsafe { function(physical_device, info, allocator, output) };
    if result == vk::Result::SUCCESS {
        PHYSICAL_DEVICE.store(physical_device.as_raw() as usize, Ordering::Relaxed);
    }
    result
}

//! Load backend-specific shader replacements from shader-pack ZIP archives.

use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_REPLACEMENT_BYTES: u64 = 32 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Deserialize)]
struct Manifest {
    format_version: u32,
    name: String,
    backend: String,
    replacements: Vec<Replacement>,
}

#[derive(Deserialize)]
struct Replacement {
    original: String,
    stage: String,
    file: String,
}

pub(crate) struct LoadedPack {
    pub name: String,
    pub replacements: HashMap<String, (String, Vec<u8>)>,
}

pub(crate) fn load(path: &Path, expected_backend: &str) -> Result<LoadedPack, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| format!("{}: invalid ZIP: {error}", path.display()))?;
    let mut manifest_file = archive
        .by_name("shaderpack.json")
        .map_err(|_| format!("{}: missing shaderpack.json", path.display()))?;
    if manifest_file.size() > MAX_MANIFEST_BYTES {
        return Err(format!("{}: shaderpack.json exceeds 1 MiB", path.display()));
    }
    let mut manifest_bytes = Vec::with_capacity(manifest_file.size() as usize);
    manifest_file
        .read_to_end(&mut manifest_bytes)
        .map_err(|error| format!("{}: cannot read manifest: {error}", path.display()))?;
    drop(manifest_file);
    let manifest: Manifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|error| format!("{}: invalid shaderpack.json: {error}", path.display()))?;
    if manifest.format_version != 1 {
        return Err(format!(
            "{}: unsupported shader-pack format version",
            path.display()
        ));
    }
    if manifest.backend != expected_backend {
        return Err(format!(
            "{}: pack backend is {}, expected {}",
            path.display(),
            manifest.backend,
            expected_backend
        ));
    }
    if manifest.name.trim().is_empty() {
        return Err(format!(
            "{}: shader pack name cannot be empty",
            path.display()
        ));
    }

    let mut total_bytes = 0u64;
    let mut replacements = HashMap::new();
    for replacement in manifest.replacements {
        let valid_stage = match expected_backend {
            "opengl" => matches!(
                replacement.stage.as_str(),
                "vertex"
                    | "fragment"
                    | "compute"
                    | "geometry"
                    | "tessellation_control"
                    | "tessellation_evaluation"
            ),
            "vulkan" => matches!(
                replacement.stage.as_str(),
                "vertex"
                    | "fragment"
                    | "compute"
                    | "geometry"
                    | "tessellation_control"
                    | "tessellation_evaluation"
            ),
            _ => false,
        };
        if !valid_stage {
            return Err(format!(
                "{}: unsupported shader stage {:?}",
                path.display(),
                replacement.stage
            ));
        }
        let original = replacement.original.to_ascii_lowercase();
        if original.len() != 16 || !original.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(format!(
                "{}: invalid original shader digest {original:?}",
                path.display()
            ));
        }
        let mut entry = archive.by_name(&replacement.file).map_err(|_| {
            format!(
                "{}: missing replacement file {}",
                path.display(),
                replacement.file
            )
        })?;
        let size = entry.size();
        if size == 0 || size > MAX_REPLACEMENT_BYTES {
            return Err(format!(
                "{}: replacement {} has invalid size",
                path.display(),
                replacement.file
            ));
        }
        total_bytes = total_bytes.saturating_add(size);
        if total_bytes > MAX_TOTAL_BYTES {
            return Err(format!("{}: replacements exceed 256 MiB", path.display()));
        }
        let mut bytes = Vec::with_capacity(size as usize);
        entry.read_to_end(&mut bytes).map_err(|error| {
            format!(
                "{}: cannot read {}: {error}",
                path.display(),
                replacement.file
            )
        })?;
        if bytes.len() as u64 != size {
            return Err(format!(
                "{}: truncated replacement {}",
                path.display(),
                replacement.file
            ));
        }
        match expected_backend {
            "opengl" => {
                if std::str::from_utf8(&bytes).is_err() || bytes.contains(&0) {
                    return Err(format!(
                        "{}: OpenGL replacement {} must be NUL-free UTF-8 GLSL",
                        path.display(),
                        replacement.file
                    ));
                }
            }
            "vulkan" => {
                if bytes.len() < 20
                    || bytes.len() % 4 != 0
                    || !bytes.starts_with(&[0x03, 0x02, 0x23, 0x07])
                {
                    return Err(format!(
                        "{}: Vulkan replacement {} is not a SPIR-V module",
                        path.display(),
                        replacement.file
                    ));
                }
            }
            _ => unreachable!(),
        }
        if replacements
            .insert(original.clone(), (replacement.stage, bytes))
            .is_some()
        {
            return Err(format!(
                "{}: duplicate replacement for {original}",
                path.display()
            ));
        }
    }
    Ok(LoadedPack {
        name: manifest.name,
        replacements,
    })
}

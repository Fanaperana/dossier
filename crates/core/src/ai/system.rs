//! What this PC has for the built-in AI: system memory, and the GPUs the helper's llama.cpp
//! sees (with their memory). Settings compares these with each model's needs. Cheap: memory
//! from the OS, GPUs from one run of `dossier-ai --devices`, remembered for the app's run.

use std::process::{Command, Stdio};
use std::sync::OnceLock;

use dossier_ai_proto::Device;
use serde::Serialize;

use super::builtin;

#[derive(Clone, Debug, Default, Serialize)]
pub struct SystemInfo {
    /// Total system memory in bytes (0 when unknown).
    pub ram_total: u64,
    /// GPUs the built-in AI can use (none: it runs on the CPU).
    pub gpus: Vec<Gpu>,
    /// What the helper was built for: `cuda`, `vulkan`, `metal`, `cpu`; `None` without a helper.
    pub helper_backend: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Gpu {
    pub name: String,
    pub vram_total: u64,
    pub vram_free: u64,
    /// `true` for a GPU that shares system memory (most laptops without a graphics card).
    pub integrated: bool,
}

/// The helper's build and devices, asked once per run of the app.
struct HelperInfo {
    backend: Option<String>,
    devices: Vec<Device>,
}

fn helper_info() -> &'static HelperInfo {
    static H: OnceLock<HelperInfo> = OnceLock::new();
    H.get_or_init(|| {
        let Some(path) = builtin::helper_path() else { return HelperInfo { backend: None, devices: vec![] } };
        let run = |arg: &str| -> Option<String> {
            let mut cmd = Command::new(&path);
            cmd.arg(arg).stdin(Stdio::null()).stderr(Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            let out = cmd.output().ok().filter(|o| o.status.success())?;
            Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
        };
        // "dossier-ai 0.1.1 (cuda)"
        let backend = run("--version").and_then(|v| v.rsplit_once('(').map(|(_, b)| b.trim_end_matches(')').to_string()));
        let devices = run("--devices").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
        HelperInfo { backend, devices }
    })
}

/// What the helper was built for (`cuda`, `vulkan`, `metal`, `cpu`), if there is a helper.
pub fn helper_backend() -> Option<&'static str> {
    helper_info().backend.as_deref()
}

/// Does the helper run models on a GPU? (A GPU build that found a GPU.)
pub fn helper_has_gpu() -> bool {
    helper_backend().is_some_and(|b| b != "cpu") && helper_info().devices.iter().any(|d| d.kind == "gpu" || d.kind == "integratedgpu")
}

pub fn info() -> SystemInfo {
    let h = helper_info();
    SystemInfo {
        ram_total: ram_total(),
        gpus: h
            .devices
            .iter()
            .filter(|d| d.kind == "gpu" || d.kind == "integratedgpu")
            .map(|d| Gpu { name: if d.description.is_empty() { d.name.clone() } else { d.description.clone() }, vram_total: d.memory_total, vram_free: d.memory_free, integrated: d.kind == "integratedgpu" })
            .collect(),
        helper_backend: h.backend.clone(),
    }
}

#[cfg(windows)]
fn ram_total() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    // SAFETY: `m` is a valid MEMORYSTATUSEX with its length set, as the call requires.
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() { m.ullTotalPhys } else { 0 }
}

#[cfg(target_os = "macos")]
fn ram_total() -> u64 {
    Command::new("sysctl").args(["-n", "hw.memsize"]).output().ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn ram_total() -> u64 {
    // "MemTotal:       65748216 kB"
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("MemTotal:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|kb| kb.parse::<u64>().ok()))
        .map_or(0, |kb| kb * 1024)
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_pc_has_memory() {
        // At least 1 GB on any machine that runs the tests.
        assert!(super::ram_total() > 1 << 30);
    }
}

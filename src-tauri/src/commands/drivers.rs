use std::process::Command;

use super::boot::BOOT_FUNCTIONS;
use serde::Serialize;

use super::software::start_pkexec_job;
use crate::utils::{is_valid_identifier, is_valid_pkg_name};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub(crate) vendor: String,
    pub(crate) model: String,
    gpu_type: String,
    recommended_driver: Option<String>,
    driver_status: String,
    installed_driver_version: Option<String>,
}

pub(crate) fn is_package_installed(package: &str) -> bool {
    Command::new("dpkg-query")
        .args(["-W", "-f=${Status}", package])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).contains("install ok installed"))
        .unwrap_or(false)
}

pub(crate) fn get_lspci_output() -> String {
    Command::new("lspci")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

fn detect_installed_nvidia_version() -> Option<String> {
    if let Ok(output) = Command::new("nvidia-smi")
        .args(["--query-gpu=driver_version", "--format=csv,noheader"])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(major) = text.trim().split('.').next() {
                if !major.is_empty() && major.chars().all(|c| c.is_ascii_digit()) {
                    return Some(major.to_string());
                }
            }
        }
    }

    if let Ok(output) = Command::new("dpkg").arg("-l").output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            if !line.starts_with("ii") {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 2 {
                continue;
            }
            if let Some(rest) = parts[1].strip_prefix("nvidia-driver-") {
                if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                    return Some(rest.to_string());
                }
            }
        }
    }

    None
}

// Marker substrings for GPUs of the Turing generation or newer — the only
// cards the 620 driver branch supports. Installing them on an older
// card leaves the machine with no working module, and since the NVIDIA
// package blacklists nouveau, with no graphics driver at all. Ported as-is
// from hardware_detector.py's NVIDIA_TURING_PLUS_MARKERS.
const NVIDIA_TURING_PLUS_MARKERS: &[&str] = &[
    "rtx",
    "gtx 16",
    "gtx16",
    "mx450",
    "mx 450",
    "mx550",
    "mx 550",
    "mx570",
    "mx 570",
    "t400",
    "t500",
    "t550",
    "t600",
    "t1000",
    "t1200",
    "t2000",
    "tesla t4",
];

// Mirrors Python's `\b` regex word boundary: a plain substring check would
// let a short marker like "ati" match inside an unrelated word like
// "Corporation", or "t550" match inside "gtx550" (a Fermi card, not Turing).
// Ported from hardware_detector.py, which hit exactly these two collisions.
pub(crate) fn contains_word_boundary(haystack: &str, needle: &str) -> bool {
    let is_word_char = |c: char| c.is_alphanumeric();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs_pos = start + pos;
        let before_ok = haystack[..abs_pos].chars().last().map_or(true, |c| !is_word_char(c));
        let after_idx = abs_pos + needle.len();
        let after_ok = haystack[after_idx..].chars().next().map_or(true, |c| !is_word_char(c));
        if before_ok && after_ok {
            return true;
        }
        start = abs_pos + 1;
        if start >= haystack.len() {
            break;
        }
    }
    false
}

pub(crate) fn is_nvidia_turing_or_newer(model: &str) -> bool {
    let model_lower = model.to_lowercase();
    // "gtx 16" is the start of a model number (GTX 1650, 1660 Ti): as a whole
    // word it never matched, and these Turing cards were sent to nouveau.
    ["gtx 16", "gtx16"].iter().any(|m| model_lower.contains(m))
        || NVIDIA_TURING_PLUS_MARKERS.iter().any(|marker| contains_word_boundary(&model_lower, marker))
}

fn extract_bracketed_model(line: &str) -> Option<String> {
    let start = line.rfind('[')?;
    let end = line[start..].find(']')? + start;
    Some(line[start + 1..end].trim().to_string())
}

// Fallback regex-free extraction for lspci lines with no bracketed marketing
// name (rare, but hardware_detector.py hits it and has a per-vendor fallback
// for each). Looks for the first occurrence of any of `patterns` and returns
// everything from that point to the next '(' or end of line.
fn extract_model_fallback(line: &str, patterns: &[&str]) -> Option<String> {
    let lower = line.to_lowercase();
    for pattern in patterns {
        if let Some(pos) = lower.find(pattern) {
            let rest = &line[pos..];
            let end = rest.find('(').unwrap_or(rest.len());
            let candidate = rest[..end].trim();
            // The UI prefixes the vendor itself ("{vendor} {model}"), so a
            // model that already starts with it rendered as "Intel Intel ...".
            let candidate = ["intel ", "amd ", "nvidia "]
                .iter()
                .find(|v| candidate.to_lowercase().starts_with(*v))
                .map(|v| candidate[v.len()..].trim())
                .unwrap_or(candidate);
            if !candidate.is_empty() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

// Ported from hardware_detector.py's _recommend_nvidia_driver: the same
// branch cutoffs, in the same order, for the same reasons documented there.
fn recommend_nvidia_driver(model: &str) -> String {
    let model_lower = model.to_lowercase();

    if is_nvidia_turing_or_newer(&model_lower) {
        return "nvidia-driver-620".to_string();
    }
    let pascal_maxwell = [
        "gtx 10", "gtx10", "gtx 1080", "gtx 1070", "gtx 1060", "gtx 1050", "gt 1030", "mx350",
        "mx 350", "mx330", "mx 330", "mx250", "mx 250", "mx150", "mx 150", "gtx 9", "gtx 980",
        "gtx 970", "gtx 960", "gtx 950", "gtx 8", "gtx 880", "gtx 870", "gtx 860", "gtx 850",
        "920m", "930m", "940m", "920mx", "930mx", "940mx", "910m", "820m", "840m", "960m",
        "970m", "980m",
    ];
    if pascal_maxwell.iter().any(|s| model_lower.contains(s)) {
        return "nvidia-driver-580".to_string();
    }
    let kepler = [
        "gtx 7", "gtx 780", "gtx 770", "gtx 760", "gtx 750", "gtx 6", "gtx 680", "gtx 670",
        "gtx 660", "gtx 650", "gt 710", "gt 720", "gt 730", "gt 740", "mx230", "mx 230",
        "mx130", "mx 130", "mx110", "mx 110", "650m", "750m",
    ];
    if kepler.iter().any(|s| model_lower.contains(s)) {
        return "nvidia-tesla-470-driver".to_string();
    }
    let fermi = [
        "gtx 580", "gtx 570", "gtx 560", "gtx 550", "gtx 480", "gtx 470", "gtx 460", "gtx 450",
        "gtx 555", "gtx 520", "gtx 510", "gt 640", "gt 630", "gt 620", "gt 610", "gt 545",
        "gt 530", "gt 520", "gt 440", "gt 430", "gts 450",
    ];
    if fermi.iter().any(|s| model_lower.contains(s)) {
        return "nvidia-legacy-390xx-driver".to_string();
    }
    let tesla_gen = [
        "geforce 8", "geforce 9", "geforce 2", "geforce 3", "8400", "8600", "8800", "9400",
        "9500", "9600", "9800", "gts ", "320m", "330m", "quadro fx", "quadro nvs", "nforce",
    ];
    if tesla_gen.iter().any(|s| model_lower.contains(s)) {
        return "nouveau".to_string();
    }
    let professional = ["quadro", "tesla", "a100", "a40", "a30", "a10", "rtx a"];
    if professional.iter().any(|s| model_lower.contains(s)) {
        return "nvidia-driver".to_string();
    }
    // Unrecognised card: never fall back to a proprietary branch here. The
    // Debian nvidia-driver package only covers Maxwell to Ada, so anything
    // older would get a module that cannot build while the package
    // blacklists nouveau, leaving the machine with no driver at all.
    "nouveau".to_string()
}

/// Returns ("installed" | "partial" | "missing", missing_packages). Ported
/// from hardware_detector.py's _packages_status.
fn packages_status(required: &[&str]) -> (&'static str, Vec<String>) {
    let missing: Vec<String> = required.iter().filter(|p| !is_package_installed(p)).map(|s| s.to_string()).collect();
    if missing.is_empty() {
        ("installed", missing)
    } else if missing.len() == required.len() {
        ("missing", missing)
    } else {
        ("partial", missing)
    }
}

#[tauri::command(async)]
pub fn detect_gpus() -> Vec<GpuInfo> {
    detect_gpus_from_lspci(&get_lspci_output())
}

// Split out so scan_hardware() (hardware_scan.rs) can reuse the lspci output
// it already fetched once, instead of detect_gpus() spawning its own
// redundant second `lspci` process on every hardware scan.
pub(crate) fn detect_gpus_from_lspci(lspci: &str) -> Vec<GpuInfo> {
    let mut gpus = Vec::new();
    let mut nvidia_installed_version: Option<String> = None;
    let mut nvidia_checked = false;

    for line in lspci.lines() {
        let lower = line.to_lowercase();
        if !["vga", "3d", "display"].iter().any(|k| lower.contains(k)) {
            continue;
        }

        // "virtio" alone, not "virtio gpu": QEMU/KVM's virtio-gpu reports as
        // "Red Hat, Inc. Virtio 1.0 GPU" in lspci — the version number in the
        // middle means "virtio gpu" as a contiguous phrase never matches.
        // Verified against a real Proxmox/QEMU VM.
        if ["vmware svga", "virtualbox graphics", "vbox graphics", "qxl paravirtual", "bochs vbe", "virtio", "red hat"]
            .iter()
            .any(|k| lower.contains(k))
        {
            let model = if lower.contains("vmware") {
                "VMware SVGA II"
            } else if lower.contains("virtualbox") || lower.contains("vbox") {
                "VirtualBox VGA"
            } else if lower.contains("virtio") {
                "VirtIO GPU"
            } else if lower.contains("qxl") || lower.contains("red hat") {
                "QXL (QEMU/KVM)"
            } else {
                "Virtual GPU"
            };
            gpus.push(GpuInfo {
                vendor: "Virtual".to_string(),
                model: model.to_string(),
                gpu_type: "Virtual".to_string(),
                recommended_driver: None,
                driver_status: "installed".to_string(),
                installed_driver_version: None,
            });
        } else if contains_word_boundary(&lower, "nvidia") {
            let model = extract_bracketed_model(line)
                .or_else(|| extract_model_fallback(line, &["geforce rtx", "geforce gtx", "geforce", "nvidia"]))
                .unwrap_or_else(|| "NVIDIA Unknown".to_string());
            let recommended = recommend_nvidia_driver(&model);
            if !nvidia_checked {
                nvidia_installed_version = detect_installed_nvidia_version();
                nvidia_checked = true;
            }
            let status = if recommended == "nouveau" {
                if is_package_installed("xserver-xorg-video-nouveau") { "installed" } else { "missing" }
            } else if let Some(ver) = recommended.strip_prefix("nvidia-driver-") {
                match &nvidia_installed_version {
                    Some(installed) if installed == ver => "installed",
                    Some(_) => "different_version",
                    None => "missing",
                }
            } else if is_package_installed(&recommended) {
                "installed"
            } else if nvidia_installed_version.is_some() {
                "different_version"
            } else {
                "missing"
            };
            gpus.push(GpuInfo {
                vendor: "NVIDIA".to_string(),
                model,
                gpu_type: "Dedicated".to_string(),
                recommended_driver: Some(recommended),
                driver_status: status.to_string(),
                installed_driver_version: nvidia_installed_version.clone(),
            });
        } else if contains_word_boundary(&lower, "amd") || contains_word_boundary(&lower, "ati") || contains_word_boundary(&lower, "radeon") {
            let model = extract_bracketed_model(line)
                .or_else(|| extract_model_fallback(line, &["radeon rx", "radeon r", "radeon", "amd"]))
                .unwrap_or_else(|| "AMD Unknown".to_string());
            let required = ["firmware-amd-graphics", "libgl1-mesa-dri", "libglx-mesa0", "mesa-vulkan-drivers", "xserver-xorg-video-all"];
            let (status, _missing) = packages_status(&required);
            gpus.push(GpuInfo {
                vendor: "AMD".to_string(),
                model,
                gpu_type: "Dedicated/Integrated".to_string(),
                recommended_driver: Some(required.join(" ")),
                driver_status: status.to_string(),
                installed_driver_version: None,
            });
        } else if contains_word_boundary(&lower, "intel") {
            let model = extract_bracketed_model(line)
                .or_else(|| extract_model_fallback(line, &["uhd graphics", "hd graphics", "iris xe", "iris", "intel"]))
                .unwrap_or_else(|| "Intel Unknown".to_string());
            let required = ["intel-media-va-driver", "mesa-vulkan-drivers"];
            let (status, _missing) = packages_status(&required);
            gpus.push(GpuInfo {
                vendor: "Intel".to_string(),
                model,
                gpu_type: "Integrated".to_string(),
                recommended_driver: Some(required.join(" ")),
                driver_status: status.to_string(),
                installed_driver_version: None,
            });
        }
    }

    gpus
}

// === NVIDIA DKMS compatibility patches for Soplos kernel 7.x ===
// Ported verbatim from drivers_tab.py (NV_MMAP_VMA_LOCK_PATCH / NV_STRING_H_PATCH /
// get_nvidia_dkms_patch_commands / LLVM_DKMS_TOOLCHAIN). Without these, DKMS
// fails to build the NVIDIA module against this kernel and, since the driver
// package blacklists nouveau, the machine boots with no graphics driver at all.

const NV_MMAP_VMA_LOCK_PATCH: &str = r#"--- a/nvidia/nv-mmap.c
+++ b/nvidia/nv-mmap.c
@@ -868,17 +868,24 @@

     nvl->safe_to_mmap = safe_to_mmap;
 }
+#ifndef VM_REFCNT_EXCLUDE_READERS_FLAG
+#define VM_REFCNT_EXCLUDE_READERS_FLAG VMA_LOCK_OFFSET
+#else
+#define NV_VMA_WRITE_LOCKED_ONE_ARG 1
+#endif
+
+

 #if !NV_CAN_CALL_VMA_START_WRITE
 static NvBool nv_vma_enter_locked(struct vm_area_struct *vma, NvBool detaching)
 {
-    NvU32 tgt_refcnt = VMA_LOCK_OFFSET;
+    NvU32 tgt_refcnt = VM_REFCNT_EXCLUDE_READERS_FLAG;
     NvBool interrupted = NV_FALSE;
     if (!detaching)
     {
         tgt_refcnt++;
     }
-    if (!refcount_add_not_zero(VMA_LOCK_OFFSET, &vma->vm_refcnt))
+    if (!refcount_add_not_zero(VM_REFCNT_EXCLUDE_READERS_FLAG, &vma->vm_refcnt))
     {
         return NV_FALSE;
     }
@@ -908,7 +915,7 @@
     if (interrupted)
     {
         // Clean up on error: release refcount and dep_map
-        refcount_sub_and_test(VMA_LOCK_OFFSET, &vma->vm_refcnt);
+        refcount_sub_and_test(VM_REFCNT_EXCLUDE_READERS_FLAG, &vma->vm_refcnt);
         rwsem_release(&vma->vmlock_dep_map, _RET_IP_);
         return NV_FALSE;
     }
@@ -924,7 +931,11 @@
 {
     NvU32 mm_lock_seq;
     NvBool locked;
+#ifdef NV_VMA_WRITE_LOCKED_ONE_ARG
+    if (__is_vma_write_locked(vma))
+#else
     if (__is_vma_write_locked(vma, &mm_lock_seq))
+#endif
         return;

     locked = nv_vma_enter_locked(vma, NV_FALSE);
@@ -933,7 +944,7 @@
     if (locked)
     {
         NvBool detached;
-        detached = refcount_sub_and_test(VMA_LOCK_OFFSET, &vma->vm_refcnt);
+        detached = refcount_sub_and_test(VM_REFCNT_EXCLUDE_READERS_FLAG, &vma->vm_refcnt);
         rwsem_release(&vma->vmlock_dep_map, _RET_IP_);
         WARN_ON_ONCE(detached);
     }
"#;

const NV_STRING_H_PATCH: &str = r#"--- a/nvidia/os-interface.c
+++ b/nvidia/os-interface.c
@@ -35,6 +35,7 @@
 #include <linux/mmzone.h>
 #include <linux/numa.h>
 #include <linux/cpuset.h>
 #include <linux/sys_soc.h>
+#include <linux/string.h>

 extern char *NVreg_TemporaryFilePath;
"#;

// Fixes dmem_cgroup_register_region() API change on Linux 7.3+:
// kernel commit e11640b9cea4 ("cgroup/dmem: Introduce struct dmem_cgroup_init
// for region initialization") changed the first argument from a bare u64 size
// to a const struct dmem_cgroup_init *. NVIDIA 610 (open) passes size
// directly, which GCC rejects with -Wint-conversion on kernel 7.3+.
const NV_DMEM_CGROUP_INIT_PATCH: &str = r#"--- a/nvidia/os-interface.c
+++ b/nvidia/os-interface.c
@@ -2818,6 +2818,15 @@
 void* NV_API_CALL os_dmem_cgroup_register_region(NvU64 size, const char *name)
 {
+#if LINUX_VERSION_CODE >= KERNEL_VERSION(7, 3, 0)
+    struct dmem_cgroup_init init = {
+        .size = size,
+        .ops  = NULL,
+        .reclaim_priv = NULL,
+    };
+    void *region = dmem_cgroup_register_region(&init, name);
+#else
     void *region = dmem_cgroup_register_region(size, name);
+#endif
     if (IS_ERR(region))
     {
         return NULL;
"#;

// NVIDIA 550 (Debian nvidia-kernel-dkms, 550.163.01) on kernels 7.2+: linux/of_gpio.h
// was removed in 7.1, strncpy() in 7.2, and struct drm_atomic_state became
// struct drm_atomic_commit in 7.2. The patch adds the of_gpio.h compat block that
// NVIDIA 610 already carries, replaces the five strncpy() calls, maps the renamed
// DRM names and forces five nvidia-drm configure-time probes. Same patch as
// nvidia-patches/patches/nvidia-550-kernel7.2-compat.patch.
const NV_550_KERNEL72_COMPAT_PATCH: &str = r#"--- a/common/inc/nv-linux.h
+++ b/common/inc/nv-linux.h
@@ -2038,7 +2038,71 @@
 #endif
 
 #if defined(NV_LINUX_OF_GPIO_H_PRESENT)
+#if __has_include(<linux/of_gpio.h>)
 #include <linux/of_gpio.h>
+#else
+#include <linux/gpio/driver.h>
+
+static inline int __to_hwgpio(const struct gpio_device *gdev,
+                              const struct of_phandle_args *gpiospec)
+{
+#if defined(CONFIG_OF_GPIO)
+    /*
+     * Use the chip's of_xlate callback to translate the DT GPIO
+     * specifier into a linear offset.  Tegra GPIO controllers encode
+     * port and pin in args[0] and of_xlate sums per-port pin counts
+     * to produce the real offset.
+     */
+    struct gpio_chip *chip = gpio_device_get_chip(gdev);
+
+    if (chip->of_xlate)
+        return chip->of_xlate(chip, gpiospec, NULL);
+#endif
+
+    return gpiospec->args[0];
+}
+
+/*
+ * of_get_named_gpio() was removed along with linux/of_gpio.h by commit
+ * 51aaf65bbd21 ("gpio: of: Remove <linux/of_gpio.h>"). Provide a compat
+ * implementation using the remaining public GPIO APIs.
+ */
+static inline int of_get_named_gpio(const struct device_node *np,
+                                    const char *propname, int index)
+{
+    struct of_phandle_args gpiospec;
+    struct gpio_device *gdev;
+    struct gpio_desc *desc;
+    int ret, hwgpio;
+
+    if (!np)
+        return -ENOENT;
+
+    ret =
+        of_parse_phandle_with_args_map(np, propname, "gpio", index, &gpiospec);
+    if (ret)
+        return ret;
+
+    gdev = gpio_device_find_by_fwnode(of_fwnode_handle(gpiospec.np));
+    of_node_put(gpiospec.np);
+    if (!gdev)
+        return -EPROBE_DEFER;
+
+    hwgpio = __to_hwgpio(gdev, &gpiospec);
+    if (hwgpio < 0) {
+        gpio_device_put(gdev);
+        return hwgpio;
+    }
+
+    desc = gpio_device_get_desc(gdev, hwgpio);
+    gpio_device_put(gdev);
+
+    if (IS_ERR(desc))
+        return PTR_ERR(desc);
+
+    return desc_to_gpio(desc);
+}
+#endif
 #endif
 
 #if defined(NV_LINUX_OF_DEVICE_H_PRESENT)
--- a/nvidia/os-interface.c
+++ b/nvidia/os-interface.c
@@ -750,8 +750,9 @@
 void NV_API_CALL os_get_current_process_name(char *buf, NvU32 len)
 {
     task_lock(current);
-    strncpy(buf, current->comm, len - 1);
-    buf[len - 1] = '\0';
+    if (strscpy(buf, current->comm, len) < 0) {
+        // strscpy() returns -E2BIG on truncation, which is acceptable here.
+    }
     task_unlock(current);
 }
 
--- a/nvidia/linux_nvswitch.c
+++ b/nvidia/linux_nvswitch.c
@@ -2026,7 +2026,7 @@
         return -NVL_ERR_GENERIC;
     }
 
-    strncpy(regkey_val, regkey_val_start, regkey_val_len);
+    memcpy(regkey_val, regkey_val_start, regkey_val_len);
     regkey_val[regkey_val_len] = '\0';
 
     if (nvswitch_os_strtouint(regkey_val, data) != 0)
@@ -2381,7 +2381,13 @@
     NvLength length
 )
 {
-    return strncpy(dest, src, length);
+    NvLength i;
+
+    for (i = 0; i < length && src[i] != '\0'; i++)
+        dest[i] = src[i];
+    for (; i < length; i++)
+        dest[i] = '\0';
+    return dest;
 }
 
 int
--- a/nvidia-modeset/nvidia-modeset-linux.c
+++ b/nvidia-modeset/nvidia-modeset-linux.c
@@ -351,7 +351,13 @@
 
 char* nvkms_strncpy(char *dest, const char *src, size_t n)
 {
-    return strncpy(dest, src, n);
+    size_t i;
+
+    for (i = 0; i < n && src[i] != '\0'; i++)
+        dest[i] = src[i];
+    for (; i < n; i++)
+        dest[i] = '\0';
+    return dest;
 }
 
 void nvkms_usleep(NvU64 usec)
--- a/nvidia-uvm/uvm_pmm_gpu.c
+++ b/nvidia-uvm/uvm_pmm_gpu.c
@@ -3038,7 +3038,7 @@
             size_t size;
             size_t align;
             if (level == 0) {
-                strncpy(chunk_split_cache[level].name, "uvm_gpu_chunk_t", sizeof(chunk_split_cache[level].name) - 1);
+                strscpy(chunk_split_cache[level].name, "uvm_gpu_chunk_t", sizeof(chunk_split_cache[level].name));
                 size = sizeof(uvm_gpu_chunk_t);
                 align = __alignof__(uvm_gpu_chunk_t);
             } else {
--- a/nvidia-drm/nvidia-drm-conftest.h
+++ b/nvidia-drm/nvidia-drm-conftest.h
@@ -215,4 +215,41 @@
 
 #endif /* defined(NV_BSD) */
 
+/*
+ * Linux 7.2 renamed struct drm_atomic_state to struct drm_atomic_commit and
+ * the helpers that operate on it. Map the old names onto the new ones.
+ */
+#include <linux/version.h>
+#if LINUX_VERSION_CODE >= KERNEL_VERSION(7, 2, 0)
+#define drm_atomic_state                        drm_atomic_commit
+#define drm_atomic_state_alloc                  drm_atomic_commit_alloc
+#define drm_atomic_state_get                    drm_atomic_commit_get
+#define drm_atomic_state_put                    drm_atomic_commit_put
+#define drm_atomic_state_free                   drm_atomic_commit_put
+#define drm_atomic_state_clear                  drm_atomic_commit_clear
+#define drm_atomic_state_default_clear          drm_atomic_commit_default_clear
+#define drm_atomic_state_default_release        drm_atomic_commit_default_release
+#define drm_atomic_state_init                   drm_atomic_commit_init
+
+/*
+ * The configure-time probes below look for struct drm_atomic_state, which no
+ * longer exists, so they report the pre-7.2 behavior. Force the 7.2 behavior.
+ */
+#if !defined(NV_DRM_PLANE_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG)
+#define NV_DRM_PLANE_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG
+#endif
+#if !defined(NV_DRM_CRTC_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG)
+#define NV_DRM_CRTC_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG
+#endif
+#if !defined(NV_DRM_ATOMIC_STATE_REF_COUNTING_PRESENT)
+#define NV_DRM_ATOMIC_STATE_REF_COUNTING_PRESENT
+#endif
+#if !defined(NV_DRM_ATOMIC_HELPER_SWAP_STATE_HAS_STALL_ARG)
+#define NV_DRM_ATOMIC_HELPER_SWAP_STATE_HAS_STALL_ARG
+#endif
+#if !defined(NV_DRM_ATOMIC_HELPER_SWAP_STATE_RETURN_INT)
+#define NV_DRM_ATOMIC_HELPER_SWAP_STATE_RETURN_INT
+#endif
+#endif
+
 #endif /* defined(__NVIDIA_DRM_CONFTEST_H__) */
"#;

// NVIDIA 590 open modules (590.48.01, nvidia-open-590) on kernels 7.2+: the same
// of_gpio.h / strncpy() / DRM atomic commit fixes as the 550 patch above, plus the
// nvidia-uvm changes NVIDIA 610 already carries (dev_pagemap_ops page_free became
// folio_free, and zone_device_page_init() takes the pgmap and an order), backported
// through two conftest.sh probes. Applied from kernel-open/ after the VMA patch.
// Same patch as nvidia-patches/patches/nvidia-590-kernel7.2-compat.patch.
const NV_590_KERNEL72_COMPAT_PATCH: &str = r#"--- a/common/inc/nv-linux.h
+++ b/common/inc/nv-linux.h
@@ -1714,7 +1714,71 @@
 #include <linux/reset.h>
 #include <linux/dma-buf.h>
 #include <linux/gpio.h>
+#if __has_include(<linux/of_gpio.h>)
 #include <linux/of_gpio.h>
+#else
+#include <linux/gpio/driver.h>
+
+static inline int __to_hwgpio(const struct gpio_device *gdev,
+                              const struct of_phandle_args *gpiospec)
+{
+#if defined(CONFIG_OF_GPIO)
+    /*
+     * Use the chip's of_xlate callback to translate the DT GPIO
+     * specifier into a linear offset.  Tegra GPIO controllers encode
+     * port and pin in args[0] and of_xlate sums per-port pin counts
+     * to produce the real offset.
+     */
+    struct gpio_chip *chip = gpio_device_get_chip(gdev);
+
+    if (chip->of_xlate)
+        return chip->of_xlate(chip, gpiospec, NULL);
+#endif
+
+    return gpiospec->args[0];
+}
+
+/*
+ * of_get_named_gpio() was removed along with linux/of_gpio.h by commit
+ * 51aaf65bbd21 ("gpio: of: Remove <linux/of_gpio.h>"). Provide a compat
+ * implementation using the remaining public GPIO APIs.
+ */
+static inline int of_get_named_gpio(const struct device_node *np,
+                                    const char *propname, int index)
+{
+    struct of_phandle_args gpiospec;
+    struct gpio_device *gdev;
+    struct gpio_desc *desc;
+    int ret, hwgpio;
+
+    if (!np)
+        return -ENOENT;
+
+    ret =
+        of_parse_phandle_with_args_map(np, propname, "gpio", index, &gpiospec);
+    if (ret)
+        return ret;
+
+    gdev = gpio_device_find_by_fwnode(of_fwnode_handle(gpiospec.np));
+    of_node_put(gpiospec.np);
+    if (!gdev)
+        return -EPROBE_DEFER;
+
+    hwgpio = __to_hwgpio(gdev, &gpiospec);
+    if (hwgpio < 0) {
+        gpio_device_put(gdev);
+        return hwgpio;
+    }
+
+    desc = gpio_device_get_desc(gdev, hwgpio);
+    gpio_device_put(gdev);
+
+    if (IS_ERR(desc))
+        return PTR_ERR(desc);
+
+    return desc_to_gpio(desc);
+}
+#endif
 #include <linux/of_device.h>
 #include <linux/of_platform.h>
 
--- a/nvidia/os-interface.c
+++ b/nvidia/os-interface.c
@@ -759,8 +759,9 @@
 void NV_API_CALL os_get_current_process_name(char *buf, NvU32 len)
 {
     task_lock(current);
-    strncpy(buf, current->comm, len - 1);
-    buf[len - 1] = '\0';
+    if (strscpy(buf, current->comm, len) < 0) {
+        // strscpy() returns -E2BIG on truncation, which is acceptable here.
+    }
     task_unlock(current);
 }
 
--- a/nvidia/linux_nvswitch.c
+++ b/nvidia/linux_nvswitch.c
@@ -2059,7 +2059,7 @@
         return -NVL_ERR_GENERIC;
     }
 
-    strncpy(regkey_val, regkey_val_start, regkey_val_len);
+    memcpy(regkey_val, regkey_val_start, regkey_val_len);
     regkey_val[regkey_val_len] = '\0';
 
     if (nvswitch_os_strtouint(regkey_val, data) != 0)
@@ -2414,7 +2414,13 @@
     NvLength length
 )
 {
-    return strncpy(dest, src, length);
+    NvLength i;
+
+    for (i = 0; i < length && src[i] != '\0'; i++)
+        dest[i] = src[i];
+    for (; i < length; i++)
+        dest[i] = '\0';
+    return dest;
 }
 
 int
--- a/nvidia-modeset/nvidia-modeset-linux.c
+++ b/nvidia-modeset/nvidia-modeset-linux.c
@@ -647,7 +647,13 @@
 
 char* nvkms_strncpy(char *dest, const char *src, size_t n)
 {
-    return strncpy(dest, src, n);
+    size_t i;
+
+    for (i = 0; i < n && src[i] != '\0'; i++)
+        dest[i] = src[i];
+    for (; i < n; i++)
+        dest[i] = '\0';
+    return dest;
 }
 
 void nvkms_usleep(NvU64 usec)
--- a/nvidia-uvm/uvm_pmm_gpu.c
+++ b/nvidia-uvm/uvm_pmm_gpu.c
@@ -2786,7 +2786,7 @@
             size_t size;
             size_t align;
             if (level == 0) {
-                strncpy(chunk_split_cache[level].name, "uvm_gpu_chunk_t", sizeof(chunk_split_cache[level].name) - 1);
+                strscpy(chunk_split_cache[level].name, "uvm_gpu_chunk_t", sizeof(chunk_split_cache[level].name));
                 size = sizeof(uvm_gpu_chunk_t);
                 align = __alignof__(uvm_gpu_chunk_t);
             } else {
@@ -3058,9 +3058,20 @@
     UVM_ENTRY_RET(devmem_fault(vmf));
 }
 
+#if defined(NV_PAGEMAP_OPS_HAS_FOLIO_FREE)
+static void devmem_folio_free(struct folio *folio)
+{
+    devmem_page_free(&folio->page);
+}
+#endif
+
 static const struct dev_pagemap_ops uvm_pmm_devmem_ops =
 {
+#if defined(NV_PAGEMAP_OPS_HAS_FOLIO_FREE)
+    .folio_free = devmem_folio_free,
+#else
     .page_free = devmem_page_free,
+#endif
     .migrate_to_ram = devmem_fault_entry,
 };
 
@@ -3163,9 +3174,20 @@
     device_p2p_page_free(page);
 }
 
+#if defined(NV_PAGEMAP_OPS_HAS_FOLIO_FREE)
+static void device_coherent_folio_free(struct folio *folio)
+{
+    device_coherent_page_free(&folio->page);
+}
+#endif
+
 static const struct dev_pagemap_ops uvm_device_coherent_pgmap_ops =
 {
+#if defined(NV_PAGEMAP_OPS_HAS_FOLIO_FREE)
+    .folio_free = device_coherent_folio_free,
+#else
     .page_free = device_coherent_page_free,
+#endif
 };
 
 static NV_STATUS uvm_pmm_cdmm_init(uvm_parent_gpu_t *parent_gpu)
@@ -3300,9 +3322,20 @@
 // ARM
 #if defined(CONFIG_PCI_P2PDMA) && defined(NV_STRUCT_PAGE_HAS_ZONE_DEVICE_DATA) && !defined(NVCPU_AARCH64)
 
+#if defined(NV_PAGEMAP_OPS_HAS_FOLIO_FREE)
+static void device_p2p_folio_free(struct folio *folio)
+{
+    device_p2p_page_free(&folio->page);
+}
+#endif
+
 static const struct dev_pagemap_ops uvm_device_p2p_pgmap_ops =
 {
+#if defined(NV_PAGEMAP_OPS_HAS_FOLIO_FREE)
+    .folio_free = device_p2p_folio_free,
+#else
     .page_free = device_p2p_page_free,
+#endif
 };
 
 void uvm_pmm_gpu_device_p2p_init(uvm_parent_gpu_t *parent_gpu)
--- a/nvidia-uvm/uvm_hmm.c
+++ b/nvidia-uvm/uvm_hmm.c
@@ -74,6 +74,19 @@
 #include "uvm_va_policy.h"
 #include "uvm_tools.h"
 
+//
+// Pass 0 as the order, when actual large order support is added this
+// function will need to be revisited
+//
+static __always_inline void nv_zone_device_page_init(struct page *page)
+{
+#if defined(NV_ZONE_DEVICE_PAGE_INIT_HAS_PGMAP_AND_ORDER_ARGS)
+    zone_device_page_init(page, page_pgmap(page), 0);
+#else
+    zone_device_page_init(page);
+#endif
+}
+
 // The function nv_PageSwapCache() wraps the check for page swap cache flag in
 // order to support a wide variety of kernel versions.
 // The function PageSwapCache() is removed after 32f51ead3d77 ("mm: remove
@@ -2140,7 +2153,7 @@
 
         UVM_ASSERT(!page_count(dpage));
         UVM_ASSERT(!dpage->zone_device_data);
-        zone_device_page_init(dpage);
+        nv_zone_device_page_init(dpage);
         dpage->zone_device_data = gpu_chunk;
         atomic64_inc(&va_block->hmm.va_space->hmm.allocated_page_count);
     }
--- a/nvidia-uvm/nvidia-uvm.Kbuild
+++ b/nvidia-uvm/nvidia-uvm.Kbuild
@@ -68,6 +68,8 @@
 NV_CONFTEST_TYPE_COMPILE_TESTS += mmu_interval_notifier
 NV_CONFTEST_TYPE_COMPILE_TESTS += sg_dma_page_iter
 NV_CONFTEST_TYPE_COMPILE_TESTS += struct_page_has_zone_device_data
+NV_CONFTEST_TYPE_COMPILE_TESTS += dev_pagemap_ops_has_folio_free
+NV_CONFTEST_TYPE_COMPILE_TESTS += zone_device_page_init_has_pgmap_and_order_args
 NV_CONFTEST_TYPE_COMPILE_TESTS += memory_device_coherent_present
 
 NV_CONFTEST_SYMBOL_COMPILE_TESTS += is_export_symbol_present_int_active_memcg
--- a/nvidia-drm/nvidia-drm-conftest.h
+++ b/nvidia-drm/nvidia-drm-conftest.h
@@ -207,4 +207,41 @@
 
 #endif /* defined(NV_BSD) */
 
+/*
+ * Linux 7.2 renamed struct drm_atomic_state to struct drm_atomic_commit and
+ * the helpers that operate on it. Map the old names onto the new ones.
+ */
+#include <linux/version.h>
+#if LINUX_VERSION_CODE >= KERNEL_VERSION(7, 2, 0)
+#define drm_atomic_state                        drm_atomic_commit
+#define drm_atomic_state_alloc                  drm_atomic_commit_alloc
+#define drm_atomic_state_get                    drm_atomic_commit_get
+#define drm_atomic_state_put                    drm_atomic_commit_put
+#define drm_atomic_state_free                   drm_atomic_commit_put
+#define drm_atomic_state_clear                  drm_atomic_commit_clear
+#define drm_atomic_state_default_clear          drm_atomic_commit_default_clear
+#define drm_atomic_state_default_release        drm_atomic_commit_default_release
+#define drm_atomic_state_init                   drm_atomic_commit_init
+
+/*
+ * The configure-time probes below look for struct drm_atomic_state, which no
+ * longer exists, so they report the pre-7.2 behavior. Force the 7.2 behavior.
+ */
+#if !defined(NV_DRM_PLANE_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG)
+#define NV_DRM_PLANE_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG
+#endif
+#if !defined(NV_DRM_CRTC_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG)
+#define NV_DRM_CRTC_ATOMIC_CHECK_HAS_ATOMIC_STATE_ARG
+#endif
+#if !defined(NV_DRM_ATOMIC_STATE_REF_COUNTING_PRESENT)
+#define NV_DRM_ATOMIC_STATE_REF_COUNTING_PRESENT
+#endif
+#if !defined(NV_DRM_ATOMIC_HELPER_SWAP_STATE_HAS_STALL_ARG)
+#define NV_DRM_ATOMIC_HELPER_SWAP_STATE_HAS_STALL_ARG
+#endif
+#if !defined(NV_DRM_ATOMIC_HELPER_SWAP_STATE_RETURN_INT)
+#define NV_DRM_ATOMIC_HELPER_SWAP_STATE_RETURN_INT
+#endif
+#endif
+
 #endif /* defined(__NVIDIA_DRM_CONFTEST_H__) */
--- a/conftest.sh
+++ b/conftest.sh
@@ -4747,6 +4747,56 @@
             compile_check_conftest "$CODE" "NV_DRM_APERTURE_REMOVE_CONFLICTING_FRAMEBUFFERS_HAS_NO_PRIMARY_ARG" "" "types"
         ;;
 
+        zone_device_page_init_has_pgmap_and_order_args)
+            #
+            # Determine if the zone_device_page_init() has two additional
+            # arguments
+            #
+            # This change was introduced by d245f9b4ab80
+            # ("mm/zone_device: support large zone device private folios")
+            #
+            # It was further amended in 9387a71ec62c
+            # (mm/zone_device: reinitialize large zone device private folios)
+            #
+            # both commits are in linux-next, expected in v6.19.
+            #
+            CODE="
+            #include <linux/memremap.h>
+
+            void init_page(void) {
+                struct page *page;
+                struct dev_pagemap *pgmap;
+
+                zone_device_page_init(page, pgmap, 0);
+            }"
+
+            compile_check_conftest "$CODE" "NV_ZONE_DEVICE_PAGE_INIT_HAS_PGMAP_AND_ORDER_ARGS" "" "types"
+        ;;
+
+        dev_pagemap_ops_has_folio_free)
+            #
+            # Determine if the zone device now uses a folio_free() as the callback
+            # function instead of page_free()
+            #
+            # This change was introduced by 3a5a06554566
+            # (mm/zone_device: rename page_free callback to folio_free)
+            #
+            # in linux-next, expected in v6.19.
+            #
+            CODE="
+            #include <linux/memremap.h>
+
+            void test_folio_free(struct folio *folio) {
+            }
+
+            void set_folio_free_ops(void) {
+                struct dev_pagemap_ops ops;
+                ops.folio_free = test_folio_free;
+            }"
+
+            compile_check_conftest "$CODE" "NV_PAGEMAP_OPS_HAS_FOLIO_FREE" "" "types"
+        ;;
+
         struct_page_has_zone_device_data)
             #
             # Determine if struct page has a 'zone_device_data' field.
"#;

const LLVM_DKMS_TOOLCHAIN: &str = r#"
if grep -q "CONFIG_CC_IS_CLANG=y" "/boot/config-$(uname -r)" 2>/dev/null; then
    echo "This kernel was built with LLVM/Clang: installing the toolchain DKMS needs..."
    apt install -y clang lld llvm
fi
"#;

// Linux 7.4 for the NVIDIA open modules 580, 590, 610 and 620.70.10, and for
// the 550 of Debian: the DRM atomic_create_state change (except 620.70.10),
// the drm_fbdev_helper.h include, the vma_is_hugetlb() conftest probe and the
// UVM changes. NVIDIA 620.85.02 already has all of them and needs no patch.
// They are the files of nvidia-patches/patches/nvidia-*-kernel7.4.patch.
const NV_550_CRTC_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-550-kernel7.4.patch");
const NV_550_FBDEV_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-550-fbdev-kernel7.4.patch");
const NV_580_CRTC_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-580-kernel7.4.patch");
const NV_580_FBDEV_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-580-fbdev-kernel7.4.patch");
const NV_580_UVM_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-580-uvm-kernel7.4.patch");
const NV_590_CRTC_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-590-kernel7.4.patch");
const NV_590_FBDEV_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-590-fbdev-kernel7.4.patch");
const NV_590_UVM_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-590-uvm-kernel7.4.patch");
const NV_610_CRTC_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-610-kernel7.4.patch");
const NV_610_FBDEV_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-610-fbdev-kernel7.4.patch");
const NV_610_UVM_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-610-uvm-kernel7.4.patch");
const NV_620_FBDEV_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-620-fbdev-kernel7.4.patch");
const NV_620_UVM_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-620-uvm-kernel7.4.patch");
const NV_VMA_IS_HUGETLB_KERNEL74_PATCH: &str = include_str!("../../resources/nvidia/nvidia-vma-is-hugetlb-kernel7.4.patch");

pub(crate) fn nvidia_dkms_patch_commands() -> String {
    let mmap_patch = NV_MMAP_VMA_LOCK_PATCH.replace('\'', "'\\''");
    let string_h_patch = NV_STRING_H_PATCH.replace('\'', "'\\''");
    let dmem_patch = NV_DMEM_CGROUP_INIT_PATCH.replace('\'', "'\\''");
    let compat550_patch = NV_550_KERNEL72_COMPAT_PATCH.replace('\'', "'\\''");
    let compat590_patch = NV_590_KERNEL72_COMPAT_PATCH.replace('\'', "'\\''");
    let crtc_550 = NV_550_CRTC_KERNEL74_PATCH.replace('\'', "'\\''");
    let fbdev_550 = NV_550_FBDEV_KERNEL74_PATCH.replace('\'', "'\\''");
    let crtc_580 = NV_580_CRTC_KERNEL74_PATCH.replace('\'', "'\\''");
    let fbdev_580 = NV_580_FBDEV_KERNEL74_PATCH.replace('\'', "'\\''");
    let uvm_580 = NV_580_UVM_KERNEL74_PATCH.replace('\'', "'\\''");
    let crtc_590 = NV_590_CRTC_KERNEL74_PATCH.replace('\'', "'\\''");
    let fbdev_590 = NV_590_FBDEV_KERNEL74_PATCH.replace('\'', "'\\''");
    let uvm_590 = NV_590_UVM_KERNEL74_PATCH.replace('\'', "'\\''");
    let crtc_610 = NV_610_CRTC_KERNEL74_PATCH.replace('\'', "'\\''");
    let fbdev_610 = NV_610_FBDEV_KERNEL74_PATCH.replace('\'', "'\\''");
    let uvm_610 = NV_610_UVM_KERNEL74_PATCH.replace('\'', "'\\''");
    let fbdev_620 = NV_620_FBDEV_KERNEL74_PATCH.replace('\'', "'\\''");
    let uvm_620 = NV_620_UVM_KERNEL74_PATCH.replace('\'', "'\\''");
    let vma_probe = NV_VMA_IS_HUGETLB_KERNEL74_PATCH.replace('\'', "'\\''");

    format!(
        "for NVIDIA_SRC in /usr/src/nvidia-*/; do \
  for NV_SUB in '' 'kernel-open/'; do \
    NV_ROOT=\"${{NVIDIA_SRC}}${{NV_SUB}}\"; \
    NV_MMAP=\"${{NV_ROOT}}nvidia/nv-mmap.c\"; \
    if [ -f \"$NV_MMAP\" ]; then \
      if grep -q 'VM_REFCNT_EXCLUDE_READERS_FLAG' \"$NV_MMAP\" 2>/dev/null; then \
        echo \"NVIDIA VMA patch already applied in ${{NV_ROOT}} - skipping.\"; \
      elif ! grep -q 'VMA_LOCK_OFFSET' \"$NV_MMAP\" 2>/dev/null; then \
        echo \"${{NV_ROOT}} does not use VMA_LOCK_OFFSET - patch not needed.\"; \
      else \
        echo \"Applying NVIDIA VMA lock patch to ${{NV_ROOT}}...\"; \
        printf '%s' '{mmap_patch}' | patch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
        echo \"NVIDIA VMA patch applied.\" || \
        echo \"Warning: NVIDIA VMA patch failed for ${{NV_ROOT}} - DKMS may fail.\"; \
      fi; \
    fi; \
    NV_OSIF=\"${{NV_ROOT}}nvidia/os-interface.c\"; \
    if [ -f \"$NV_OSIF\" ]; then \
      if grep -q '#include <linux/string.h>' \"$NV_OSIF\" 2>/dev/null; then \
        echo \"NVIDIA string.h patch already applied in ${{NV_ROOT}} - skipping.\"; \
      else \
        echo \"Applying NVIDIA string.h patch to ${{NV_ROOT}}...\"; \
        printf '%s' '{string_h_patch}' | patch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
        echo \"NVIDIA string.h patch applied.\" || \
        echo \"Warning: NVIDIA string.h patch failed for ${{NV_ROOT}} - DKMS may fail.\"; \
      fi; \
      if grep -q 'NV_USE_DMEM_CGROUP_API' \"$NV_OSIF\" 2>/dev/null; then \
        if grep -q 'dmem_cgroup_register_region(&init' \"$NV_OSIF\" 2>/dev/null; then \
          echo \"NVIDIA dmem cgroup init patch already applied in ${{NV_ROOT}} - skipping.\"; \
        elif grep -q 'dmem_cgroup_register_region(size' \"$NV_OSIF\" 2>/dev/null; then \
          echo \"Applying NVIDIA dmem cgroup init patch to ${{NV_ROOT}}...\"; \
          printf '%s' '{dmem_patch}' | patch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
          echo \"NVIDIA dmem cgroup init patch applied.\" || \
          echo \"Warning: NVIDIA dmem cgroup init patch failed for ${{NV_ROOT}} - DKMS may fail.\"; \
        fi; \
      fi; \
    fi; \
    NV_LINUXH=\"${{NV_ROOT}}common/inc/nv-linux.h\"; \
    if [ -f \"$NV_LINUXH\" ] && [ -f \"$NV_OSIF\" ] && \
       grep -q 'NV_LINUX_OF_GPIO_H_PRESENT' \"$NV_LINUXH\" 2>/dev/null && \
       grep -q '^#include <linux/of_gpio.h>' \"$NV_LINUXH\" 2>/dev/null && \
       ! grep -q '__has_include(<linux/of_gpio.h>)' \"$NV_LINUXH\" 2>/dev/null && \
       grep -q 'strncpy(buf, current->comm, len - 1)' \"$NV_OSIF\" 2>/dev/null; then \
      NV_P550='{compat550_patch}'; \
      if printf '%s' \"$NV_P550\" | patch --fuzz=5 -p1 -d \"$NV_ROOT\" --dry-run > /dev/null 2>&1; then \
        echo \"Applying NVIDIA 550 kernel 7.2+ compatibility patch to ${{NV_ROOT}}...\"; \
        printf '%s' \"$NV_P550\" | patch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
        echo \"NVIDIA 550 compatibility patch applied.\" || \
        echo \"Warning: NVIDIA 550 compatibility patch failed for ${{NV_ROOT}} - DKMS may fail.\"; \
      else \
        echo \"Warning: NVIDIA 550 compatibility patch does not apply cleanly to ${{NV_ROOT}} - DKMS may fail.\"; \
      fi; \
    fi; \
    NV_UVMHMM=\"${{NV_ROOT}}nvidia-uvm/uvm_hmm.c\"; \
    if [ -f \"$NV_LINUXH\" ] && [ -f \"$NV_OSIF\" ] && [ -f \"$NV_UVMHMM\" ] && \
       ! grep -q 'NV_LINUX_OF_GPIO_H_PRESENT' \"$NV_LINUXH\" 2>/dev/null && \
       grep -q '^#include <linux/of_gpio.h>' \"$NV_LINUXH\" 2>/dev/null && \
       ! grep -q '__has_include(<linux/of_gpio.h>)' \"$NV_LINUXH\" 2>/dev/null && \
       grep -q 'strncpy(buf, current->comm, len - 1)' \"$NV_OSIF\" 2>/dev/null; then \
      NV_P590='{compat590_patch}'; \
      if printf '%s' \"$NV_P590\" | patch --fuzz=5 -p1 -d \"$NV_ROOT\" --dry-run > /dev/null 2>&1; then \
        echo \"Applying NVIDIA 590 kernel 7.2+ compatibility patch to ${{NV_ROOT}}...\"; \
        printf '%s' \"$NV_P590\" | patch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
        echo \"NVIDIA 590 compatibility patch applied.\" || \
        echo \"Warning: NVIDIA 590 compatibility patch failed for ${{NV_ROOT}} - DKMS may fail.\"; \
      else \
        echo \"Warning: NVIDIA 590 compatibility patch does not apply cleanly to ${{NV_ROOT}} - DKMS may fail.\"; \
      fi; \
    fi; \
          NV_BRANCH=''; \
          case \"$NVIDIA_SRC\" in \
            *nvidia-550*|*nvidia-open-550*|*nvidia-kernel-550*) NV_BRANCH=550 ;; \
            *nvidia-580*|*nvidia-open-580*|*nvidia-kernel-580*) NV_BRANCH=580 ;; \
            *nvidia-590*|*nvidia-open-590*|*nvidia-kernel-590*) NV_BRANCH=590 ;; \
            *nvidia-610*|*nvidia-open-610*|*nvidia-kernel-610*) NV_BRANCH=610 ;; \
            *nvidia-620*|*nvidia-open-620*|*nvidia-kernel-620*) NV_BRANCH=620 ;; \
          esac; \
          NV_P74_CRTC=''; NV_P74_FBDEV=''; NV_P74_VMA=''; NV_P74_UVM=''; \
          case \"$NV_BRANCH\" in \
            550) NV_P74_CRTC='{crtc_550}'; NV_P74_FBDEV='{fbdev_550}' ;; \
            580) NV_P74_CRTC='{crtc_580}'; NV_P74_FBDEV='{fbdev_580}'; NV_P74_VMA='{vma_probe}'; NV_P74_UVM='{uvm_580}' ;; \
            590) NV_P74_CRTC='{crtc_590}'; NV_P74_FBDEV='{fbdev_590}'; NV_P74_VMA='{vma_probe}'; NV_P74_UVM='{uvm_590}' ;; \
            610) NV_P74_CRTC='{crtc_610}'; NV_P74_FBDEV='{fbdev_610}'; NV_P74_VMA='{vma_probe}'; NV_P74_UVM='{uvm_610}' ;; \
            620) NV_P74_FBDEV='{fbdev_620}'; NV_P74_VMA='{vma_probe}'; NV_P74_UVM='{uvm_620}' ;; \
          esac; \
          NV_CRTC=\"$NV_ROOT/nvidia-drm/nvidia-drm-crtc.c\"; \
          if [ -n \"$NV_P74_CRTC\" ] && [ -f \"$NV_CRTC\" ] && \
             grep -q 'drm_atomic_helper_plane_reset(plane)' \"$NV_CRTC\" 2>/dev/null && \
             ! grep -q 'NV_DRM_PLANE_FUNCS_HAS_ATOMIC_CREATE_STATE' \"$NV_CRTC\" 2>/dev/null; then \
            if printf '%s' \"$NV_P74_CRTC\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" --dry-run > /dev/null 2>&1; then \
              echo \"Applying NVIDIA Linux 7.4 DRM patch ($NV_BRANCH) to $NV_ROOT...\"; \
              printf '%s' \"$NV_P74_CRTC\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
              echo \"NVIDIA Linux 7.4 DRM patch applied.\" || \
              echo \"Warning: NVIDIA Linux 7.4 DRM patch failed for $NV_ROOT - DKMS may fail.\"; \
            else \
              echo \"Warning: NVIDIA Linux 7.4 DRM patch does not apply cleanly to $NV_ROOT - DKMS may fail.\"; \
            fi; \
          fi; \
          NV_FBDEV_DRV=\"$NV_ROOT/nvidia-drm/nvidia-drm-drv.c\"; \
          if [ -n \"$NV_P74_FBDEV\" ] && [ -f \"$NV_FBDEV_DRV\" ] && \
             grep -q 'drm/drm_fb_helper.h' \"$NV_FBDEV_DRV\" 2>/dev/null && \
             ! grep -q 'drm_fbdev_helper.h' \"$NV_FBDEV_DRV\" 2>/dev/null; then \
            if printf '%s' \"$NV_P74_FBDEV\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" --dry-run > /dev/null 2>&1; then \
              echo \"Applying NVIDIA Linux 7.4 fbdev patch ($NV_BRANCH) to $NV_ROOT...\"; \
              printf '%s' \"$NV_P74_FBDEV\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
              echo \"NVIDIA Linux 7.4 fbdev patch applied.\" || \
              echo \"Warning: NVIDIA Linux 7.4 fbdev patch failed for $NV_ROOT - DKMS may fail.\"; \
            else \
              echo \"Warning: NVIDIA Linux 7.4 fbdev patch does not apply cleanly to $NV_ROOT - DKMS may fail.\"; \
            fi; \
          fi; \
          NV_CONFTEST=\"$NV_ROOT/conftest.sh\"; \
          NV_UVMHMM=\"$NV_ROOT/nvidia-uvm/uvm_hmm.c\"; \
          if [ -n \"$NV_P74_VMA\" ] && [ -f \"$NV_CONFTEST\" ] && [ -f \"$NV_UVMHMM\" ] && \
             ! grep -q 'vma_is_hugetlb)' \"$NV_CONFTEST\" 2>/dev/null; then \
            if printf '%s' \"$NV_P74_VMA\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" --dry-run > /dev/null 2>&1; then \
              echo \"Applying NVIDIA Linux 7.4 vma_is_hugetlb conftest test ($NV_BRANCH) to $NV_ROOT...\"; \
              printf '%s' \"$NV_P74_VMA\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
              echo \"NVIDIA Linux 7.4 vma_is_hugetlb conftest test applied.\" || \
              echo \"Warning: NVIDIA Linux 7.4 vma_is_hugetlb conftest test failed for $NV_ROOT - DKMS may fail.\"; \
            else \
              echo \"Warning: NVIDIA Linux 7.4 vma_is_hugetlb conftest test does not apply cleanly to $NV_ROOT - DKMS may fail.\"; \
            fi; \
          fi; \
          if [ -n \"$NV_P74_UVM\" ] && [ -f \"$NV_UVMHMM\" ] && \
             grep -q 'is_vm_hugetlb_page' \"$NV_UVMHMM\" 2>/dev/null && \
             ! grep -q 'NV_VMA_IS_HUGETLB_PRESENT' \"$NV_UVMHMM\" 2>/dev/null; then \
            if printf '%s' \"$NV_P74_UVM\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" --dry-run > /dev/null 2>&1; then \
              echo \"Applying NVIDIA Linux 7.4 UVM patch ($NV_BRANCH) to $NV_ROOT...\"; \
              printf '%s' \"$NV_P74_UVM\" | patch -N --batch --fuzz=5 -p1 -d \"$NV_ROOT\" && \
              echo \"NVIDIA Linux 7.4 UVM patch applied.\" || \
              echo \"Warning: NVIDIA Linux 7.4 UVM patch failed for $NV_ROOT - DKMS may fail.\"; \
            else \
              echo \"Warning: NVIDIA Linux 7.4 UVM patch does not apply cleanly to $NV_ROOT - DKMS may fail.\"; \
            fi; \
          fi; \
  done; \
done"
    )
}

// Installs an NVIDIA driver package straight from the Debian repositories —
// used by the 550 branch and (after the user enables Sid) the legacy
// 470/390/340 branches. Ported from drivers_tab.py's _on_nvidia_repo_clicked.
#[tauri::command]
pub fn install_nvidia_repo(package: String) -> Result<u64, String> {
    if !is_valid_pkg_name(&package) {
        return Err(format!("Invalid package name: {package}"));
    }
    let patch = nvidia_dkms_patch_commands();
    let llvm = LLVM_DKMS_TOOLCHAIN;
    let boot = BOOT_FUNCTIONS;
    let script = format!(
        r#"set -e
{boot}
echo "Installing NVIDIA driver from repository..."
echo "Removing NVIDIA DKMS modules from all kernels..."
for entry in $(dkms status | grep -i nvidia | awk -F'[:,]' '{{print $1"/"$2}}' | tr -d ' '); do
    dkms remove --force "$entry" --all 2>/dev/null || true
done
for kver in $(ls /lib/modules/); do
    rm -f /lib/modules/$kver/updates/dkms/nvidia*.ko*
    depmod -a "$kver" 2>/dev/null || true
done
rm -rf /var/lib/dkms/nvidia*
echo "Removing existing NVIDIA packages to prevent conflicts..."
apt purge -y 'nvidia-driver*' 'nvidia-kernel*' 'libnvidia*' 'nvidia-modprobe' 'nvidia-settings' 'nvidia-smi' 'nvidia-opencl*' 'nvidia-cuda*' 'cuda-drivers*' 'xserver-xorg-video-nvidia*' 2>/dev/null || true
apt update
apt install -y dkms build-essential linux-headers-$(uname -r)
{llvm}
if [ ! -e "/lib/modules/$(uname -r)/build/Makefile" ]; then
    echo "Kernel build tree missing or broken, reinstalling headers..."
    apt install -y --reinstall linux-headers-$(uname -r) || true
fi
if [ ! -e "/lib/modules/$(uname -r)/build/Makefile" ]; then
    echo "ERROR: no usable kernel build tree for $(uname -r)."
    echo "DKMS cannot build the NVIDIA module, so the driver is NOT installed."
    exit 1
fi
apt install -y {package} nvidia-smi nvidia-settings nvidia-modprobe libglu1-mesa || echo "First attempt failed (the DKMS build runs before the patch); patching the sources and retrying..."
echo "Applying NVIDIA DKMS compatibility patch for Soplos 7.x kernels..."
{patch}
dpkg --configure -a
apt install -y {package} nvidia-smi nvidia-settings nvidia-modprobe libglu1-mesa
echo "Rebuilding NVIDIA DKMS modules..."
dkms autoinstall || true
if ! dkms status | grep -qi "nvidia.*installed"; then
    echo "WARNING: the NVIDIA DKMS module did not build. Run 'dkms autoinstall' manually before rebooting."
fi
if command -v dracut >/dev/null 2>&1; then
    mkdir -p /etc/dracut.conf.d
    echo 'omit_drivers+=" nouveau "' > /etc/dracut.conf.d/blacklist-nouveau.conf
    rm -f /etc/dracut.conf.d/nvidia.conf
fi
update-initramfs -u -k all
echo "Adding nvidia-drm.modeset=1 to the kernel command line..."
soplos_cmdline_add nvidia-drm.modeset=1
soplos_boot_update
echo "=== Installation completed ==="
echo "NVIDIA driver installed successfully. Restart the system to apply the changes."
"#
    );
    Ok(start_pkexec_job(script))
}

// Installs an NVIDIA driver from the official NVIDIA CUDA repository — used
// by the 580 and 620 branches, each pinned to the Debian release NVIDIA
// actually publishes packages for. Ported from
// drivers_tab.py's _on_nvidia_cuda_repo_clicked.
#[tauri::command]
pub fn install_nvidia_cuda(version: String) -> Result<u64, String> {
    if !matches!(version.as_str(), "580" | "620") {
        return Err(format!("Invalid version: {version}"));
    }
    let (repo_setup, install_driver, repo_cleanup): (String, String, String) = match version.as_str() {
        "580" => (
            r#"echo "deb [trusted=yes] https://developer.download.nvidia.com/compute/cuda/repos/debian12/x86_64/ /" \
    > /etc/apt/sources.list.d/cuda-debian12-x86_64.list
trap 'rm -f /etc/apt/sources.list.d/cuda-debian12-x86_64.list' EXIT"#
                .to_string(),
            "apt install -y nvidia-driver-pinning-580\napt install -y --allow-downgrades cuda-drivers-580".to_string(),
            "trap - EXIT\nrm -f /etc/apt/sources.list.d/cuda-debian12-x86_64.list\napt update -q".to_string(),
        ),
        _ => (
            r#"TEMP_DIR=$(mktemp -d)
wget -q -O "$TEMP_DIR/cuda-keyring.deb" \
    https://developer.download.nvidia.com/compute/cuda/repos/debian13/x86_64/cuda-keyring_1.1-1_all.deb
if [ ! -s "$TEMP_DIR/cuda-keyring.deb" ]; then
    echo "ERROR: Failed to download cuda-keyring."
    rm -rf "$TEMP_DIR"
    exit 1
fi
dpkg -i "$TEMP_DIR/cuda-keyring.deb"
rm -rf "$TEMP_DIR""#
                .to_string(),
            // NVIDIA's debian13 repository has no nvidia-open-NNN packages:
            // the branch is chosen with the pinning package, then the meta
            // package nvidia-open follows it.
            format!("apt install -y nvidia-driver-pinning-{version}\napt install -y nvidia-open"),
            "apt purge -y cuda-keyring\nrm -f /etc/apt/sources.list.d/cuda-debian13-x86_64.list\napt update -q".to_string(),
        ),
    };
    let distro = if version == "580" { "debian12" } else { "debian13" };
    let patch = nvidia_dkms_patch_commands();
    let llvm = LLVM_DKMS_TOOLCHAIN;

    let boot = BOOT_FUNCTIONS;
    let script = format!(
        r#"set -e
{boot}
echo "=== NVIDIA {version} Official CUDA Repository ({distro}) ==="
echo "[0/6] Removing NVIDIA DKMS modules from all kernels..."
for entry in $(dkms status | grep -i nvidia | awk -F'[:,]' '{{print $1"/"$2}}' | tr -d ' '); do
    dkms remove --force "$entry" --all 2>/dev/null || true
done
for kver in $(ls /lib/modules/); do
    rm -f /lib/modules/$kver/updates/dkms/nvidia*.ko*
    depmod -a "$kver" 2>/dev/null || true
done
rm -rf /var/lib/dkms/nvidia*
echo "[1/6] Removing existing NVIDIA/CUDA packages..."
rm -f /etc/dracut.conf.d/nvidia.conf
rm -f /etc/dracut.conf.d/blacklist-nouveau.conf
rm -f /etc/apt/apt.conf.d/99nvidia-sha1-exception
apt purge -y 'nvidia*' 'cuda*' 'libnvidia*' 2>/dev/null || true
apt -f install -y 2>/dev/null || true
echo "[2/6] Installing kernel headers and DKMS build dependencies..."
apt install -y dkms build-essential
apt install -y linux-headers-$(uname -r) || true
{llvm}
if [ ! -e "/lib/modules/$(uname -r)/build/Makefile" ]; then
    echo "Kernel build tree missing or broken, reinstalling headers..."
    apt install -y --reinstall linux-headers-$(uname -r) || true
fi
if [ ! -e "/lib/modules/$(uname -r)/build/Makefile" ]; then
    echo "ERROR: no usable kernel build tree for $(uname -r)."
    echo "DKMS cannot build the NVIDIA module, so the driver is NOT installed."
    exit 1
fi
echo "[3/6] Setting up NVIDIA CUDA repository ({distro})..."
{repo_setup}
echo "[4/6] Installing NVIDIA Driver {version}..."
apt update
{install_driver} || echo "First attempt failed (the DKMS build runs before the patch); patching the sources and retrying..."
echo "[+] Applying NVIDIA DKMS compatibility patch for Soplos 7.x kernels..."
{patch}
dpkg --configure -a
{install_driver}
{repo_cleanup}
echo "[+] Rebuilding NVIDIA DKMS modules..."
dkms autoinstall || true
if ! dkms status | grep -qi "nvidia.*installed"; then
    echo "WARNING: the NVIDIA DKMS module did not build. Run 'dkms autoinstall' manually before rebooting."
fi
echo "[5/6] Configuring dracut and regenerating initramfs..."
if command -v dracut >/dev/null 2>&1; then
    mkdir -p /etc/dracut.conf.d
    echo 'omit_drivers+=" nouveau "' > /etc/dracut.conf.d/blacklist-nouveau.conf
    rm -f /etc/dracut.conf.d/nvidia.conf
fi
update-initramfs -u -k all
echo "[+] Adding nvidia-drm.modeset=1 to the kernel command line..."
soplos_cmdline_add nvidia-drm.modeset=1
soplos_boot_update
echo "[6/6] Done."
echo "NVIDIA driver {version} installed. Restart to apply changes."
"#
    );
    Ok(start_pkexec_job(script))
}

// Fully removes NVIDIA/CUDA — shared by every "uninstall" driver button and
// by switching to nouveau. Ported from drivers_tab.py's
// _build_nvidia_uninstall_script.
#[tauri::command]
pub fn uninstall_nvidia() -> u64 {
    let script = BOOT_FUNCTIONS.to_string() + r#"echo "=== Removing all NVIDIA drivers ==="
echo "[0/7] Removing NVIDIA DKMS modules from all kernels..."
for entry in $(dkms status | grep -i nvidia | awk -F'[:,]' '{print $1"/"$2}' | tr -d ' '); do
    dkms remove --force "$entry" --all 2>/dev/null || true
done
for kver in $(ls /lib/modules/); do
    rm -f /lib/modules/$kver/updates/dkms/nvidia*.ko*
    rm -f /lib/modules/$kver/updates/dkms/nvidia-*.ko*
    depmod -a "$kver" 2>/dev/null || true
done
rm -rf /var/lib/dkms/nvidia*
echo "[1/7] Fixing any interrupted dpkg state..."
dpkg --configure -a 2>/dev/null || true
echo "[2/7] Removing NVIDIA and CUDA packages..."
NVIDIA_PKGS=$(dpkg -l | grep -iE '^[a-z]+[[:space:]]+(nvidia|libnvidia|cuda)' | awk '{print $2}' | tr '\n' ' ')
if [ -n "$NVIDIA_PKGS" ]; then
    apt purge -y $NVIDIA_PKGS 2>/dev/null || dpkg --purge --force-depends $NVIDIA_PKGS
else
    echo "No NVIDIA/CUDA packages found."
fi
echo "[3/7] Removing NVIDIA CUDA repository sources..."
rm -f /etc/apt/sources.list.d/cuda-*.list
rm -f /etc/apt/sources.list.d/nvidia*.list
rm -f /usr/share/keyrings/cuda-*.gpg
rm -f /usr/share/keyrings/nvidia*.gpg
apt update -q
echo "[4/7] Removing NVIDIA dracut configuration..."
rm -f /etc/dracut.conf.d/nvidia.conf
rm -f /etc/dracut.conf.d/blacklist-nouveau.conf
rm -f /etc/apt/apt.conf.d/99nvidia-sha1-exception
echo "[5/7] Regenerating initramfs..."
update-initramfs -u -k all || true
echo "[6/7] Removing nvidia-drm.modeset=1 from the kernel command line..."
soplos_cmdline_remove nvidia-drm.modeset=1
soplos_boot_update || true
echo "[7/7] Done. Restart the system before installing a new driver version."
"#;
    start_pkexec_job(script)
}

// === Wi-Fi repair ===
// Ported from drivers_tab.py's _detect_wifi_driver / _on_repair_wifi_clicked:
// three fallback strategies so the driver is found even when the interface
// is down or the module isn't loaded at all — the exact "no Wi-Fi after
// reboot" case this button exists to fix.

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiDriverInfo {
    iface: Option<String>,
    driver: Option<String>,
}

fn driver_link_target(iface: &str) -> Option<String> {
    let link = format!("/sys/class/net/{iface}/device/driver");
    std::fs::read_link(&link)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
}

#[tauri::command(async)]
pub fn detect_wifi_driver() -> WifiDriverInfo {
    // Strategy 1: sysfs wireless subdir + device/driver symlink.
    if let Ok(entries) = std::fs::read_dir("/sys/class/net") {
        for entry in entries.flatten() {
            let iface = entry.file_name().to_string_lossy().into_owned();
            if std::path::Path::new(&format!("/sys/class/net/{iface}/wireless")).exists() {
                if let Some(driver) = driver_link_target(&iface) {
                    return WifiDriverInfo { iface: Some(iface), driver: Some(driver) };
                }
            }
        }
    }

    // Strategy 2: `iw dev` — interface exists but may be down.
    if let Ok(output) = Command::new("iw").arg("dev").output() {
        let text = String::from_utf8_lossy(&output.stdout);
        for line in text.lines() {
            let line = line.trim();
            if let Some(iface) = line.strip_prefix("Interface ") {
                if let Some(driver) = driver_link_target(iface) {
                    return WifiDriverInfo { iface: Some(iface.to_string()), driver: Some(driver) };
                }
            }
        }
    }

    // Strategy 3: `lspci -k` — detects the module even when not loaded, the
    // critical fallback for the "no Wi-Fi after reboot" case.
    if let Ok(output) = Command::new("lspci").arg("-k").output() {
        let text = String::from_utf8_lossy(&output.stdout);
        let mut in_wifi = false;
        for line in text.lines() {
            let lower = line.to_lowercase();
            if ["network controller", "wireless", "wifi", "wi-fi"].iter().any(|k| lower.contains(k)) {
                in_wifi = true;
            } else if !line.is_empty() && !line.starts_with(' ') && !line.starts_with('\t') {
                in_wifi = false;
            }
            if in_wifi {
                if let Some(rest) = lower.split_once("kernel modules:") {
                    if let Some(driver) = rest.1.split(',').next() {
                        let driver = driver.trim();
                        if !driver.is_empty() {
                            return WifiDriverInfo { iface: None, driver: Some(driver.to_string()) };
                        }
                    }
                } else if let Some(rest) = lower.split_once("kernel driver in use:") {
                    let driver = rest.1.trim();
                    if !driver.is_empty() {
                        return WifiDriverInfo { iface: None, driver: Some(driver.to_string()) };
                    }
                }
            }
        }
    }

    WifiDriverInfo { iface: None, driver: None }
}

#[tauri::command]
pub fn repair_wifi(iface: Option<String>, driver: String) -> Result<u64, String> {
    if !is_valid_identifier(&driver) {
        return Err(format!("Invalid driver name: {driver}"));
    }
    let iface_value = iface.unwrap_or_default();
    if !iface_value.is_empty() && !is_valid_identifier(&iface_value) {
        return Err(format!("Invalid interface name: {iface_value}"));
    }
    let script = format!(
        r#"IFACE="{iface_value}"
if [ -n "$IFACE" ]; then
    ip link set "$IFACE" down 2>/dev/null || true
fi
modprobe -r {driver} 2>/dev/null || true
sleep 1
modprobe {driver}
systemctl restart NetworkManager
echo "Wi-Fi repair completed. Driver: {driver}"
"#
    );
    Ok(start_pkexec_job(script))
}

// === Intel oneAPI Base Toolkit ===
// Ported from drivers_tab.py's _on_oneapi_clicked.

#[tauri::command(async)]
pub fn is_oneapi_installed() -> bool {
    std::path::Path::new("/opt/intel/oneapi/setvars.sh").exists()
}

#[tauri::command]
pub fn install_oneapi() -> u64 {
    let script = r#"set -e
echo "=== Intel oneAPI Base Toolkit Installation ==="
echo "[1/3] Setting up Intel oneAPI repository..."
mkdir -p /etc/apt/keyrings
curl -fsSL https://apt.repos.intel.com/intel-gpg-keys/GPG-PUB-KEY-INTEL-SW-PRODUCTS.PUB \
    | gpg --dearmor -o /etc/apt/keyrings/intel-oneapi.gpg
echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/intel-oneapi.gpg] https://apt.repos.intel.com/oneapi all main" \
    > /etc/apt/sources.list.d/intel-oneapi.list
cat > /etc/apt/preferences.d/intel-oneapi-pin-600 <<'PINEOF'
Package: *
Pin: release o=Intel Corporation
Pin-Priority: 600
PINEOF
echo "[2/3] Updating package lists..."
apt update
echo "[3/3] Installing Intel oneAPI Toolkit..."
apt install -y intel-oneapi-toolkit
echo "=== Installation completed successfully ==="
echo "Run 'source /opt/intel/oneapi/setvars.sh' to activate the environment."
"#
    .to_string();
    start_pkexec_job(script)
}

#[tauri::command]
pub fn uninstall_oneapi() -> u64 {
    let script = r#"set -e
echo "=== Removing Intel oneAPI Base Toolkit ==="
apt purge -y 'intel-basekit*' 'intel-oneapi-*' 2>/dev/null || true
rm -f /etc/apt/sources.list.d/intel-oneapi.list
rm -f /etc/apt/keyrings/intel-oneapi.gpg
rm -f /etc/apt/preferences.d/intel-oneapi-pin-600
apt update -q
echo "[+] Intel oneAPI removed successfully."
"#
    .to_string();
    start_pkexec_job(script)
}

// === CUDA 12 Toolkit (NVIDIA Extras) ===
// Ported from drivers_tab.py's _on_cuda12_clicked.

#[tauri::command(async)]
pub fn is_cuda12_installed() -> bool {
    std::path::Path::new("/usr/local/cuda/bin/nvcc").exists()
}

#[tauri::command]
pub fn install_cuda12() -> u64 {
    let script = r#"set -e
echo "=== CUDA 12 Toolkit Installation ==="
echo "[1/3] Setting up NVIDIA CUDA repository..."
echo "deb [trusted=yes] https://developer.download.nvidia.com/compute/cuda/repos/debian12/x86_64/ /" \
    > /etc/apt/sources.list.d/cuda-debian12-x86_64.list
echo "[2/3] Updating package lists..."
apt update
echo "[3/3] Installing CUDA 12 Toolkit..."
apt install -y cuda-toolkit-12
rm -f /etc/apt/sources.list.d/cuda-debian12-x86_64.list
apt update -q
echo "=== Installation completed successfully ==="
echo "CUDA 12 Toolkit installed. Run 'nvcc --version' to verify."
"#
    .to_string();
    start_pkexec_job(script)
}

#[tauri::command]
pub fn uninstall_cuda12() -> u64 {
    let script = r#"set -e
echo "=== Removing CUDA 12 Toolkit ==="
apt purge -y 'cuda-toolkit-12*' 'cuda-compiler-12*' 'cuda-libraries-12*' 'cuda-tools-12*' 'cuda-documentation-12*' 'cuda-nvml-dev-12*' 2>/dev/null || true
rm -f /etc/apt/sources.list.d/cuda-debian12-x86_64.list
apt update -q
echo "[+] CUDA 12 Toolkit removed successfully."
"#
    .to_string();
    start_pkexec_job(script)
}

// === AMD ROCm (OpenCL runtime / Full Suite) ===
// Ported from drivers_tab.py's _on_rocm_clicked. Installed status for both
// modes is checked via the generic is_apt_package_installed command, since
// rocm-opencl-runtime / rocm are real apt packages once the repo is added.

#[tauri::command]
pub fn install_rocm(mode: String) -> u64 {
    let (pkg, label) = if mode == "opencl" {
        ("rocm-opencl-runtime", "ROCm OpenCL")
    } else {
        ("rocm", "ROCm Full Suite")
    };
    let script = format!(
        r#"set -e
echo "=== AMD ROCm Installation ({label}) ==="
echo "[1/5] Removing any leftover ROCm repository..."
rm -f /etc/apt/sources.list.d/rocm.list
rm -f /etc/apt/keyrings/rocm.gpg
rm -f /etc/apt/preferences.d/rocm-pin-600

echo "[2/5] Setting up AMD ROCm repository..."
mkdir -p /etc/apt/keyrings
curl -fsSL https://repo.radeon.com/rocm/rocm.gpg.key | gpg --dearmor -o /etc/apt/keyrings/rocm.gpg
echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/rocm.gpg] https://repo.radeon.com/rocm/apt/latest noble main" \
    > /etc/apt/sources.list.d/rocm.list

cat > /etc/apt/preferences.d/rocm-pin-600 <<'PINEOF'
Package: *
Pin: release o=repo.radeon.com
Pin-Priority: 600
PINEOF

echo "[3/5] Updating package lists..."
apt update

echo "[4/5] Installing {label}..."
apt install -y {pkg}

echo "[5/5] Adding user to render and video groups..."
REAL_USER=$(getent passwd $PKEXEC_UID | cut -d: -f1)
usermod -aG render,video "$REAL_USER"

echo "=== Installation completed successfully ==="
echo "ROCm installed. Please restart your session to apply group membership."
"#,
        label = label,
        pkg = pkg
    );
    start_pkexec_job(script)
}

#[tauri::command]
pub fn uninstall_rocm() -> u64 {
    let script = r#"set -e
echo "=== Removing ROCm ==="
apt purge -y 'rocm*' 'hip*' 'hsa*' 'comgr*' 'rocblas*' 'rocsolver*' 2>/dev/null || true
rm -f /etc/apt/sources.list.d/rocm.list
rm -f /etc/apt/keyrings/rocm.gpg
rm -f /etc/apt/preferences.d/rocm-pin-600
apt update -q
echo "[+] ROCm removed successfully."
"#
    .to_string();
    start_pkexec_job(script)
}

// === VirtualBox Guest Additions ===
// Ported from drivers_tab.py's _on_vbox_clicked / _on_vbox_uninstall_clicked.
// Installed via the official .run installer (bundled as a Tauri resource),
// never as an apt package, so status and uninstall both work differently
// from every other driver here.

#[tauri::command(async)]
pub fn is_vbox_installed() -> bool {
    Command::new("systemctl")
        .args(["is-enabled", "vboxadd"])
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[tauri::command]
pub fn install_vbox_guest(app: tauri::AppHandle) -> Result<u64, String> {
    use tauri::Manager;
    let vbox_run = app
        .path()
        .resolve(
            "resources/vbox/VBoxLinuxAdditions.run",
            tauri::path::BaseDirectory::Resource,
        )
        .map_err(|e| e.to_string())?;
    let vbox_run = vbox_run.to_string_lossy().into_owned();
    let llvm = LLVM_DKMS_TOOLCHAIN;

    let script = format!(
        r#"set -e
echo "Installing VirtualBox Guest Additions..."
apt update
apt install -y build-essential dkms linux-headers-$(uname -r)
{llvm}
# Run installer (non-zero exit expected when not running inside VirtualBox)
"{vbox_run}" || true

echo "=== Installation completed ==="
echo "VirtualBox Guest Additions installed."
echo "IMPORTANT: Restart the system to apply the changes."
"#,
        llvm = llvm,
        vbox_run = vbox_run
    );
    Ok(start_pkexec_job(script))
}


#[tauri::command]
pub fn uninstall_vbox_guest() -> u64 {
    let script = r#"
UNINSTALLER=$(ls -d /opt/VBoxGuestAdditions-*/uninstall.sh 2>/dev/null | head -1)
if [ -n "$UNINSTALLER" ] && [ -x "$UNINSTALLER" ]; then
    echo "Running official VirtualBox Guest Additions uninstaller..."
    "$UNINSTALLER" || true
elif command -v rcvboxadd >/dev/null 2>&1; then
    echo "Running rcvboxadd cleanup..."
    rcvboxadd cleanup || true
else
    echo "No official VirtualBox Guest Additions uninstaller found on disk."
fi

apt purge -y virtualbox-guest-utils virtualbox-guest-x11 virtualbox-guest-dkms 2>/dev/null || true

echo "VirtualBox Guest Additions removal completed."
"#
    .to_string();
    start_pkexec_job(script)
}

// ── NVIDIA PRIME ─────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrimeStatus {
    /// Whether the nvidia-prime package is installed.
    pub installed: bool,
    /// Current active profile: "nvidia", "intel", "amd" or "on-demand".
    /// Empty string when nvidia-prime is not installed.
    pub active_profile: String,
}

#[tauri::command(async)]
pub fn get_prime_status() -> PrimeStatus {
    let installed = is_package_installed("nvidia-prime");
    if !installed {
        return PrimeStatus { installed: false, active_profile: String::new() };
    }
    let active_profile = Command::new("prime-select")
        .arg("query")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_lowercase())
        .unwrap_or_default();
    PrimeStatus { installed, active_profile }
}

/// Switches the active PRIME profile or configures hybrid graphics modes. `profile` must be one of:
/// "nvidia", "intel", "amd", "on-demand", "offload".
#[tauri::command]
pub fn set_prime_profile(profile: String) -> u64 {
    let mode = if profile == "on-demand" { "offload" } else { profile.as_str() };
    match mode {
        "offload" => {
            let script = r#"echo "=== Configuring PRIME Render Offload ==="
if command -v prime-select &>/dev/null; then
    prime-select on-demand 2>/dev/null || true
fi

rm -f /etc/X11/xorg.conf.d/10-nvidia-prime.conf
rm -f /etc/X11/xorg.conf
rm -f /etc/environment.d/10-nvidia-primary.conf
rm -f /etc/udev/rules.d/61-nvidia-prime.rules
rm -f /etc/udev/rules.d/61-gdm-nvidia.rules

cat > /usr/local/bin/prime-run << 'PRIMERUN'
#!/bin/bash
export __NV_PRIME_RENDER_OFFLOAD=1
export __NV_PRIME_RENDER_OFFLOAD_PROVIDER=NVIDIA-G0
export __GLX_VENDOR_LIBRARY_NAME=nvidia
export __VK_LAYER_NV_optimus=NVIDIA_only
export __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/10_nvidia.json
export GBM_BACKEND=nvidia-drm
exec "$@"
PRIMERUN
chmod +x /usr/local/bin/prime-run

mkdir -p /usr/share/applications
cat > /usr/share/applications/prime-run.desktop << 'DESKTOP'
[Desktop Entry]
Name=Run with NVIDIA GPU
Comment=Run application using the NVIDIA GPU
Exec=prime-run %f
Icon=nvidia
Terminal=false
Type=Application
NoDisplay=true
DESKTOP

echo "PRIME Render Offload configured."
echo "Use 'prime-run <command>' to execute apps with NVIDIA."
"#.to_string();
            start_pkexec_job(script)
        }
        "nvidia" => {
            let script = BOOT_FUNCTIONS.to_string() + r#"echo "=== Configuring NVIDIA as Primary GPU ==="
if command -v prime-select &>/dev/null; then
    prime-select nvidia 2>/dev/null || true
fi

echo "Adding nvidia-drm.modeset=1 to the kernel command line..."
soplos_cmdline_add nvidia-drm.modeset=1
soplos_boot_update || true

mkdir -p /etc/environment.d
cat > /etc/environment.d/10-nvidia-primary.conf << 'ENVCONF'
__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/10_nvidia.json
__GLX_VENDOR_LIBRARY_NAME=nvidia
ENVCONF

mkdir -p /etc/X11/xorg.conf.d
cat > /etc/X11/xorg.conf.d/10-nvidia-prime.conf << 'XORGCONF'
Section "OutputClass"
    Identifier "nvidia"
    MatchDriver "nvidia-drm"
    Driver "nvidia"
    Option "AllowEmptyInitialConfiguration"
    Option "PrimaryGPU" "yes"
    ModulePath "/usr/lib/x86_64-linux-gnu/nvidia/xorg"
EndSection
XORGCONF

echo "NVIDIA configured as Primary GPU."
echo "IMPORTANT: Restart the system to apply changes."
"#;
            start_pkexec_job(script)
        }
        "intel" | "amd" => {
            let script = format!(
                r#"echo "=== Configuring Integrated GPU Mode ({target}) ==="
if command -v prime-select &>/dev/null; then
    prime-select {target} 2>/dev/null || true
fi

rm -f /etc/X11/xorg.conf.d/10-nvidia-prime.conf
rm -f /etc/environment.d/10-nvidia-primary.conf

echo "Integrated GPU mode ({target}) configured."
echo "IMPORTANT: Restart the system to apply changes."
"#,
                target = mode
            );
            start_pkexec_job(script)
        }
        _ => 0,
    }
}

/// Installs the nvidia-prime package so prime-select becomes available.
#[tauri::command]
pub fn install_nvidia_prime() -> u64 {
    start_pkexec_job(
        "apt-get install -y nvidia-prime\necho \"nvidia-prime installed.\"".to_string(),
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NvidiaUpdateStatus {
    pub installed_version: String,
    pub latest_version: String,
    pub has_update: bool,
}

/// Semantic version comparison for NVIDIA version strings like "580.100.00".
/// Returns true if `a` is strictly greater than `b`.
fn nvidia_ver_gt(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect()
    };
    let av = parse(a);
    let bv = parse(b);
    let len = av.len().max(bv.len());
    for i in 0..len {
        let ai = av.get(i).copied().unwrap_or(0);
        let bi = bv.get(i).copied().unwrap_or(0);
        if ai != bi {
            return ai > bi;
        }
    }
    false
}

/// Checks online if a newer NVIDIA driver release exists.
/// Returns an error string on network/parse failure so the frontend can show a
/// proper message instead of silently showing nothing.
#[tauri::command]
pub async fn check_nvidia_update(branch: String) -> Result<NvidiaUpdateStatus, String> {
    // Detect installed version via nvidia-smi.
    let installed = Command::new("nvidia-smi")
        .arg("--query-gpu=driver_version")
        .arg("--format=csv,noheader")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    if installed.is_empty() {
        return Ok(NvidiaUpdateStatus {
            installed_version: String::new(),
            latest_version: String::new(),
            has_update: false,
        });
    }

    // Determine major version to select the right repo.
    let major = installed.split('.').next().unwrap_or("").to_string();
    let target_prefix = if branch.is_empty() { major.clone() } else { branch.clone() };

    // For 580 use debian12 repo; for 620 use debian13.
    let repo = if target_prefix == "580" {
        "debian12"
    } else {
        "debian13"
    };
    let url = format!(
        "https://developer.download.nvidia.com/compute/cuda/repos/{repo}/x86_64/Packages"
    );

    // Fetch in a blocking thread so the async Tauri runtime is not stalled.
    // The debian12 (580 branch) Packages index alone is ~8.8 MB, debian13
    // ~1.9 MB — a 3 MB cap silently failed every debian12 check: ureq's
    // limit() doesn't truncate, it returns Err(BodyExceedsLimit) once the
    // body exceeds it (confirmed in ureq's own test suite), which the
    // .ok() below turned into an empty body and a generic "network error"
    // that had nothing to do with actual connectivity. 16 MB leaves
    // headroom for the index to keep growing.
    let body = tauri::async_runtime::spawn_blocking(move || -> Option<String> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(20)))
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let mut response = agent.get(&url).call().ok()?;
        response
            .body_mut()
            .with_config()
            .limit(16 * 1024 * 1024)
            .read_to_string()
            .ok()
    })
    .await
    .ok()
    .flatten()
    .unwrap_or_default();

    if body.is_empty() {
        return Err("Network error: could not fetch NVIDIA package index".to_string());
    }

    let mut latest = installed.clone();
    for line in body.lines() {
        if line.starts_with("Version:") {
            let ver = line.trim_start_matches("Version:").trim();
            // Strip Debian package epoch/revision: "2:580.100.00-1" → "580.100.00"
            let ver = ver.split(':').last().unwrap_or(ver);
            let clean_ver = ver.split('-').next().unwrap_or(ver).trim();
            if clean_ver.starts_with(&target_prefix) && nvidia_ver_gt(clean_ver, &latest) {
                latest = clean_ver.to_string();
            }
        }
    }

    let has_update = latest != installed;
    Ok(NvidiaUpdateStatus {
        installed_version: installed,
        latest_version: latest,
        has_update,
    })
}




#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_patch_script_carries_the_linux_7_4_patches() {
        let script = nvidia_dkms_patch_commands();
        assert!(script.contains("NV_P74"), "the 7.4 steps are in the script");
        assert!(script.contains("NV_P74_CRTC") && script.contains("NV_P74_FBDEV") && script.contains("NV_P74_VMA") && script.contains("NV_P74_UVM"));
        assert!(script.contains("patch -N --batch --fuzz=5 -p1"), "7.4 patches use patch -N");
        assert!(script.contains("580) NV_P74_CRTC=") && script.contains("620) NV_P74_FBDEV="));
        assert!(!script.contains("for NV_P74 in"), "no fallback chain between branches");
        assert!(NV_550_CRTC_KERNEL74_PATCH.contains("nvidia-drm/nvidia-drm-crtc.c"));
        assert!(NV_550_CRTC_KERNEL74_PATCH.contains("NV_DRM_PLANE_FUNCS_HAS_ATOMIC_CREATE_STATE"));
        assert!(!NV_550_CRTC_KERNEL74_PATCH.contains("uvm_hmm.c"));
        assert!(NV_550_FBDEV_KERNEL74_PATCH.contains("drm_fbdev_helper.h") && !NV_550_FBDEV_KERNEL74_PATCH.contains("uvm_hmm.c"));
        for patch in [
            NV_580_CRTC_KERNEL74_PATCH,
            NV_590_CRTC_KERNEL74_PATCH,
            NV_610_CRTC_KERNEL74_PATCH,
        ] {
            assert!(patch.contains("NV_DRM_PLANE_FUNCS_HAS_ATOMIC_CREATE_STATE"));
            assert!(!patch.contains("uvm_hmm.c"));
            assert!(!patch.contains("drm_fbdev_helper.h"));
        }
        for patch in [
            NV_580_FBDEV_KERNEL74_PATCH,
            NV_590_FBDEV_KERNEL74_PATCH,
            NV_610_FBDEV_KERNEL74_PATCH,
            NV_620_FBDEV_KERNEL74_PATCH,
        ] {
            assert!(patch.contains("drm/clients/drm_fbdev_helper.h"));
            assert!(!patch.contains("nv_vma_is_hugetlb"));
        }
        assert!(NV_620_FBDEV_KERNEL74_PATCH.contains("header-presence-tests.mk"));
        assert!(NV_620_FBDEV_KERNEL74_PATCH.contains("NV_DRM_CLIENTS_DRM_FBDEV_HELPER_H_PRESENT"));
        for patch in [
            NV_580_UVM_KERNEL74_PATCH,
            NV_590_UVM_KERNEL74_PATCH,
            NV_610_UVM_KERNEL74_PATCH,
            NV_620_UVM_KERNEL74_PATCH,
        ] {
            assert!(patch.contains("nv_vma_is_hugetlb"));
            assert!(patch.contains("NV_VMA_IS_HUGETLB_PRESENT"));
            assert!(patch.contains("VM_SPECIAL"));
        }
        assert!(NV_VMA_IS_HUGETLB_KERNEL74_PATCH.contains("vma_is_hugetlb)"));
    }

    #[test]
    fn gtx16_cards_get_the_620_branch() {
        assert_eq!(recommend_nvidia_driver("GeForce GTX 1650"), "nvidia-driver-620");
        assert_eq!(recommend_nvidia_driver("TU116 [GeForce GTX 1660 Ti]"), "nvidia-driver-620");
        assert_eq!(recommend_nvidia_driver("GeForce RTX 4070"), "nvidia-driver-620");
        assert_eq!(recommend_nvidia_driver("GeForce GTX 960M"), "nvidia-driver-580");
    }
}

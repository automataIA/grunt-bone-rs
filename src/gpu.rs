//! Runtime GPU detection for the GPU builds.
//!
//! `whisper-vulkan` (the official GPU build): dlopen the Vulkan loader and
//! enumerate physical devices, accepting only *discrete* GPUs — an integrated
//! GPU passes the "Vulkan works" test but is useless for large-v3-turbo
//! (bench e20: Radeon 610M iGPU, RTF 3.06), so it must fall back to the CPU
//! engine instead.
//!
//! `whisper-gpu` (CUDA, kept for experiments): dlopen the NVIDIA driver
//! library and ask it for a device count. The CUDA binary links
//! libcudart/libcublas, so if it started at all the CUDA runtime is present;
//! this answers the remaining question of whether a usable device exists.

use tracing::info;

/// True if a GPU suitable for the whisper engine is available.
pub fn gpu_available() -> bool {
    #[cfg(feature = "whisper-vulkan")]
    {
        vulkan_discrete_gpu_available()
    }
    #[cfg(all(feature = "whisper-gpu", not(feature = "whisper-vulkan")))]
    {
        cuda_available()
    }
}

// ---------------------------------------------------------------------------
// Vulkan
// ---------------------------------------------------------------------------

#[cfg(feature = "whisper-vulkan")]
mod vulkan {
    use std::ffi::{CStr, c_char, c_void};

    use tracing::info;

    #[cfg(windows)]
    const LOADER_LIB: &str = "vulkan-1.dll";
    #[cfg(not(windows))]
    const LOADER_LIB: &str = "libvulkan.so.1";

    const VK_SUCCESS: i32 = 0;
    const VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO: u32 = 1;
    /// `VkPhysicalDeviceType`: 2 = discrete GPU.
    const VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU: u32 = 2;

    #[repr(C)]
    struct VkInstanceCreateInfo {
        s_type: u32,
        p_next: *const c_void,
        flags: u32,
        p_application_info: *const c_void,
        enabled_layer_count: u32,
        pp_enabled_layer_names: *const *const c_char,
        enabled_extension_count: u32,
        pp_enabled_extension_names: *const *const c_char,
    }

    type VkInstance = *mut c_void;
    type VkPhysicalDevice = *mut c_void;

    /// `VkPhysicalDeviceProperties` field offsets (guaranteed by the Vulkan
    /// C ABI): u32 apiVersion, driverVersion, vendorID, deviceID, then
    /// deviceType at byte 16 and deviceName[256] at byte 20.
    const DEVICE_TYPE_OFFSET: usize = 16;
    const DEVICE_NAME_OFFSET: usize = 20;

    pub fn discrete_gpu_available() -> bool {
        // SAFETY: plain C FFI against the Vulkan loader with the documented
        // signatures; the library handle outlives every call, the instance is
        // destroyed before returning, and the properties buffer (u64-aligned,
        // 4 KiB) is larger than VkPhysicalDeviceProperties (~824 bytes).
        unsafe {
            let Ok(lib) = libloading::Library::new(LOADER_LIB) else {
                info!("no Vulkan loader ({LOADER_LIB}); using CPU");
                return false;
            };
            let Ok(create) = lib.get::<unsafe extern "C" fn(
                *const VkInstanceCreateInfo,
                *const c_void,
                *mut VkInstance,
            ) -> i32>(b"vkCreateInstance\0") else {
                return false;
            };
            let Ok(enumerate) = lib.get::<unsafe extern "C" fn(
                VkInstance,
                *mut u32,
                *mut VkPhysicalDevice,
            ) -> i32>(b"vkEnumeratePhysicalDevices\0") else {
                return false;
            };
            let Ok(get_props) = lib.get::<unsafe extern "C" fn(VkPhysicalDevice, *mut u8)>(
                b"vkGetPhysicalDeviceProperties\0",
            ) else {
                return false;
            };
            let Ok(destroy) =
                lib.get::<unsafe extern "C" fn(VkInstance, *const c_void)>(b"vkDestroyInstance\0")
            else {
                return false;
            };

            let create_info = VkInstanceCreateInfo {
                s_type: VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
                p_next: std::ptr::null(),
                flags: 0,
                p_application_info: std::ptr::null(),
                enabled_layer_count: 0,
                pp_enabled_layer_names: std::ptr::null(),
                enabled_extension_count: 0,
                pp_enabled_extension_names: std::ptr::null(),
            };
            let mut instance: VkInstance = std::ptr::null_mut();
            if create(&create_info, std::ptr::null(), &mut instance) != VK_SUCCESS {
                info!("vkCreateInstance failed; using CPU");
                return false;
            }

            let mut count = 0u32;
            let mut found_discrete = false;
            if enumerate(instance, &mut count, std::ptr::null_mut()) == VK_SUCCESS && count > 0 {
                let mut devices: Vec<VkPhysicalDevice> = vec![std::ptr::null_mut(); count as usize];
                if enumerate(instance, &mut count, devices.as_mut_ptr()) == VK_SUCCESS {
                    for &dev in &devices[..count as usize] {
                        let mut props = [0u64; 512]; // 4 KiB, u64-aligned
                        get_props(dev, props.as_mut_ptr().cast::<u8>());
                        let bytes = props.as_ptr().cast::<u8>();
                        let dev_type = u32::from_ne_bytes(
                            std::slice::from_raw_parts(bytes.add(DEVICE_TYPE_OFFSET), 4)
                                .try_into()
                                .unwrap(),
                        );
                        let name = CStr::from_ptr(bytes.add(DEVICE_NAME_OFFSET).cast::<c_char>())
                            .to_string_lossy()
                            .into_owned();
                        if dev_type == VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU {
                            info!(device = %name, "discrete Vulkan GPU found");
                            found_discrete = true;
                        } else {
                            info!(device = %name, "Vulkan device is not a discrete GPU; skipping");
                        }
                    }
                }
            }
            destroy(instance, std::ptr::null());
            if !found_discrete {
                info!("no discrete Vulkan GPU; using CPU");
            }
            found_discrete
        }
    }
}

#[cfg(feature = "whisper-vulkan")]
pub fn vulkan_discrete_gpu_available() -> bool {
    vulkan::discrete_gpu_available()
}

// ---------------------------------------------------------------------------
// CUDA (whisper-gpu experiments)
// ---------------------------------------------------------------------------

#[cfg(all(feature = "whisper-gpu", not(feature = "whisper-vulkan")))]
#[cfg(windows)]
const DRIVER_LIB: &str = "nvcuda.dll";
#[cfg(all(feature = "whisper-gpu", not(feature = "whisper-vulkan")))]
#[cfg(not(windows))]
const DRIVER_LIB: &str = "libcuda.so.1";

#[cfg(all(feature = "whisper-gpu", not(feature = "whisper-vulkan")))]
const CUDA_SUCCESS: i32 = 0;

/// True if the NVIDIA driver loads, initializes, and reports ≥1 CUDA device.
#[cfg(all(feature = "whisper-gpu", not(feature = "whisper-vulkan")))]
pub fn cuda_available() -> bool {
    // SAFETY: cuInit/cuDeviceGetCount are plain C calls with the documented
    // signatures; the library handle outlives both calls.
    unsafe {
        let Ok(lib) = libloading::Library::new(DRIVER_LIB) else {
            info!("no CUDA driver library ({DRIVER_LIB}); using CPU");
            return false;
        };
        let Ok(cu_init) = lib.get::<unsafe extern "C" fn(u32) -> i32>(b"cuInit\0") else {
            return false;
        };
        let Ok(device_count) =
            lib.get::<unsafe extern "C" fn(*mut i32) -> i32>(b"cuDeviceGetCount\0")
        else {
            return false;
        };
        if cu_init(0) != CUDA_SUCCESS {
            info!("cuInit failed; using CPU");
            return false;
        }
        let mut count = 0;
        if device_count(&mut count) != CUDA_SUCCESS || count < 1 {
            info!("no CUDA devices; using CPU");
            return false;
        }
        info!(devices = count, "CUDA available");
        true
    }
}

//! Registrazione del **Vulkan EP plugin** (progetto `onnx-vulkan-rs`) via la
//! Plugin EP API raw di ONNX Runtime (`RegisterExecutionProviderLibrary` +
//! `SessionOptionsAppendExecutionProvider_V2`).
//!
//! Usato **solo** per la sessione encoder di Parakeet, quando l'accelerator ORT
//! è [`OrtAccelerator::Vulkan`]. Il plugin è un `cdylib` caricato a runtime
//! (`onnxruntime_ep_vulkan.dll` / `libonnxruntime_ep_vulkan.so`): niente link a
//! compile-time. Il resto del grafo (preprocessor, decoder) resta su CPU EP.
//!
//! Replica la logica di `stt-app/src/plugin.rs` del progetto onnx-vulkan-rs,
//! adattata all'API `ort` 2.0.0-rc.12 (`Environment::current()`).

use std::ffi::{CStr, CString};
use std::path::PathBuf;
use std::sync::Mutex;

use ort::error::Error;
use ort::session::builder::SessionBuilder;
use ort::{sys, AsPointer};

const EP_NAME: &str = "VulkanEP";

fn err(msg: impl Into<String>) -> Error {
    Error::new(msg)
}

/// Percorso del dylib plugin: `VULKAN_EP_PATH`, altrimenti accanto all'eseguibile.
fn plugin_path() -> PathBuf {
    if let Some(p) = std::env::var_os("VULKAN_EP_PATH") {
        return PathBuf::from(p);
    }
    let lib = if cfg!(windows) {
        "onnxruntime_ep_vulkan.dll"
    } else {
        "libonnxruntime_ep_vulkan.so"
    };
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(lib)))
        .unwrap_or_else(|| PathBuf::from(lib))
}

fn env_ptr() -> Result<*mut sys::OrtEnv, Error> {
    let env = ort::environment::Environment::current()?;
    Ok(env.ptr().cast_mut())
}

fn check(status: sys::OrtStatusPtr, what: &str) -> Result<(), Error> {
    if status.0.is_null() {
        return Ok(());
    }
    let api = ort::api();
    let msg = unsafe { CStr::from_ptr((api.GetErrorMessage)(status.0)) }
        .to_string_lossy()
        .into_owned();
    unsafe { (api.ReleaseStatus)(status.0) };
    Err(err(format!("{what}: {msg}")))
}

/// Registra la libreria plugin nell'ambiente ORT (una sola volta per processo).
fn register_once() -> Result<(), Error> {
    static DONE: Mutex<bool> = Mutex::new(false);
    let mut done = DONE.lock().unwrap();
    if *done {
        return Ok(());
    }
    let path = plugin_path();
    if !path.exists() {
        return Err(err(format!(
            "plugin Vulkan EP non trovato: {} (metti la dll accanto all'exe o imposta VULKAN_EP_PATH)",
            path.display()
        )));
    }
    // Il compiling EP (intero encoder in un blocco) è il percorso veloce (~3×);
    // il default kernel-registry è solo alla pari col CPU. Lo attiviamo di
    // default per la build Parakeet-Vulkan, se non già impostato dall'utente.
    if std::env::var_os("VULKAN_EP_COMPILE").is_none() {
        std::env::set_var("VULKAN_EP_COMPILE", "1");
    }
    let api = ort::api();
    let name = CString::new(EP_NAME).map_err(|e| err(e.to_string()))?;
    let env = env_ptr()?;

    #[cfg(windows)]
    let status = {
        use std::os::windows::ffi::OsStrExt;
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        unsafe { (api.RegisterExecutionProviderLibrary)(env, name.as_ptr(), wide.as_ptr()) }
    };
    #[cfg(not(windows))]
    let status = {
        let c = CString::new(path.to_str().ok_or_else(|| err("path plugin non UTF-8"))?)
            .map_err(|e| err(e.to_string()))?;
        unsafe { (api.RegisterExecutionProviderLibrary)(env, name.as_ptr(), c.as_ptr()) }
    };
    check(status, "RegisterExecutionProviderLibrary")?;
    log::info!("Vulkan EP plugin registrato da {}", path.display());
    *done = true;
    Ok(())
}

/// Registra il plugin (se serve) e aggiunge il suo EP device alla sessione
/// `builder`. I nodi non rivendicati dall'EP ricadono sul CPU EP implicito.
pub fn setup_encoder(builder: &mut SessionBuilder) -> Result<(), Error> {
    register_once()?;
    let api = ort::api();
    let env = env_ptr()?;

    let mut devices: *const *const sys::OrtEpDevice = std::ptr::null();
    let mut num_devices: usize = 0;
    check(
        unsafe { (api.GetEpDevices)(env, &mut devices, &mut num_devices) },
        "GetEpDevices",
    )?;

    let all = unsafe { std::slice::from_raw_parts(devices, num_devices) };
    let ours: Vec<*const sys::OrtEpDevice> = all
        .iter()
        .copied()
        .filter(|&d| {
            let name = unsafe { CStr::from_ptr((api.EpDevice_EpName)(d)) };
            name.to_string_lossy() == EP_NAME
        })
        .collect();
    if ours.is_empty() {
        return Err(err(format!(
            "nessun EP device {EP_NAME} disponibile ({num_devices} device totali)"
        )));
    }
    let selected = &ours[..1]; // un device per sessione

    check(
        unsafe {
            (api.SessionOptionsAppendExecutionProvider_V2)(
                builder.ptr_mut(),
                env,
                selected.as_ptr(),
                selected.len(),
                std::ptr::null(),
                std::ptr::null(),
                0,
            )
        },
        "SessionOptionsAppendExecutionProvider_V2",
    )?;
    log::info!(
        "Vulkan EP aggiunto alla sessione encoder ({} device)",
        selected.len()
    );
    Ok(())
}

use crate::{DynEffect, EffectMeta};
use libloading::Library;
use openstomp_sdk::{Context, ABI_VERSION};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

type FnVersion = unsafe extern "C" fn() -> u32;
type FnDescribe = unsafe extern "C" fn(*mut u8, usize) -> usize;
type FnCreate = unsafe extern "C" fn(f32) -> *mut c_void;
type FnProcess = unsafe extern "C" fn(*mut c_void, *const Context, *mut f32, *mut f32, u32);
type FnDestroy = unsafe extern "C" fn(*mut c_void);
type FnAllocs = unsafe extern "C" fn() -> u64;
type FnPoisoned = unsafe extern "C" fn(*mut c_void) -> bool;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A firmware library loaded from disk.
pub struct Firmware {
    // Field order matters: `lib` must outlive the raw function pointers, and is dropped last
    // (see `Drop`).
    lib: Option<Library>,
    handle: *mut c_void,
    meta: EffectMeta,
    process: FnProcess,
    destroy: FnDestroy,
    allocs: Option<FnAllocs>,
    poisoned: Option<FnPoisoned>,
    temp: PathBuf,
    source: PathBuf,
}

// The handle is only ever used from one thread at a time (`&mut self`).
unsafe impl Send for Firmware {}

impl Firmware {
    pub fn load(path: &Path, sample_rate: f32) -> Result<Self, String> {
        // Copy first: on Windows a loaded DLL cannot be overwritten, which would block rebuilds.
        let dir = std::env::temp_dir().join("openstomp-firmware");
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("fw");
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or(crate::firmware_extension());
        let temp = dir.join(format!("{stem}-{}-{n}.{ext}", std::process::id()));
        std::fs::copy(path, &temp).map_err(|e| format!("cannot read {}: {e}", path.display()))?;

        let lib = unsafe { Library::new(&temp) }.map_err(|e| format!("cannot load {}: {e}", path.display()))?;
        let result = unsafe { Self::bind(lib, sample_rate, temp.clone(), path.to_path_buf()) };
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result
    }

    unsafe fn bind(lib: Library, sample_rate: f32, temp: PathBuf, source: PathBuf) -> Result<Self, String> {
        fn sym<T: Copy>(lib: &Library, name: &[u8]) -> Result<T, String> {
            unsafe {
                lib.get::<T>(name)
                    .map(|s| *s)
                    .map_err(|e| format!("missing symbol {}: {e} (did you call export_effect!?)", String::from_utf8_lossy(&name[..name.len() - 1])))
            }
        }
        let version: FnVersion = sym(&lib, b"openstomp_abi_version\0")?;
        let v = version();
        if v != ABI_VERSION {
            return Err(format!("firmware ABI version {v} does not match host ABI version {ABI_VERSION}; rebuild the firmware against the same SDK"));
        }
        let describe: FnDescribe = sym(&lib, b"openstomp_describe\0")?;
        let create: FnCreate = sym(&lib, b"openstomp_create\0")?;
        let process: FnProcess = sym(&lib, b"openstomp_process\0")?;
        let destroy: FnDestroy = sym(&lib, b"openstomp_destroy\0")?;
        let allocs: Option<FnAllocs> = sym(&lib, b"openstomp_rt_allocs\0").ok();
        let poisoned: Option<FnPoisoned> = sym(&lib, b"openstomp_poisoned\0").ok();

        let need = describe(std::ptr::null_mut(), 0);
        let mut buf = vec![0u8; need];
        describe(buf.as_mut_ptr(), buf.len());
        let meta: EffectMeta = serde_json::from_slice(&buf).map_err(|e| format!("bad firmware description: {e}"))?;

        let handle = create(sample_rate);
        if handle.is_null() {
            return Err("firmware panicked in Effect::new".into());
        }
        Ok(Firmware { lib: Some(lib), handle, meta, process, destroy, allocs, poisoned, temp, source })
    }

    /// The file this firmware was loaded from (not the temp copy).
    pub fn source(&self) -> &Path {
        &self.source
    }
}

impl DynEffect for Firmware {
    fn meta(&self) -> &EffectMeta {
        &self.meta
    }
    fn process(&mut self, ctx: &Context, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len()) as u32;
        unsafe { (self.process)(self.handle, ctx, left.as_mut_ptr(), right.as_mut_ptr(), n) }
    }
    fn rt_allocs(&self) -> u64 {
        self.allocs.map(|f| unsafe { f() }).unwrap_or(0)
    }
    fn poisoned(&self) -> bool {
        self.poisoned.map(|f| unsafe { f(self.handle) }).unwrap_or(false)
    }
}

impl Drop for Firmware {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.handle) };
        drop(self.lib.take());
        let _ = std::fs::remove_file(&self.temp);
    }
}

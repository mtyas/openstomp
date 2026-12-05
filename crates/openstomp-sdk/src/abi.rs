//! C ABI export for loadable firmware (host side, feature `std`).
//!
//! A firmware crate is built as a `cdylib`, calls [`export_effect!`](crate::export_effect) once,
//! and the emulator/plugin loads the resulting `.dll`/`.so`/`.dylib` and hot-reloads it when it
//! changes. Exported symbols (all `extern "C"`):
//!
//! | symbol | signature |
//! |---|---|
//! | `openstomp_abi_version` | `() -> u32` |
//! | `openstomp_describe` | `(buf: *mut u8, cap: usize) -> usize` (JSON, returns full length) |
//! | `openstomp_create` | `(sample_rate: f32) -> *mut c_void` (null on failure) |
//! | `openstomp_process` | `(h, ctx: *const Context, left: *mut f32, right: *mut f32, n: u32)` |
//! | `openstomp_destroy` | `(h)` |
//! | `openstomp_state_bytes` | `() -> usize` |
//! | `openstomp_rt_allocs` | `() -> u64` |
//! | `openstomp_poisoned` | `(h) -> bool` |

use crate::{Effect, EffectInfo};
use std::string::String;

/// Boxed effect plus a flag set if `process` ever panicked (it is then bypassed for good).
pub struct Slot<E: Effect> {
    pub fx: E,
    pub poisoned: bool,
}

fn esc(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out.push('"');
}

/// JSON description of an effect, as returned by `openstomp_describe`.
pub fn describe_json<E: Effect>() -> String {
    describe_info(&E::INFO, core::mem::size_of::<E>())
}

pub fn describe_info(i: &EffectInfo, state_bytes: usize) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    s.push('{');
    let fields: [(&str, &str); 5] = [
        ("id", i.id),
        ("name", i.name),
        ("author", i.author),
        ("version", i.version),
        ("description", i.description),
    ];
    for (k, v) in fields {
        esc(k, &mut s);
        s.push(':');
        esc(v, &mut s);
        s.push(',');
    }
    s.push_str("\"knobs\":[");
    for (n, k) in i.knobs.iter().enumerate() {
        if n > 0 {
            s.push(',');
        }
        esc(k, &mut s);
    }
    s.push_str("],\"expression\":");
    esc(i.expression, &mut s);
    s.push_str(",\"fsw2\":");
    esc(i.fsw2, &mut s);
    let _ = write!(s, ",\"state_bytes\":{},\"abi_version\":{}", state_bytes, crate::ABI_VERSION);
    s.push('}');
    s
}

/// Export an [`Effect`] as loadable firmware. Call once, at the crate root of a `cdylib`.
///
/// Also installs the real-time allocation checker as the global allocator. Use
/// `export_effect!(MyFx, no_rt_alloc_check)` if your crate needs its own allocator.
#[macro_export]
macro_rules! export_effect {
    ($ty:ty) => {
        #[global_allocator]
        static __OPENSTOMP_RT_ALLOC: $crate::rt::RtAlloc = $crate::rt::RtAlloc;
        $crate::export_effect!($ty, no_rt_alloc_check);
    };
    ($ty:ty, no_rt_alloc_check) => {
        #[no_mangle]
        pub extern "C" fn openstomp_abi_version() -> u32 {
            $crate::ABI_VERSION
        }

        /// # Safety
        /// `buf` must be null or valid for `cap` bytes.
        #[no_mangle]
        pub unsafe extern "C" fn openstomp_describe(buf: *mut u8, cap: usize) -> usize {
            let json = $crate::abi::describe_json::<$ty>();
            let bytes = json.as_bytes();
            if !buf.is_null() {
                let n = if bytes.len() < cap { bytes.len() } else { cap };
                ::core::ptr::copy_nonoverlapping(bytes.as_ptr(), buf, n);
            }
            bytes.len()
        }

        #[no_mangle]
        pub extern "C" fn openstomp_create(sample_rate: f32) -> *mut ::core::ffi::c_void {
            let made = ::std::panic::catch_unwind(|| {
                ::std::boxed::Box::new($crate::abi::Slot::<$ty> {
                    fx: <$ty as $crate::Effect>::new(sample_rate),
                    poisoned: false,
                })
            });
            match made {
                Ok(b) => ::std::boxed::Box::into_raw(b) as *mut ::core::ffi::c_void,
                Err(_) => ::core::ptr::null_mut(),
            }
        }

        /// # Safety
        /// `h` comes from `openstomp_create`; `ctx`, `left`, `right` are valid for the call and
        /// `left`/`right` hold `n` samples each.
        #[no_mangle]
        pub unsafe extern "C" fn openstomp_process(
            h: *mut ::core::ffi::c_void,
            ctx: *const $crate::Context,
            left: *mut f32,
            right: *mut f32,
            n: u32,
        ) {
            if h.is_null() || ctx.is_null() || left.is_null() || right.is_null() {
                return;
            }
            let slot = &mut *(h as *mut $crate::abi::Slot<$ty>);
            if slot.poisoned {
                return; // buffers still hold the dry signal: passthrough
            }
            let ctx = &*ctx;
            let l = ::core::slice::from_raw_parts_mut(left, n as usize);
            let r = ::core::slice::from_raw_parts_mut(right, n as usize);
            let _guard = $crate::rt::RtGuard::enter();
            let res = ::std::panic::catch_unwind(::std::panic::AssertUnwindSafe(|| {
                <$ty as $crate::Effect>::process(&mut slot.fx, ctx, l, r)
            }));
            if res.is_err() {
                slot.poisoned = true;
            }
        }

        /// # Safety
        /// `h` comes from `openstomp_create` and is not used afterwards.
        #[no_mangle]
        pub unsafe extern "C" fn openstomp_destroy(h: *mut ::core::ffi::c_void) {
            if !h.is_null() {
                drop(::std::boxed::Box::from_raw(h as *mut $crate::abi::Slot<$ty>));
            }
        }

        #[no_mangle]
        pub extern "C" fn openstomp_state_bytes() -> usize {
            ::core::mem::size_of::<$ty>()
        }

        #[no_mangle]
        pub extern "C" fn openstomp_rt_allocs() -> u64 {
            $crate::rt::rt_alloc_count()
        }

        /// # Safety
        /// `h` comes from `openstomp_create`.
        #[no_mangle]
        pub unsafe extern "C" fn openstomp_poisoned(h: *mut ::core::ffi::c_void) -> bool {
            if h.is_null() {
                return true;
            }
            (&*(h as *const $crate::abi::Slot<$ty>)).poisoned
        }
    };
}

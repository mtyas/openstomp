//! Real-time allocation checker (host side only).
//!
//! [`RtAlloc`] counts heap activity that happens while an [`RtGuard`] is alive on the same
//! thread. `export_effect!` installs it in loadable firmware and wraps every `process` call in
//! a guard, so `openstomp check` can prove that `process` never touches the heap.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread_local;

static RT_ALLOCS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static IN_RT: Cell<bool> = const { Cell::new(false) };
}

#[inline]
fn note() {
    let _ = IN_RT.try_with(|c| {
        if c.get() {
            RT_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
    });
}

/// Global allocator wrapper that counts allocations made inside an [`RtGuard`].
pub struct RtAlloc;

unsafe impl GlobalAlloc for RtAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note();
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        note();
        System.dealloc(ptr, layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note();
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note();
        System.realloc(ptr, layout, new_size)
    }
}

/// While alive, heap use on this thread is counted.
pub struct RtGuard(());

impl RtGuard {
    pub fn enter() -> Self {
        IN_RT.with(|c| c.set(true));
        RtGuard(())
    }
}

impl Drop for RtGuard {
    fn drop(&mut self) {
        IN_RT.with(|c| c.set(false));
    }
}

/// Total heap operations seen inside guards in this binary.
pub fn rt_alloc_count() -> u64 {
    RT_ALLOCS.load(Ordering::Relaxed)
}

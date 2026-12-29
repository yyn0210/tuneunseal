//! Minimal bump allocator for the standalone example guest.
//!
//! `wasi-libc`'s dlmalloc exports a one-argument C `free`, which conflicts
//! with the host ABI's two-argument `free(ptr, len)` export. Defining the
//! global allocator and C allocation entry points here keeps dlmalloc out of
//! the guest. The example performs one short call per fresh WASM instance, so
//! memory is never reused.

#![allow(invalid_runtime_symbol_definitions, suspicious_runtime_symbol_definitions)]

use core::alloc::{GlobalAlloc, Layout};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicUsize, Ordering};

const HEAP_BYTES: usize = 512 * 1024;
static mut HEAP: [u8; HEAP_BYTES] = [0; HEAP_BYTES];
static NEXT: AtomicUsize = AtomicUsize::new(0);

struct BumpAllocator;

unsafe impl GlobalAlloc for BumpAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let align = layout.align().max(8);
        if !align.is_power_of_two() {
            return null_mut();
        }
        let size = layout.size().max(1);
        let base = core::ptr::addr_of_mut!(HEAP) as usize;
        loop {
            let current = NEXT.load(Ordering::Relaxed);
            let start = match (base + current).checked_add(align - 1) {
                Some(value) => value & !(align - 1),
                None => return null_mut(),
            };
            let end = match start.checked_add(size) {
                Some(value) => value,
                None => return null_mut(),
            };
            if end > base + HEAP_BYTES {
                return null_mut();
            }
            if NEXT
                .compare_exchange_weak(
                    current,
                    end - base,
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                )
                .is_ok()
            {
                return start as *mut u8;
            }
        }
    }

    unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
}

#[global_allocator]
static GLOBAL: BumpAllocator = BumpAllocator;

pub fn alloc_bytes(size: usize) -> *mut u8 {
    if size == 0 {
        return null_mut();
    }
    match Layout::from_size_align(size, 8) {
        Ok(layout) => unsafe { GLOBAL.alloc(layout) },
        Err(_) => null_mut(),
    }
}

/// C `malloc`, defined so wasi-libc's dlmalloc is not linked.
#[no_mangle]
pub unsafe extern "C" fn malloc(size: usize) -> *mut u8 {
    alloc_bytes(size)
}

/// C `calloc`.
#[no_mangle]
pub unsafe extern "C" fn calloc(count: usize, size: usize) -> *mut u8 {
    match count.checked_mul(size) {
        Some(total) => alloc_bytes(total),
        None => null_mut(),
    }
}

/// C `realloc`; old blocks are intentionally leaked.
#[no_mangle]
pub unsafe extern "C" fn realloc(_ptr: *mut u8, size: usize) -> *mut u8 {
    alloc_bytes(size)
}

/// C `aligned_alloc`.
#[no_mangle]
pub unsafe extern "C" fn aligned_alloc(align: usize, size: usize) -> *mut u8 {
    match Layout::from_size_align(size.max(1), align) {
        Ok(layout) => GLOBAL.alloc(layout),
        Err(_) => null_mut(),
    }
}

/// Host ABI export `free(ptr, len)`. The bump allocator never reuses memory;
/// `len` is accepted for ABI compatibility and ignored.
#[no_mangle]
pub extern "C" fn free(_ptr: i32, _len: i32) {}

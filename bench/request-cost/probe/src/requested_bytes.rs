//! Requested sizes, not jemalloc's rounded sizes. Only the separate byte diagnostic installs the observer.
use std::cell::Cell;
use std::ffi::{CStr, OsString, c_int, c_void};
use std::fs::OpenOptions;
use std::mem::{size_of, size_of_val};
use std::os::fd::AsRawFd;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

thread_local! { static SERVING: Cell<bool> = const { Cell::new(false) }; }

// jemalloc 5.3.0 include/jemalloc/internal/hook.h. Never install these callbacks on another ABI.
#[repr(C)]
struct Hooks {
    alloc: unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, usize, *const usize),
    free: Option<unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, *const usize)>,
    expand: unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, usize, usize, usize, *const usize),
    extra: *mut c_void,
}

// The mapping stays live until process exit. No allocation, logging or syscall in the hook.
type Counters = [AtomicU64; 5];
unsafe fn record(extra: *mut c_void, size: Option<usize>) {
    let words = unsafe { &*extra.cast::<Counters>() };
    if let Some(size) = size {
        let i = if SERVING.get() { 0 } else { 2 };
        let calls = words[i].fetch_add(1, Relaxed);
        let bytes = words[i + 1].fetch_add(size as u64, Relaxed);
        if calls == u64::MAX || bytes.checked_add(size as u64).is_none() {
            words[4].store(1, Relaxed);
        }
    } else {
        words[4].store(1, Relaxed);
    }
}

unsafe extern "C" fn alloc(extra: *mut c_void, kind: c_int, _: *mut c_void, _: usize, args: *const usize) {
    // The raw argument slots hold the caller's sizes even when the result was rounded.
    unsafe {
        let size = match kind {
            0 | 6 => Some(*args),                   // malloc, mallocx
            1 => Some(*args.add(2)),                // posix_memalign
            2 | 4 | 7 | 8 => Some(*args.add(1)),    // aligned_alloc, memalign, realloc, rallocx
            3 => (*args).checked_mul(*args.add(1)), // calloc
            _ => None,
        };
        record(extra, size);
    }
}

unsafe extern "C" fn expand(extra: *mut c_void, kind: c_int, _: *mut c_void, _: usize, _: usize, _: usize, args: *const usize) {
    // In-place realloc/rallocx uses expand instead of alloc. Count the full new size once.
    unsafe { record(extra, matches!(kind, 0 | 1).then(|| *args.add(1))) }
}

pub fn start(path: OsString) {
    let Ok(ctl) = super::idle_memory::mallctl() else { return };
    let mut version: *const libc::c_char = null();
    let mut len = size_of_val(&version);
    // SAFETY: mallctl version returns a library-owned NUL-terminated string.
    unsafe {
        if ctl(c"version".as_ptr(), (&raw mut version).cast(), &raw mut len, null_mut(), 0) != 0
            || version.is_null()
            || !matches!(CStr::from_ptr(version).to_bytes(), b"5.3.0" | b"5.3.0-0-g54eaed1d8b56b1aa528be3bdd1877e59c56fa90c")
        {
            return;
        }
    }
    let Ok(file) = OpenOptions::new().create_new(true).read(true).write(true).open(path) else { return };
    let size = size_of::<Counters>();
    if file.set_len(size as u64).is_err() {
        return;
    }
    // SAFETY: a fresh zero-filled, page-aligned mapping of exactly the counters' size.
    unsafe {
        let extra = libc::mmap(null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, file.as_raw_fd(), 0);
        if extra == libc::MAP_FAILED {
            return;
        }
        SERVING.set(true);
        let mut hooks = Hooks { alloc, free: None, expand, extra };
        let mut handle: *mut c_void = null_mut();
        len = size_of_val(&handle);
        if ctl(
            c"experimental.hooks.install".as_ptr(),
            (&raw mut handle).cast(),
            &raw mut len,
            (&raw mut hooks).cast(),
            size_of::<Hooks>(),
        ) != 0
        {
            (&*extra.cast::<Counters>())[4].store(1, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_arguments_count_requested_sizes_including_moved_and_in_place_reallocs() {
        let mut counters: Counters = Default::default();
        let extra = (&raw mut counters).cast();
        SERVING.set(true);
        for (kind, args) in [
            (0, [17, 0, 0]),
            (1, [123, 64, 19]),
            (2, [64, 128, 0]),
            (3, [5, 13, 0]),
            (4, [64, 21, 0]),
            (6, [31, 3, 0]),
            (7, [333, 43, 0]),
            (8, [444, 53, 5]),
        ] {
            unsafe { alloc(extra, kind, null_mut(), 0, args.as_ptr()) };
        }
        SERVING.set(false);
        unsafe {
            expand(extra, 0, null_mut(), 32, 64, 1, [321, 51, 0, 0].as_ptr());
            expand(extra, 1, null_mut(), 64, 96, 1, [321, 77, 0, 0].as_ptr());
            alloc(extra, 3, null_mut(), 0, [usize::MAX, 2, 0].as_ptr());
        }
        assert_eq!(counters.map(AtomicU64::into_inner), [8, 377, 2, 128, 1]);
    }
}

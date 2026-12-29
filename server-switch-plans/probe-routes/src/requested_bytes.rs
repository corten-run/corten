//! Only the separate byte diagnostic installs the requested and usable size observer.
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
type Counters = [AtomicU64; 7];
type Sallocx = unsafe extern "C" fn(*const c_void, c_int) -> usize;

struct Observer {
    counters: *const Counters,
    sallocx: Sallocx,
}

unsafe fn record(observer: &Observer, size: Option<usize>, usable: usize) {
    let words = unsafe { &*observer.counters };
    if let Some(size) = size.filter(|&n| usable > 0 && usable >= n) {
        let i = if SERVING.get() { 0 } else { 3 };
        let calls = words[i].fetch_add(1, Relaxed);
        let bytes = words[i + 1].fetch_add(size as u64, Relaxed);
        let rounded = words[i + 2].fetch_add(usable as u64, Relaxed);
        if calls != u64::MAX && bytes.checked_add(size as u64).is_some() && rounded.checked_add(usable as u64).is_some() {
            return;
        }
    }
    words[6].store(1, Relaxed);
}

unsafe extern "C" fn alloc(extra: *mut c_void, kind: c_int, ptr: *mut c_void, raw: usize, args: *const usize) {
    // The raw argument slots hold the caller's sizes even when the result was rounded.
    unsafe {
        let size = match kind {
            0 | 6 => Some(*args),                   // malloc, mallocx
            1 => Some(*args.add(2)),                // posix_memalign
            2 | 4 | 7 | 8 => Some(*args.add(1)),    // aligned_alloc, memalign, realloc, rallocx
            3 => (*args).checked_mul(*args.add(1)), // calloc
            _ => None,
        };
        let observer = &*extra.cast::<Observer>();
        // posix_memalign returns an error code and leaves the output pointer unspecified on failure.
        let usable = if ptr.is_null() || (kind == 1 && raw != 0) || size.is_none() {
            0
        } else {
            (observer.sallocx)(ptr, 0)
        };
        record(observer, size, usable);
    }
}

unsafe extern "C" fn expand(extra: *mut c_void, kind: c_int, _: *mut c_void, _: usize, new_usable: usize, _: usize, args: *const usize) {
    // In-place realloc/rallocx uses expand instead of alloc. Count the full new size once.
    unsafe { record(&*extra.cast::<Observer>(), matches!(kind, 0 | 1).then(|| *args.add(1)), new_usable) }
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
    // Resolve once, outside the callbacks. jemalloc 5.3.0's sallocx reads a live allocation's size.
    let symbol = unsafe { libc::dlsym(libc::RTLD_DEFAULT, c"sallocx".as_ptr()) };
    if symbol.is_null() {
        return;
    }
    let Ok(file) = OpenOptions::new().create_new(true).read(true).write(true).open(path) else { return };
    let size = size_of::<Counters>();
    if file.set_len(size as u64).is_err() {
        return;
    }
    // SAFETY: a fresh zero-filled, page-aligned mapping of exactly the counters' size.
    unsafe {
        let mapping = libc::mmap(null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, file.as_raw_fd(), 0);
        if mapping == libc::MAP_FAILED {
            return;
        }
        let observer = Box::new(Observer { counters: mapping.cast(), sallocx: std::mem::transmute::<*mut c_void, Sallocx>(symbol) });
        let extra = Box::into_raw(observer).cast();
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
            (&*mapping.cast::<Counters>())[6].store(1, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn usable(ptr: *const c_void, _: c_int) -> usize {
        unsafe { *ptr.cast::<usize>() }
    }

    #[test]
    fn raw_arguments_count_requested_sizes_including_moved_and_in_place_reallocs() {
        let mut counters: Counters = Default::default();
        let mut observer = Observer { counters: &raw mut counters, sallocx: usable };
        let extra = (&raw mut observer).cast();
        let mut class = 128usize;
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
            unsafe { alloc(extra, kind, (&raw mut class).cast(), 0, args.as_ptr()) };
        }
        SERVING.set(false);
        unsafe {
            expand(extra, 0, null_mut(), 32, 64, 1, [321, 51, 0, 0].as_ptr());
            expand(extra, 1, null_mut(), 64, 96, 1, [321, 77, 0, 0].as_ptr());
            alloc(extra, 3, null_mut(), 0, [usize::MAX, 2, 0].as_ptr());
        }
        assert_eq!(counters.map(AtomicU64::into_inner), [8, 377, 1024, 2, 128, 160, 1]);
    }

    #[test]
    fn failed_or_impossible_allocations_invalidate_the_observation() {
        for (kind, raw, mut class) in [(0, 0, 8usize), (1, 12, 32), (0, 0, 0)] {
            let mut counters: Counters = Default::default();
            let mut observer = Observer { counters: &raw mut counters, sallocx: usable };
            let ptr = if class == 0 { null_mut() } else { (&raw mut class).cast() };
            unsafe { alloc((&raw mut observer).cast(), kind, ptr, raw, [17, 8, 17].as_ptr()) };
            assert_eq!(counters.map(AtomicU64::into_inner), [0, 0, 0, 0, 0, 0, 1]);
        }
    }
}

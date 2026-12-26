use crate::records::code_allocator::CodeAllocator;

impl CodeAllocator {
    pub fn align_to_page_size(size: usize) -> usize {
        #[cfg(target_os = "windows")]
        let page_size = 4096usize;

        #[cfg(not(target_os = "windows"))]
        let page_size = {
            use core::sync::atomic::{AtomicUsize, Ordering};
            static CACHED_PAGE_SIZE: AtomicUsize = AtomicUsize::new(0);
            let cached = CACHED_PAGE_SIZE.load(Ordering::Relaxed);
            if cached != 0 {
                cached
            } else {
                extern "C" {
                    fn getpagesize() -> core::ffi::c_int;
                }
                let raw = unsafe { getpagesize() };
                let detected = if raw > 0 && (raw as usize).is_power_of_two() {
                    raw as usize
                } else {
                    4096
                };
                CACHED_PAGE_SIZE.store(detected, Ordering::Relaxed);
                detected
            }
        };

        (size + page_size - 1) & !(page_size - 1)
    }
}

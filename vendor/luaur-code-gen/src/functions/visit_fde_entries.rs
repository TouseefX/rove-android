#[allow(non_snake_case)]
pub unsafe fn visit_fde_entries(
    pos: *mut core::ffi::c_char,
    cb: unsafe extern "C" fn(*const core::ffi::c_void),
) {
    // LLVM libunwind (Apple platforms, Android NDK r23+, and Linux toolchains
    // built against LLVM libunwind instead of libgcc_s) expects `__register_frame`
    // and `__deregister_frame` to be called once per individual FDE entry
    // (skipping the CIE where `part_id == 0`), whereas GNU libgcc_s registers
    // the whole `.eh_frame` block in a single call.
    //
    // Apple and Android always ship LLVM libunwind. On Linux we probe
    // `dlsym(RTLD_DEFAULT, "__unw_add_dynamic_fde")` once and cache the result
    // so both GNU libgcc_s and LLVM libunwind environments work seamlessly
    // without taking a hard undefined symbol dependency.
    #[cfg(any(target_vendor = "apple", target_os = "android"))]
    let per_fde = true;

    #[cfg(all(
        not(target_vendor = "apple"),
        not(target_os = "android"),
        target_os = "linux"
    ))]
    let per_fde = {
        use core::sync::atomic::{AtomicU8, Ordering};
        static MODE: AtomicU8 = AtomicU8::new(0);
        match MODE.load(Ordering::Relaxed) {
            1 => false,
            2 => true,
            _ => {
                extern "C" {
                    fn dlsym(
                        handle: *mut core::ffi::c_void,
                        symbol: *const core::ffi::c_char,
                    ) -> *mut core::ffi::c_void;
                }
                // RTLD_DEFAULT is NULL (0) on glibc/musl Linux.
                let sym = dlsym(core::ptr::null_mut(), c"__unw_add_dynamic_fde".as_ptr());
                let is_llvm = !sym.is_null();
                MODE.store(if is_llvm { 2 } else { 1 }, Ordering::Relaxed);
                is_llvm
            }
        }
    };

    #[cfg(not(any(target_vendor = "apple", target_os = "android", target_os = "linux")))]
    let per_fde = false;

    if !per_fde {
        cb(pos as *const core::ffi::c_void);
        return;
    }

    let mut current_pos = pos;
    loop {
        let mut part_length: u32 = 0;
        core::ptr::copy_nonoverlapping(
            current_pos as *const u8,
            &mut part_length as *mut u32 as *mut u8,
            core::mem::size_of::<u32>(),
        );

        if part_length == 0 {
            break;
        }

        let mut part_id: u32 = 0;
        core::ptr::copy_nonoverlapping(
            current_pos.add(4) as *const u8,
            &mut part_id as *mut u32 as *mut u8,
            core::mem::size_of::<u32>(),
        );

        if part_id != 0 {
            cb(current_pos as *const core::ffi::c_void);
        }

        current_pos = current_pos.add(part_length as usize + 4);
    }
}

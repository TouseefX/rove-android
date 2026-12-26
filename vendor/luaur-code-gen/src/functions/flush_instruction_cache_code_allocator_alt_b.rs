#[allow(non_snake_case)]
pub fn flush_instruction_cache_mut(mem: *mut u8, size: usize) {
    #[cfg(target_arch = "wasm32")]
    {
        // No-op for Emscripten/Wasm
    }
    #[cfg(all(not(target_arch = "wasm32"), target_vendor = "apple"))]
    {
        extern "C" {
            fn sys_icache_invalidate(start: *mut core::ffi::c_void, len: usize);
        }
        unsafe {
            sys_icache_invalidate(mem as *mut core::ffi::c_void, size);
        }
    }
    #[cfg(all(
        not(target_arch = "wasm32"),
        not(target_vendor = "apple"),
        any(target_arch = "x86", target_arch = "x86_64")
    ))]
    {
        // x86 / x86_64 keep the instruction and data caches coherent in hardware,
        // so no explicit flush is needed after writing code.
        let _ = (mem, size);
    }
    #[cfg(all(
        not(target_arch = "wasm32"),
        not(target_vendor = "apple"),
        target_arch = "aarch64"
    ))]
    {
        // Architectural ARMv8-A I-cache / D-cache maintenance performed inline
        // so Android NDK and Linux ARM64 never rely on an external
        // `__clear_cache` symbol (which may be missing or non-exported under
        // rustc/LLD + bionic/libcompiler_rt configurations).
        //
        // Follows the ARM Architecture Reference Manual (D1.7.1 / CTR_EL0):
        //   - DminLine = 4 << ((ctr_el0 >> 16) & 0xf)
        //   - IminLine = 4 << (ctr_el0 & 0xf)
        //   - IDC (bit 28) == 0 -> clean D-cache lines to PoU (`dc cvau`)
        //   - DIC (bit 29) == 0 -> invalidate I-cache lines to PoU (`ic ivau`)
        //   - finish with `dsb ish` + `isb`.
        if size == 0 {
            return;
        }
        unsafe {
            let ctr_el0: u64;
            core::arch::asm!(
                "mrs {ctr}, ctr_el0",
                ctr = out(reg) ctr_el0,
                options(nomem, nostack, preserves_flags),
            );

            let start = mem as usize;
            let end = start.saturating_add(size);

            // Clean data cache to Point of Unification unless IDC == 1.
            if (ctr_el0 & (1u64 << 28)) == 0 {
                let dline = 4usize << ((ctr_el0 >> 16) & 0xf);
                let mut addr = start & !(dline - 1);
                while addr < end {
                    core::arch::asm!(
                        "dc cvau, {addr}",
                        addr = in(reg) addr,
                        options(nostack, preserves_flags),
                    );
                    addr = addr.wrapping_add(dline);
                }
            }

            core::arch::asm!("dsb ish", options(nostack, preserves_flags));

            // Invalidate instruction cache to Point of Unification unless DIC == 1.
            if (ctr_el0 & (1u64 << 29)) == 0 {
                let iline = 4usize << (ctr_el0 & 0xf);
                let mut addr = start & !(iline - 1);
                while addr < end {
                    core::arch::asm!(
                        "ic ivau, {addr}",
                        addr = in(reg) addr,
                        options(nostack, preserves_flags),
                    );
                    addr = addr.wrapping_add(iline);
                }
            }

            core::arch::asm!("dsb ish", "isb", options(nostack, preserves_flags));
        }
    }
    #[cfg(all(
        not(target_arch = "wasm32"),
        not(target_vendor = "apple"),
        not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64"))
    ))]
    {
        extern "C" {
            fn __clear_cache(begin: *mut core::ffi::c_char, end: *mut core::ffi::c_char);
        }
        unsafe {
            __clear_cache(
                mem as *mut core::ffi::c_char,
                mem.add(size) as *mut core::ffi::c_char,
            );
        }
    }
}

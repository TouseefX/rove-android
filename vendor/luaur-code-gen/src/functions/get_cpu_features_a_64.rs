use crate::enums::features_a_64::FeaturesA64;

pub fn get_cpu_features_a_64() -> u32 {
    let mut result: u32 = 0;

    #[cfg(target_os = "macos")]
    {
        use core::mem;
        use core::ptr;

        extern "C" {
            fn sysctlbyname(
                name: *const core::ffi::c_char,
                oldp: *mut core::ffi::c_void,
                oldlenp: *mut usize,
                newp: *mut core::ffi::c_void,
                newlen: usize,
            ) -> core::ffi::c_int;
        }

        unsafe {
            let mut jscvt: core::ffi::c_int = 0;
            let mut jscvt_len = mem::size_of_val(&jscvt);
            if sysctlbyname(
                c"hw.optional.arm.FEAT_JSCVT".as_ptr(),
                &mut jscvt as *mut _ as *mut core::ffi::c_void,
                &mut jscvt_len,
                ptr::null_mut(),
                0,
            ) == 0
                && jscvt == 1
            {
                result |= FeaturesA64::Feature_JSCVT as u32;
            }

            let mut adv_simd: core::ffi::c_int = 0;
            let mut adv_simd_len = mem::size_of_val(&adv_simd);
            if sysctlbyname(
                c"hw.optional.arm.AdvSIMD".as_ptr(),
                &mut adv_simd as *mut _ as *mut core::ffi::c_void,
                &mut adv_simd_len,
                ptr::null_mut(),
                0,
            ) == 0
                && adv_simd == 1
            {
                result |= FeaturesA64::Feature_AdvSIMD as u32;
            }
        }
    }

    #[cfg(all(
        target_arch = "aarch64",
        any(target_os = "linux", target_os = "android")
    ))]
    {
        // Linux & Android (bionic API 18+) expose ARM64 hardware capabilities via
        // `getauxval(AT_HWCAP)`. Bit positions are part of the stable Linux
        // aarch64 uapi (`asm/hwcap.h`):
        //   AT_HWCAP    = 16
        //   HWCAP_ASIMD = 1 << 1
        //   HWCAP_JSCVT = 1 << 13
        extern "C" {
            fn getauxval(kind: core::ffi::c_ulong) -> core::ffi::c_ulong;
        }
        const AT_HWCAP: core::ffi::c_ulong = 16;
        const HWCAP_ASIMD: core::ffi::c_ulong = 1 << 1;
        const HWCAP_JSCVT: core::ffi::c_ulong = 1 << 13;

        let hwcap = unsafe { getauxval(AT_HWCAP) };
        if (hwcap & HWCAP_ASIMD) != 0 {
            result |= FeaturesA64::Feature_AdvSIMD as u32;
        }
        if (hwcap & HWCAP_JSCVT) != 0 {
            result |= FeaturesA64::Feature_JSCVT as u32;
        }
    }

    result
}

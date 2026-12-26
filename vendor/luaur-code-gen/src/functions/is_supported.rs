use luaur_vm::macros::lua_extra_size::LUA_EXTRA_SIZE;
use luaur_vm::macros::lua_use_longjmp::LUA_USE_LONGJMP;
use luaur_vm::records::lua_node::LuaNode;
use luaur_vm::records::lua_t_value::TValue;

use crate::functions::is_unwind_supported::is_unwind_supported;
use crate::macros::codegen_target_a_64::CODEGEN_TARGET_A64;
use crate::macros::codegen_target_x_64::CODEGEN_TARGET_X64;

// NOTE: This function is native-only in the original codegen. It depends on
// platform ABI assumptions (TValue/LuaNode layout) and CPU feature detection.
pub fn is_supported() -> bool {
    if LUA_EXTRA_SIZE != 1 {
        return false;
    }

    // The JIT emits machine code with hardcoded structure sizes/offsets, so the
    // runtime ABI layout must match what the code generator assumes. C++
    // (CodeGen/src/CodeGen.cpp) bails out of native codegen if these don't hold:
    //   if (sizeof(TValue) != 16) return false;
    //   if (sizeof(LuaNode) != 32) return false;
    if core::mem::size_of::<TValue>() != 16 {
        return false;
    }

    if core::mem::size_of::<LuaNode>() != 32 {
        return false;
    }

    #[cfg(not(windows))]
    {
        if LUA_USE_LONGJMP == 0 && !is_unwind_supported() {
            return false;
        }
    }
    #[cfg(windows)]
    {
        if !is_unwind_supported() {
            return false;
        }
    }

    // `CODEGEN_TARGET_X64` / `CODEGEN_TARGET_A64` are ordinary `const bool`s
    // derived from `target_arch`, not build-script cfgs - nothing emits
    // `--cfg CODEGEN_TARGET_*`. Guarding these blocks with `#[cfg(...)]` around
    // them therefore silently deleted the whole feature check on every target:
    // `cfg(CODEGEN_TARGET_X64)` is a bare name that rustc assumes might be set,
    // so it is *not* an error, it is just never true. On aarch64 that made
    // `is_supported()` fall straight through to `false`, which is why codegen
    // never worked on ARM. Branch on the constants instead.
    if CODEGEN_TARGET_X64 {
        // CPU feature check for AVX1/VEX encoded XMM ops and ROUNDSD via SSE4.1.
        // Same CPUID leaf as the C++ code: EAX=1.
        #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
        {
            use core::arch::x86_64::__cpuid;

            let cpuinfo = unsafe { __cpuid(1) };
            // https://en.wikipedia.org/wiki/CPUID#EAX=1:_Processor_Info_and_Feature_Bits
            // cpuinfo.ecx holds feature bits. Bit 28 == AVX1.
            if (cpuinfo.ecx & (1 << 28)) == 0 {
                return false;
            }
        }

        #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
        {
            return false;
        }

        return true;
    }

    if CODEGEN_TARGET_A64 {
        return true;
    }

    false
}

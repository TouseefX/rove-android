//! Node: `cxx:Macro:Luau.CodeGen:CodeGen/include/Luau/CodeGenCommon.h:CODEGEN_ASSERT`
//! (hand-fixed: the original translation passed `&str` where the handler
//! takes `*const c_char` and could never have expanded; mirrors LUAU_ASSERT!)
//!
//! Fidelity note: upstream selects the macro body with the preprocessor —
//!
//! ```c
//! #if defined(LUAU_ASSERTENABLED)
//! #define CODEGEN_ASSERT(expr) ((void)(!!(expr) || (assertCallHandler(...) && (LUAU_DEBUGBREAK(), 0))))
//! #elif defined(CODEGEN_ENABLE_ASSERT_HANDLER)
//! #define CODEGEN_ASSERT(expr) ((void)(!!(expr) || assertCallHandler(...)))
//! #else
//! #define CODEGEN_ASSERT(expr) (void)sizeof(!!(expr))
//! #endif
//! ```
//!
//! and `LUAU_ASSERTENABLED` is only defined when `!defined(NDEBUG)` (i.e. not a
//! release build). **In a release build `expr` is never evaluated.**
//!
//! This matters for behaviour, not just performance: the A64 emitter performs
//! range checks such as `CODEGEN_ASSERT(src2 >= 0 && src2 < (1 << 12))` in
//! `placeI12` before shifting `src2` into an instruction word. Release C++
//! silently truncates; an always-on assert aborts on inputs that C++ handles
//! correctly. `attrib.luau`'s closed-array test (`a[2^31] = 10`, `a[-2^31]`)
//! is exactly such an input, so an always-on assert makes a passing program
//! fail. The macro is therefore gated on the same flag as `LUAU_ASSERT!`.

#[macro_export]
macro_rules! CODEGEN_ASSERT {
    ($expr:expr) => {
        if luaur_common::macros::luau_assertenabled::LUAU_ASSERTENABLED && !($expr) {
            if luaur_common::assert_call_handler(
                concat!(stringify!($expr), "\0").as_ptr() as *const core::ffi::c_char,
                concat!(file!(), "\0").as_ptr() as *const core::ffi::c_char,
                line!() as i32,
                c"unknown".as_ptr(),
            ) != 0
            {
                luaur_common::LUAU_DEBUGBREAK!();
            }
        }
    };
    // Tolerant 2-arg form: the C++ `CODEGEN_ASSERT(cond && "message")` idiom
    // routinely lands as `CODEGEN_ASSERT!(cond, "message")`. Accept it (mirrors
    // the LUAU_ASSERT! tolerance) instead of failing on the separator.
    ($expr:expr, $msg:expr) => {
        if luaur_common::macros::luau_assertenabled::LUAU_ASSERTENABLED && !($expr) {
            if luaur_common::assert_call_handler(
                concat!(stringify!($expr), " : ", stringify!($msg), "\0").as_ptr()
                    as *const core::ffi::c_char,
                concat!(file!(), "\0").as_ptr() as *const core::ffi::c_char,
                line!() as i32,
                c"unknown".as_ptr(),
            ) != 0
            {
                luaur_common::LUAU_DEBUGBREAK!();
            }
        }
    };
}

pub use CODEGEN_ASSERT;

use crate::functions::compile_internal::compile_internal;
use crate::records::compilation_options::CompilationOptions;
use crate::type_aliases::lua_state::lua_State;
use core::ffi::c_int;

pub fn luau_codegen_compile(L: *mut lua_State, idx: c_int) {
    unsafe {
        let _ = compile_internal(
            &None,
            L,
            idx,
            &CompilationOptions::default(),
            core::ptr::null_mut(),
        );
    }
}

/// Compile with explicit options.
///
/// C++: `CodeGen::compile(L, idx, options)` — the plain `luau_codegen_compile`
/// entry is the "no options" wrapper (lcodegen.cpp:18) and always uses
/// `CompilationOptions()`; callers that need `CodeGen_ColdFunctions` (as the
/// conformance harness does) must come through here instead.
pub fn luau_codegen_compile_with_options(
    L: *mut lua_State,
    idx: c_int,
    options: &CompilationOptions,
) -> crate::records::compilation_result::CompilationResult {
    unsafe { compile_internal(&None, L, idx, options, core::ptr::null_mut()) }
}

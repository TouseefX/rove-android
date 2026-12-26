use crate::functions::compile_internal::compile_internal;
use crate::records::compilation_options::CompilationOptions;
use crate::records::compilation_result::CompilationResult;
use crate::records::compilation_stats::CompilationStats;
use crate::type_aliases::lua_state::lua_State;
use core::ffi::c_int;

pub fn compile_lua_state_i32_compilation_options_compilation_stats(
    l: *mut lua_State,
    idx: c_int,
    options: &CompilationOptions,
    stats: *mut CompilationStats,
) -> CompilationResult {
    unsafe { compile_internal(&None, l, idx, options, stats) }
}

//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use crate::type_aliases::lua_state::lua_State;

// VM/src/lapi.cpp (patch 30-thread-script-globals)
#[allow(non_snake_case)]
pub unsafe fn lua_threadglobalspointer(thread: *mut lua_State) -> *const core::ffi::c_void {
    (*thread).sgt as *const core::ffi::c_void
}

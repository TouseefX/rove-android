//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;

use crate::macros::api_check::api_check;
use crate::type_aliases::lua_state::lua_State;

// lua.h LUA_FLOATMODE_* (patch 19-float-mode)
pub const LUA_FLOATMODE_THREAD: c_int = 0;
pub const LUA_FLOATMODE_FLUSH: c_int = 1;
pub const LUA_FLOATMODE_KEEP: c_int = 2;

// Luau/FloatMode.h: LUAU_FLOATMODE_SUPPORTED is 1 only where a
// flush-to-zero mode register exists (x86-64 MXCSR). This accessor only
// stores the mode; applying it at interpreter entry is a later tranche.
#[cfg(target_arch = "x86_64")]
pub const LUAU_FLOATMODE_SUPPORTED: c_int = 1;
#[cfg(not(target_arch = "x86_64"))]
pub const LUAU_FLOATMODE_SUPPORTED: c_int = 0;

// VM/src/lapi.cpp (patch 19-float-mode)
#[allow(non_snake_case)]
pub unsafe fn lua_setfloatmode(L: *mut lua_State, mode: c_int) -> c_int {
    api_check!(
        L,
        mode == LUA_FLOATMODE_THREAD || mode == LUA_FLOATMODE_FLUSH || mode == LUA_FLOATMODE_KEEP
    );
    (*(*L).global).floatmode = mode as u8;
    LUAU_FLOATMODE_SUPPORTED
}

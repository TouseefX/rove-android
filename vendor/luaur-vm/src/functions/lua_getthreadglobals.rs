//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;

use crate::enums::lua_type::lua_Type;
use crate::macros::api_incr_top::api_incr_top;
use crate::macros::sethvalue::sethvalue;
use crate::macros::setnilvalue::setnilvalue;
use crate::type_aliases::lua_state::lua_State;

// VM/src/lapi.cpp (patch 30-thread-script-globals)
#[allow(non_snake_case)]
pub unsafe fn lua_getthreadglobals(L: *mut lua_State, thread: *mut lua_State) -> c_int {
    if !(*thread).sgt.is_null() {
        sethvalue!(L, (*L).top, (*thread).sgt);
    } else {
        setnilvalue!((*L).top);
    }
    api_incr_top!(L);
    if (*thread).sgt.is_null() {
        lua_Type::LUA_TNIL as c_int
    } else {
        lua_Type::LUA_TTABLE as c_int
    }
}

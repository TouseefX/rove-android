//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::{c_char, c_int};

use crate::functions::index_2_addr::index_2_addr;
use crate::functions::lua_s_newlstr::luaS_newlstr;
use crate::macros::api_check::api_check;
use crate::macros::hvalue::hvalue;
use crate::macros::ttistable::ttistable;
use crate::type_aliases::lua_state::lua_State;

unsafe fn cstrlen(s: *const c_char) -> usize {
    let mut n = 0;
    while *s.add(n) != 0 {
        n += 1;
    }
    n
}

// VM/src/lapi.cpp (patch 06-typeof-names)
#[allow(non_snake_case)]
pub unsafe fn lua_settypeofnames(L: *mut lua_State, idx: c_int, vectorname: *const c_char) {
    let names = index_2_addr(L, idx);
    api_check!(L, ttistable!(names));
    (*(*L).global).typeofnames = hvalue!(names);
    (*(*L).global).vectortypename = if vectorname.is_null() {
        core::ptr::null_mut()
    } else {
        luaS_newlstr(L, vectorname, cstrlen(vectorname))
    };
}

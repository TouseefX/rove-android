//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;

use crate::functions::index_2_addr::index_2_addr;
use crate::macros::api_check::api_check;
use crate::macros::hvalue::hvalue;
use crate::macros::ttisnil::ttisnil;
use crate::macros::ttistable::ttistable;
use crate::type_aliases::lua_state::lua_State;

// VM/src/lapi.cpp (patch 22-native-sandbox-safeenv)
#[allow(non_snake_case)]
pub unsafe fn lua_setsafeglobalbase(L: *mut lua_State, idx: c_int) {
    let o = index_2_addr(L, idx);
    if ttisnil!(o) {
        (*(*L).global).safebase = core::ptr::null_mut();
        return;
    }
    api_check!(L, ttistable!(o));
    (*(*L).global).safebase = hvalue!(o);
}

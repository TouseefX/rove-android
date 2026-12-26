//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use crate::macros::api_check::api_check;
use crate::macros::api_checknelems::api_checknelems;
use crate::macros::hvalue::hvalue;
use crate::macros::lua_c_objbarrier::luaC_objbarrier;
use crate::macros::ttisnil::ttisnil;
use crate::macros::ttistable::ttistable;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;

// VM/src/lapi.cpp (patch 30-thread-script-globals)
#[allow(non_snake_case)]
pub unsafe fn lua_setthreadglobals(L: *mut lua_State, thread: *mut lua_State) {
    api_checknelems!(L, 1);
    let o: StkId = (*L).top.sub(1);
    api_check!(L, ttistable!(o) || ttisnil!(o));
    if ttistable!(o) {
        (*thread).sgt = hvalue!(o);
        luaC_objbarrier!(L, thread, hvalue!(o));
    } else {
        (*thread).sgt = core::ptr::null_mut();
    }
    (*L).top = (*L).top.sub(1);
}

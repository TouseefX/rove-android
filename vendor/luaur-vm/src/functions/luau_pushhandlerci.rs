use crate::macros::clvalue::clvalue;
use crate::macros::incr_ci::incr_ci;
use crate::macros::lua_callinfo_handle::LUA_CALLINFO_HANDLE;
use crate::macros::lua_callinfo_pcall::LUA_CALLINFO_PCALL;
use crate::macros::lua_d_checkstackfornewci::luaD_checkstackfornewci;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use core::ffi::c_int;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

/// C++ `void luau_pushhandlerci(lua_State* L, StkId funcslot, int errfunc, int nresults)`.
#[allow(non_snake_case)]
#[inline]
pub unsafe fn luau_pushhandlerci(
    L: *mut lua_State,
    funcslot: StkId,
    errfunc: c_int,
    nresults: c_int,
) {
    let ccl = clvalue!(funcslot);
    let c = core::ptr::addr_of!((*ccl).inner.c).cast::<crate::records::closure::CClosure>();
    LUAU_ASSERT!((*ccl).isC != 0 && (*c).cont.is_some());

    if luaur_common::FFlag::LuauClosureUsageCounter.get() {
        (*ccl).usage += 1;
    }

    let ci = incr_ci!(L);
    (*ci).func = funcslot;
    (*ci).p = core::ptr::null_mut();
    (*ci).base = funcslot.add(1);
    (*ci).top = (*L).top.add((*ccl).stacksize as usize);
    (*ci).flags = (LUA_CALLINFO_HANDLE | LUA_CALLINFO_PCALL) as u32;
    (*ci).nresults = nresults;
    (*ci).set_errfunc(errfunc);

    // Note: L->top is assigned externally
    luaD_checkstackfornewci(L, (*ccl).stacksize as c_int);
    LUAU_ASSERT!((*ci).top <= (*L).stack_last);
}

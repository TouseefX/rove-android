use crate::functions::lua_d_callint::luaD_callint;
use crate::functions::lua_d_pcall::luaD_pcall;
use crate::functions::lua_isyieldable::lua_isyieldable;
use crate::macros::api_check::api_check;
use crate::macros::c_call_yield::C_CALL_YIELD;
use crate::macros::clvalue::clvalue;
use crate::macros::expandstacklimit::expandstacklimit;
use crate::macros::iscfunction::iscfunction;
use crate::macros::isyielded::isyielded;
use crate::macros::lua_callinfo_handle::LUA_CALLINFO_HANDLE;
use crate::macros::savestack::savestack;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use core::ffi::{c_int, c_void};

#[repr(C)]
struct CallContext {
    func: StkId,
    nresults: c_int,
}

unsafe fn call_context_run(L: *mut lua_State, ud: *mut c_void) {
    let ctx = ud as *mut CallContext;
    luaD_callint(L, (*ctx).func, (*ctx).nresults, lua_isyieldable(L) != 0);
}

/// C++ `int lua_pcallyieldable(lua_State* L, int nargs, int nresults, int errfunc)`.
#[allow(non_snake_case)]
pub unsafe fn lua_pcallyieldable(
    L: *mut lua_State,
    nargs: c_int,
    nresults: c_int,
    errfunc: c_int,
) -> c_int {
    api_check!(L, iscfunction!((*(*L).ci).func));
    let cl = clvalue!((*(*L).ci).func);
    let c = core::ptr::addr_of!((*cl).inner.c).cast::<crate::records::closure::CClosure>();
    api_check!(L, (*c).cont.is_some());
    api_check!(L, (nargs + 1) as isize <= (*L).top.offset_from((*L).base));
    api_check!(
        L,
        errfunc >= 0 && (errfunc as isize) <= (*L).top.offset_from((*L).base)
    );

    (*(*L).ci).set_errfunc(errfunc); // 0 means no error function
    (*(*L).ci).flags |= LUA_CALLINFO_HANDLE as u32;

    let mut ctx = CallContext {
        func: (*L).top.sub((nargs + 1) as usize),
        nresults,
    };

    let savedfunc = savestack!(L, ctx.func) as isize;
    let savederrfunc = if errfunc != 0 {
        savestack!(L, (*L).base.add((errfunc - 1) as usize)) as isize
    } else {
        0
    };

    let status = luaD_pcall(
        L,
        Some(call_context_run),
        &mut ctx as *mut CallContext as *mut c_void,
        savedfunc,
        savederrfunc,
    );

    // necessary to accommodate functions that return lots of values
    expandstacklimit!(L, (*L).top);

    // yielding means we need to propagate yield; resume will call continuation function later
    if status == 0 && isyielded(L) {
        return C_CALL_YIELD;
    }

    // the called function has completed synchronously, continuation can use non-protected calls again
    (*(*L).ci).flags &= !(LUA_CALLINFO_HANDLE as u32);

    (*c).cont.unwrap()(L, status)
}

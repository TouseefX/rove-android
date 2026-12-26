use crate::enums::lua_status::lua_Status;
use crate::functions::callerrfunc::callerrfunc;
use crate::functions::lua_d_rawrunprotected_ldo_alt_b::lua_d_rawrunprotected_mut;
use crate::functions::lua_d_seterrorobj::luaD_seterrorobj;
use crate::functions::lua_f_close::luaF_close;
use crate::functions::luau_poscall::luau_poscall;
use crate::functions::restore_stack_limit::restore_stack_limit;
use crate::functions::resume_continue::resume_continue;
use crate::macros::ci_func::ci_func;
use crate::macros::lua_callinfo_handle::LUA_CALLINFO_HANDLE;
use crate::macros::restoreci::restoreci;
use crate::macros::saveci::saveci;
use crate::macros::scheduled_reentry::SCHEDULED_REENTRY;
use crate::records::call_info::CallInfo;
use crate::type_aliases::lua_state::lua_State;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

#[allow(non_snake_case)]
pub unsafe fn resume_handle(l: *mut lua_State, ud: *mut core::ffi::c_void) {
    let mut ci = ud as *mut CallInfo;
    let cl = ci_func!(ci);

    LUAU_ASSERT!(((*ci).flags & LUA_CALLINFO_HANDLE as u32) != 0);
    let c = core::ptr::addr_of!((*cl).inner.c).cast::<crate::records::closure::CClosure>();
    LUAU_ASSERT!((*cl).isC != 0 && (*c).cont.is_some());
    LUAU_ASSERT!((*l).status != 0);

    // make sure we don't run the handler the second time
    (*ci).flags &= !(LUA_CALLINFO_HANDLE as u32);

    // restore thread status to LUA_OK since we're handling the error
    let mut status = (*l).status as i32;
    (*l).status = lua_Status::LUA_OK as u8;

    // push error object to stack top if it's not already there
    if status != lua_Status::LUA_ERRRUN as i32 {
        luaD_seterrorobj(l, status, (*l).top);
    }

    // call user-defined error function (used in xpcall & yieldable pcalls)
    let ef = (*ci).errfunc();
    if ef != 0 {
        // save ci pointer - it will be invalidated by callerrfunc call
        let old_ci = saveci!(l, ci);

        // if errfunc fails, we fail with "error in error handling" or "not enough memory"
        let err = lua_d_rawrunprotected_mut(
            l,
            Some(callerrfunc),
            (*ci).base.add((ef - 1) as usize) as *mut core::ffi::c_void,
        );

        // in general we preserve the status, except for cases when the error handler fails
        // out of memory is treated specially because it's common for it to be cascading, in which case we preserve the code
        if err == 0 {
            status = lua_Status::LUA_ERRRUN as i32;
        } else if status == lua_Status::LUA_ERRMEM as i32 && err == lua_Status::LUA_ERRMEM as i32 {
            status = lua_Status::LUA_ERRMEM as i32;
        } else {
            status = lua_Status::LUA_ERRERR as i32;
        }

        luaD_seterrorobj(l, status, (*l).top.sub(1));

        ci = restoreci!(l, old_ci);
        (*ci).set_errfunc(0);
    }

    // restore nCcalls to base for the continuation
    (*l).nCcalls = (*l).baseCcalls;

    // restore the stack frame to the frame with continuation
    (*l).ci = ci;

    // close eventual pending closures; this means it's now safe to restore stack
    luaF_close(l, (*(*l).ci).base);

    // adjust the stack frame for ci to prepare for cont call
    (*l).base = (*ci).base;
    (*ci).top = (*l).top;

    restore_stack_limit(l);

    let n = (*c).cont.unwrap()(l, status);

    if (*l).status == SCHEDULED_REENTRY as u8 {
        // continuation scheduled a reentry into a nested call
        resume_continue(l, 0);
        return;
    }

    if (*l).status != lua_Status::LUA_OK as u8 {
        return;
    }

    // finish cont call and restore stack to previous ci top
    luau_poscall(l, (*l).top.offset(-(n as isize)));

    // run remaining continuations from the stack; typically resumes pcalls
    resume_continue(l, 0);
}

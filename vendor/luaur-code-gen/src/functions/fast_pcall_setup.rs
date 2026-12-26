use core::ffi::{c_int, c_void};

use crate::macros::call_fallback_yield::CALL_FALLBACK_YIELD;
use luaur_vm::functions::luau_pf::luauPF_table;
use luaur_vm::functions::luau_pospcallsuccess::luau_pospcallsuccess;
use luaur_vm::functions::luau_precall::luau_precall;
use luaur_vm::functions::luau_pushhandlerci::luau_pushhandlerci;
use luaur_vm::macros::clvalue::clvalue;
use luaur_vm::macros::lua_callinfo_native::LUA_CALLINFO_NATIVE;
use luaur_vm::macros::lua_callinfo_return::LUA_CALLINFO_RETURN;
use luaur_vm::macros::pcrc::PCRC;
use luaur_vm::macros::pcrlua::PCRLUA;
use luaur_vm::macros::pcryield::PCRYIELD;
use luaur_vm::type_aliases::lua_state::lua_State;
use luaur_vm::type_aliases::stk_id::StkId;

/// Native JIT helper for `IrCmd::INVOKE_FASTPCALL`.
///
/// Sets up the synthetic `LUA_CALLINFO_PCALL` handler frame and invokes
/// `luau_precall` on the target function.
///
/// Returns:
/// - `null` if the target was a C function that completed synchronously
///   (with `luau_pospcallsuccess` already applied),
/// - `CALL_FALLBACK_YIELD` (`0x1`) if the target yielded,
/// - `Closure*` for a Luau target ready to be entered (with
///   `LUA_CALLINFO_RETURN` and optional `LUA_CALLINFO_NATIVE` already set).
#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn fast_pcall_setup(
    L: *mut lua_State,
    pfid: c_int,
    ra: StkId,
    argtop: StkId,
    nresults: c_int,
) -> *mut c_void {
    let nparams = argtop.offset_from(ra.add(1)) as c_int;
    let errfunc = luauPF_table[pfid as usize](L, ra, nparams);
    luaur_common::LUAU_ASSERT!(errfunc >= 0);

    (*L).top = argtop;

    // Note: creating a call frame can invalidate 'ra' and other StkId
    luau_pushhandlerci(L, ra, errfunc, nresults);

    let callerfunc = (*(*L).ci).base.add(errfunc as usize);
    let calleeresults = if nresults > 0 { nresults - 1 } else { nresults };
    let pr = luau_precall(L, callerfunc, calleeresults);

    if pr == PCRLUA {
        (*(*L).ci).flags |= LUA_CALLINFO_RETURN as u32;

        let ccl = clvalue!((*(*L).ci).func);
        let p = (*(*L).ci).p;

        let has_native_target = if luaur_common::FFlag::LuauNativeCodeTargetCheck.get() {
            (*p).exectarget != 0
        } else {
            !(*p).execdata.is_null()
        };

        if has_native_target {
            (*(*L).ci).flags |= LUA_CALLINFO_NATIVE as u32;
        }

        ccl as *mut c_void
    } else if pr == PCRC {
        luau_pospcallsuccess(L);
        core::ptr::null_mut()
    } else {
        luaur_common::LUAU_ASSERT!(pr == PCRYIELD);
        CALL_FALLBACK_YIELD as *mut c_void
    }
}

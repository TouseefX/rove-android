//! C++ `static int luauF_tableclear(lua_State* L, StkId res, TValue* arg0, int
//! nresults, StkId args, int nparams)` (lbuiltins.cpp).
//!
//! Ported from upstream commit `6d36d483` ("Implement FASTCALL for `table.create`
//! and `table.clear`"), which postdates the port's translation baseline
//! (`8f33df9`).
use crate::functions::lua_h_clear::lua_h_clear;
use crate::macros::hvalue::hvalue;
use crate::macros::ttistable::ttistable;
use crate::records::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_tableclear(
    _L: *mut lua_State,
    _res: StkId,
    arg0: *mut TValue,
    nresults: core::ffi::c_int,
    _args: StkId,
    nparams: core::ffi::c_int,
) -> core::ffi::c_int {
    if nparams >= 1 && nresults <= 0 {
        if ttistable!(arg0) {
            let t = hvalue!(arg0);

            if (*t).readonly != 0 {
                return -1;
            }

            lua_h_clear(t);
            return 0;
        }
    }

    -1
}

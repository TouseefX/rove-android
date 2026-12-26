use crate::macros::hvalue::hvalue;
use crate::macros::lua_c_objbarrier::luaC_objbarrier;
use crate::macros::sethvalue::sethvalue;
use crate::macros::ttistable::ttistable;
use crate::records::lua_table::LuaTable;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_setmetatable(
    L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: core::ffi::c_int,
    args: StkId,
    nparams: core::ffi::c_int,
) -> core::ffi::c_int {
    // note: setmetatable(_, nil) is rare so we use fallback for it to optimize the fast path
    if nparams >= 2 && nresults <= 1 && ttistable!(arg0) && ttistable!(args) {
        let t = hvalue!(arg0);
        if (*t).readonly != 0 || !(*t).metatable.is_null() {
            return -1; // note: overwriting non-null metatable is very rare but it requires __metatable check
        }

        let mt = hvalue!(args);
        (*t).metatable = mt;

        luaC_objbarrier!(L, t, mt);

        sethvalue!(L, res, t);
        return 1;
    }

    -1
}

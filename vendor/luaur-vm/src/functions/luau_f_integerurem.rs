use crate::enums::lua_type::lua_Type;
use crate::macros::lvalue::lvalue;
use crate::macros::setlvalue::setlvalue;
use crate::macros::ttisinteger::ttisinteger;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_integerurem(
    _l: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: core::ffi::c_int,
    args: StkId,
    nparams: core::ffi::c_int,
) -> core::ffi::c_int {
    if nparams >= 2 && nresults <= 1 && ttisinteger!(arg0) && ttisinteger!(args) {
        let a: u64 = lvalue!(arg0) as u64;
        let b: u64 = lvalue!(args) as u64;

        if b == 0 {
            return -1;
        }

        setlvalue!(res, (a % b) as i64);
        let _ = lua_Type::LUA_TINTEGER;
        1
    } else {
        -1
    }
}

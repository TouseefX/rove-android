use crate::enums::lua_type::lua_Type;
use crate::macros::nvalue::nvalue;
use crate::macros::setlvalue::setlvalue;
use crate::macros::setnilvalue::setnilvalue;
use crate::macros::ttisnumber::ttisnumber;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_integercreate(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: core::ffi::c_int,
    _args: StkId,
    nparams: core::ffi::c_int,
) -> core::ffi::c_int {
    if nparams >= 1 && nresults <= 1 && ttisnumber!(arg0) {
        let a1 = nvalue!(arg0);

        if a1 >= -9223372036854775808.0 && a1 < 9223372036854775808.0 {
            let x = a1 as i64;
            if (x as f64) == a1 {
                setlvalue!(res, x);
                return 1;
            }
        }

        setnilvalue!(res);
        1
    } else {
        -1
    }
}

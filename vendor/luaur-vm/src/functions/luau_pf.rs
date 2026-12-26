use crate::macros::setclvalue::setclvalue;
use crate::macros::setobj::setobj;
use crate::macros::setobj_2_s::setobj_2_s;
use crate::macros::ttisfunction::ttisfunction;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;
use core::ffi::c_int;

#[allow(non_camel_case_types)]
pub type luau_ProtectedFastFunction =
    unsafe fn(L: *mut lua_State, ra: StkId, nparams: c_int) -> c_int;

#[allow(non_snake_case)]
pub unsafe fn luauPF_pcall(L: *mut lua_State, ra: StkId, nparams: c_int) -> c_int {
    let builtin = (*(*L).global).builtinPcall;
    if nparams < 1 || !ttisfunction!(ra.add(1) as *const TValue) || builtin.is_null() {
        return -1;
    }

    setclvalue!(L, ra, builtin);
    0
}

#[allow(non_snake_case)]
pub unsafe fn luauPF_xpcall(L: *mut lua_State, ra: StkId, nparams: c_int) -> c_int {
    let builtin = (*(*L).global).builtinXpcall;
    if nparams < 2
        || !ttisfunction!(ra.add(1) as *const TValue)
        || !ttisfunction!(ra.add(2) as *const TValue)
        || builtin.is_null()
    {
        return -1;
    }

    setclvalue!(L, ra, builtin);

    // swap 'f' and 'errf' so that we get 'errf, f, arguments' prepared for calling 'f'
    let mut tmp: TValue = core::mem::zeroed();
    setobj!(L, &mut tmp as *mut TValue, ra.add(1) as *const TValue);
    setobj_2_s!(L, ra.add(1), ra.add(2) as *const TValue);
    setobj_2_s!(L, ra.add(2), &tmp as *const TValue);

    1
}

#[allow(non_upper_case_globals)]
pub static luauPF_table: [luau_ProtectedFastFunction; 2] = [luauPF_pcall, luauPF_xpcall];

use crate::macros::lua_d_checkstack::luaD_checkstack;
use crate::macros::setbvalue::setbvalue;
use crate::macros::setobj_2_s::setobj_2_s;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::t_value::TValue;

#[allow(non_snake_case)]
pub unsafe fn lua_b_pcallcont(L: *mut lua_State, status: core::ffi::c_int) -> core::ffi::c_int {
    luaD_checkstack!(L, 1);

    if status == 0 {
        let base = (*L).base;
        let top = (*L).top;

        // Move results 1 right to make space for the 'true' status
        let mut q = top;
        while q > base {
            setobj_2_s!(L, q, q.sub(1) as *const TValue);
            q = q.sub(1);
        }

        setbvalue!(base, 1);
        (*L).top = top.add(1);

        (*L).top.offset_from(base) as core::ffi::c_int
    } else {
        let top = (*L).top;

        // Move error 1 right to make space for the 'false' status
        setobj_2_s!(L, top, top.sub(1) as *const TValue);

        setbvalue!(top.sub(1), 0);
        (*L).top = top.add(1);

        2
    }
}

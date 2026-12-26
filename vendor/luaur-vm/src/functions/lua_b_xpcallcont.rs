use crate::macros::lua_d_checkstack::luaD_checkstack;
use crate::macros::setbvalue::setbvalue;
use crate::macros::setobj_2_s::setobj_2_s;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::t_value::TValue;

#[allow(non_snake_case)]
pub unsafe fn lua_b_xpcallcont(L: *mut lua_State, status: i32) -> i32 {
    if status == 0 {
        let base = (*L).base;

        // xpcall had an 'errfunc' before the results, so we just replace it with 'true' status
        setbvalue!(base, 1);

        (*L).top.offset_from(base) as i32
    } else {
        luaD_checkstack!(L, 1);

        let top = (*L).top;

        // Move error 1 right to make space for the 'false' status
        setobj_2_s!(L, top, top.sub(1) as *const TValue);

        setbvalue!(top.sub(1), 0);
        (*L).top = top.add(1);

        2
    }
}

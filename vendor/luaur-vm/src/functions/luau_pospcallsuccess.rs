use crate::macros::clvalue::clvalue;
use crate::macros::lua_multret::LUA_MULTRET;
use crate::macros::setbvalue::setbvalue;
use crate::macros::setobj_2_s::setobj_2_s;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::t_value::TValue;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

/// C++ `void luau_pospcallsuccess(lua_State* L)`.
#[allow(non_snake_case)]
#[inline]
pub unsafe fn luau_pospcallsuccess(L: *mut lua_State) {
    // finish interrupted execution of a fast protected call
    // ci is our callinfo, cip is our parent
    let ci = (*L).ci;
    let cip = ci.sub(1);

    if luaur_common::FFlag::LuauClosureUsageCounter.get() {
        let cicl = clvalue!((*ci).func);
        LUAU_ASSERT!((*cicl).usage > 0);
        (*cicl).usage -= 1;
    }

    let calleeresults = if (*ci).nresults > 0 {
        (*ci).nresults - 1
    } else {
        (*ci).nresults
    };

    // return 'status' value in-place
    let mut res = (*ci).func;
    setbvalue!(res, 1);
    res = res.add(1);

    // for functions with an error handler (e.g. xpcall), shift results one left over it
    let errfunc = (*ci).errfunc();
    if errfunc != 0 {
        let mut vali = (*L).base.add(errfunc as usize);
        let valend = if calleeresults == LUA_MULTRET {
            (*L).top
        } else {
            vali.add(calleeresults as usize)
        };
        while vali < valend {
            setobj_2_s!(L, res, vali as *const TValue);
            res = res.add(1);
            vali = vali.add(1);
        }
    } else {
        let count = if calleeresults == LUA_MULTRET {
            (*L).top.offset_from((*L).base) as usize
        } else {
            calleeresults as usize
        };
        res = res.add(count);
    }

    // pop the stack frame
    (*L).ci = cip;
    (*L).base = (*cip).base;
    (*L).top = if calleeresults == LUA_MULTRET {
        res
    } else {
        (*cip).top
    };
}

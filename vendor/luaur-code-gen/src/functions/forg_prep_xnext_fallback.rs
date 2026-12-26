use core::ffi::c_char;

use luaur_vm::macros::clvalue::clvalue;
use luaur_vm::macros::lua_g_typeerror::luaG_typeerror;
use luaur_vm::macros::ttisfunction::ttisfunction;
use luaur_vm::type_aliases::lua_state::lua_State;
use luaur_vm::type_aliases::t_value::TValue;

const ITERATE_OVER: *const c_char = b"iterate over\0".as_ptr() as *const c_char;

#[allow(non_snake_case)]
pub unsafe fn forg_prep_xnext_fallback(L: *mut lua_State, ra: *mut TValue, pc: i32) {
    if !ttisfunction!(ra as *const TValue) {
        // C++: CodeGenUtils.cpp:190-198 `L->ci->savedpc = L->ci->p->code + pc`.
        // Read the frame's cached proto instead of re-deriving it from
        // `clvalue(ci->func)`: the two agree for ordinary Lua frames, but
        // `ci->func` is not guaranteed to be a closure on every frame shape,
        // and `clvalue` on a non-closure is an unchecked reinterpret.
        let p = (*(*L).ci).p;
        if !p.is_null() {
            (*(*L).ci).savedpc = (*p).code.add(pc as usize);
        }

        luaG_typeerror!(L, ra as *const TValue, ITERATE_OVER);
    }
}

#[export_name = "luaur_forgPrepXnextFallback"]
pub unsafe extern "C-unwind" fn forgPrepXnextFallback(L: *mut lua_State, ra: *mut TValue, pc: i32) {
    forg_prep_xnext_fallback(L, ra, pc);
}

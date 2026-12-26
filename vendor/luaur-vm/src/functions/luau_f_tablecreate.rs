//! C++ `static int luauF_tablecreate(lua_State* L, StkId res, TValue* arg0, int
//! nresults, StkId args, int nparams)` (lbuiltins.cpp).
//!
//! Ported from upstream commit `6d36d483` ("Implement FASTCALL for `table.create`
//! and `table.clear`"), which postdates the port's translation baseline
//! (`8f33df9`).
use crate::functions::lua_h_new::lua_h_new;
use crate::macros::lua_c_needs_gc::luaC_needsGC;
use crate::macros::luai_num_2_int::luai_num2int;
use crate::macros::nvalue::nvalue;
use crate::macros::sethvalue::sethvalue;
use crate::macros::ttisnumber::ttisnumber;
use crate::records::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_tablecreate(
    L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: core::ffi::c_int,
    args: StkId,
    nparams: core::ffi::c_int,
) -> core::ffi::c_int {
    if nparams >= 1 && nresults <= 1 {
        if ttisnumber!(arg0) {
            let n = nvalue!(arg0);

            let mut size: core::ffi::c_int = 0;
            luai_num2int!(size, n);

            if size < 0 || luaC_needsGC!(L) {
                return -1;
            }

            let t = lua_h_new(L, size, 0);

            if nparams >= 2 {
                // C++ `TValue* v = args;` — when a fill value is supplied it is the
                // second argument, i.e. `args` itself.
                let v = args;
                let mut i = 0;
                while i < size {
                    // C++ `setobj2t(L, &t->array[i], v);`
                    *(*t).array.add(i as usize) = *v;
                    i += 1;
                }
            }

            sethvalue!(L, res, t);
            return 1;
        }
    }

    -1
}

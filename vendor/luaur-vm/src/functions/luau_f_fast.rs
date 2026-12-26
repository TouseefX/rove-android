//! Port of the builtin fast functions from C++ `VM/src/lbuiltins.cpp`.
//!
//! These are what `FASTCALL`/`FASTCALL1`/`FASTCALL2`/`FASTCALL2K`/`FASTCALL3`
//! dispatch into. The contract is narrow and deliberate: each function either
//! computes the whole call and returns the number of results, or returns `-1` and
//! the interpreter falls back to the ordinary path (which re-dispatches to the
//! real `CALL`, so the slow path is always correct).
//!
//! Because of that contract these must only accept arguments they can handle
//! *exactly*; anything unexpected (wrong types, metatables, varargs beyond what
//! the fast path supports, GC pressure) must return `-1` rather than guess.

use crate::enums::lua_type::lua_Type;
use crate::functions::lua_h_getn::luaH_getn;
use crate::functions::lua_o_rawequal_obj::luaO_rawequalObj;
use crate::functions::lua_s_newlstr::luaS_newlstr;
use crate::macros::getstr::getstr;
use crate::macros::hvalue::hvalue;
use crate::macros::nvalue::nvalue;
use crate::macros::setbvalue::setbvalue;
use crate::macros::setnvalue::setnvalue;
use crate::macros::tsvalue::tsvalue;
use crate::macros::ttisnumber::ttisnumber;
use crate::macros::ttisstring::ttisstring;
use crate::macros::ttistable::ttistable;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;
use core::ffi::c_int;

/// Marker: this fast path cannot handle the call, fall back to the slow path.
const MISS: c_int = -1;

/// `luaC_needsGC`: creating a string can trigger a GC step, and the fast path
/// cannot run one, so callers must bail out when a step is due.
#[inline]
unsafe fn needs_gc(L: *mut lua_State) -> bool {
    let g = (*L).global;
    (*g).totalbytes >= (*g).GCthreshold
}

/// `luauF_byte` — `string.byte(s, i, j)`.
///
/// Returns at most `nresults` values (a single value for a vararg return), which
/// is what the C++ implementation does too: it frees the fast path from worrying
/// about growing the stack.
#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_byte(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    args: StkId,
    nparams: c_int,
) -> c_int {
    if nparams >= 2 && ttisstring!(arg0) && ttisnumber!(args) {
        let ts = tsvalue!(arg0);
        let i = nvalue!(args) as c_int;
        let j = if nparams >= 3 {
            if ttisnumber!(args.add(1)) {
                nvalue!(args.add(1)) as c_int
            } else {
                0
            }
        } else {
            i
        };

        if i >= 1 && j >= i && j as u32 <= (*ts).len {
            let c = j - i + 1;
            let s = getstr(ts) as *const u8;

            // for vararg returns, only a single result is supported
            if c == if nresults < 0 { 1 } else { nresults } {
                for k in 0..c {
                    setnvalue!(res.add(k as usize), *s.add((i + k - 1) as usize) as f64);
                }
                return c;
            }
        }
    }

    MISS
}

/// `luauF_len` — `#s` / `string.len(s)` on a string.
#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_len(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    _args: StkId,
    nparams: c_int,
) -> c_int {
    if nparams >= 1 && nresults <= 1 && ttisstring!(arg0) {
        let ts = tsvalue!(arg0);
        setnvalue!(res, (*ts).len as f64);
        return 1;
    }
    MISS
}

/// `luauF_sub` — `string.sub(s, i, j)`.
#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_sub(
    L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    args: StkId,
    nparams: c_int,
) -> c_int {
    if nparams >= 3
        && nresults <= 1
        && ttisstring!(arg0)
        && ttisnumber!(args)
        && ttisnumber!(args.add(1))
    {
        let ts = tsvalue!(arg0);
        let i = nvalue!(args) as c_int;
        let j = nvalue!(args.add(1)) as c_int;

        // we can't call luaC_checkGC here, so fall back to the C implementation
        if needs_gc(L) {
            return MISS;
        }

        if i >= 1 && j >= i && ((j - 1) as u32) < (*ts).len {
            let s = luaS_newlstr(L, getstr(ts).add((i - 1) as usize), (j - i + 1) as usize);
            crate::macros::setsvalue::setsvalue!(L, res, s);
            return 1;
        }
    }
    MISS
}

#[inline]
fn unary(
    arg0: *const TValue,
    nresults: c_int,
    nparams: c_int,
    res: StkId,
    f: extern "C" fn(f64) -> f64,
) -> c_int {
    unsafe {
        if nparams >= 1 && nresults <= 1 && ttisnumber!(arg0) {
            setnvalue!(res, f(nvalue!(arg0)));
            return 1;
        }
    }
    MISS
}

extern "C" fn m_abs(x: f64) -> f64 {
    x.abs()
}
extern "C" fn m_floor(x: f64) -> f64 {
    x.floor()
}
extern "C" fn m_sqrt(x: f64) -> f64 {
    x.sqrt()
}

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_abs(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    _args: StkId,
    nparams: c_int,
) -> c_int {
    unary(arg0, nresults, nparams, res, m_abs)
}

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_floor(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    _args: StkId,
    nparams: c_int,
) -> c_int {
    unary(arg0, nresults, nparams, res, m_floor)
}

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_sqrt(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    _args: StkId,
    nparams: c_int,
) -> c_int {
    unary(arg0, nresults, nparams, res, m_sqrt)
}

/// `luauF_max` / `luauF_min` — folded into one implementation by `is_max`.
#[allow(non_snake_case)]
pub unsafe fn luau_f_minmax(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    args: StkId,
    nparams: c_int,
    is_max: bool,
) -> c_int {
    if nparams >= 2 && nresults <= 1 && ttisnumber!(arg0) && ttisnumber!(args) {
        let a1 = nvalue!(arg0);
        let a2 = nvalue!(args);

        let mut r = if is_max {
            if a2 > a1 {
                a2
            } else {
                a1
            }
        } else if a2 < a1 {
            a2
        } else {
            a1
        };

        for i in 3..=nparams {
            let p = args.add((i - 2) as usize);
            if !ttisnumber!(p) {
                return MISS;
            }
            let a = nvalue!(p);
            r = if is_max {
                if a > r {
                    a
                } else {
                    r
                }
            } else if a < r {
                a
            } else {
                r
            };
        }

        setnvalue!(res, r);
        return 1;
    }
    MISS
}

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_max(
    L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    args: StkId,
    nparams: c_int,
) -> c_int {
    luau_f_minmax(L, res, arg0, nresults, args, nparams, true)
}

#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_min(
    L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    args: StkId,
    nparams: c_int,
) -> c_int {
    luau_f_minmax(L, res, arg0, nresults, args, nparams, false)
}

/// `luauF_rawequal`.
#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_rawequal(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    args: StkId,
    nparams: c_int,
) -> c_int {
    if nparams >= 2 && nresults <= 1 {
        setbvalue!(
            res,
            luaO_rawequalObj(arg0 as *const TValue, args as *const TValue) as c_int
        );
        return 1;
    }
    MISS
}

/// `luauF_rawlen` — `rawlen(t)` / `rawlen(s)`.
#[allow(non_snake_case)]
pub unsafe extern "C-unwind" fn luau_f_rawlen(
    _L: *mut lua_State,
    res: StkId,
    arg0: *mut TValue,
    nresults: c_int,
    _args: StkId,
    nparams: c_int,
) -> c_int {
    if nparams >= 1 && nresults <= 1 {
        if ttistable!(arg0) {
            let h = hvalue!(arg0);
            setnvalue!(res, luaH_getn(h) as f64);
            return 1;
        } else if ttisstring!(arg0) {
            let ts = tsvalue!(arg0);
            setnvalue!(res, (*ts).len as f64);
            return 1;
        }
    }
    MISS
}

/// Sanity check used by the table builder: the constants here must stay in sync
/// with `LuauBuiltinFunction`.
#[allow(dead_code)]
pub const fn _lua_type_number() -> i32 {
    lua_Type::LUA_TNUMBER as i32
}

//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::{c_char, c_int};

use crate::functions::lua_h_getstr::luaH_getstr;
use crate::macros::clvalue::clvalue;
use crate::macros::getstr::getstr;
use crate::macros::ttisfunction::ttisfunction;
use crate::macros::ttisuserdata::ttisuserdata;
use crate::macros::uvalue::uvalue;
use crate::records::call_info::CallInfo;
use crate::records::closure::Closure;
use crate::records::global_state::global_State;
use crate::records::lua_state::lua_State;
use crate::type_aliases::t_value::TValue;
use crate::type_aliases::tms::TMS;

// VM/src/lprofile.cpp selfof (patch 12-profiling): the userdata a C function's
// frame holds as its first argument, or its trampoline's second slot.
unsafe fn selfof(cl: *mut Closure, ci: *mut CallInfo) -> *const TValue {
    if (*cl).isC == 0 || (*ci).func.add(1) >= (*ci).top {
        return core::ptr::null();
    }
    let mut self_ = (*ci).func.add(1);
    if ttisfunction!(self_)
        && (*cl).nupvalues > 0
        && ttisfunction!(core::ptr::addr_of!((*cl).inner.c.upvals[0]))
        && clvalue!(self_) == clvalue!(core::ptr::addr_of!((*cl).inner.c.upvals[0]))
        && self_.add(1) < (*ci).top
    {
        self_ = self_.add(1);
    }
    if ttisuserdata!(self_) {
        self_
    } else {
        core::ptr::null()
    }
}

// VM/src/lprofile.cpp metamethodof. luaur-vm's CClosure.debugname is a
// *const c_char where the C++ has a TString*, so this returns the name
// pointer directly instead of a TString*.
unsafe fn metamethodof(
    g: *mut global_State,
    cl: *mut Closure,
    ci: *mut CallInfo,
) -> *const c_char {
    let self_ = selfof(cl, ci);
    if self_.is_null() {
        return core::ptr::null();
    }
    let debugname = core::ptr::read(core::ptr::addr_of!((*cl).inner.c.debugname));
    if !debugname.is_null() && *debugname != 0 {
        return if *debugname == b'_' as c_char && *debugname.add(1) == b'_' as c_char {
            debugname
        } else {
            core::ptr::null()
        };
    }
    let metatable = uvalue!(self_).metatable;
    if metatable.is_null() {
        return core::ptr::null();
    }
    for event in [TMS::TM_INDEX, TMS::TM_NEWINDEX, TMS::TM_NAMECALL] {
        let held = luaH_getstr(metatable, (*g).tmname[event as usize]);
        if ttisfunction!(held) && clvalue!(held) == cl {
            return getstr((*g).tmname[event as usize]);
        }
    }
    core::ptr::null()
}

// VM/src/lprofile.cpp (patch 12-profiling)
#[allow(non_snake_case)]
pub unsafe fn lua_metamethodname(L: *mut lua_State, level: c_int) -> *const c_char {
    if level < 0 || level as isize >= (*L).ci.offset_from((*L).base_ci) {
        return core::ptr::null();
    }
    let ci = (*L).ci.sub(level as usize);
    if ttisfunction!((*ci).func) {
        metamethodof((*L).global, clvalue!((*ci).func), ci)
    } else {
        core::ptr::null()
    }
}

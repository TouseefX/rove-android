use crate::functions::int_64_add::int64_add;
use crate::functions::int_64_arshift::int64_arshift;
use crate::functions::int_64_band::int64_band;
use crate::functions::int_64_bnot::int_64_bnot;
use crate::functions::int_64_bor::int64_bor;
use crate::functions::int_64_bswap::int64_bswap;
use crate::functions::int_64_btest::int64_btest;
use crate::functions::int_64_bxor::int_64_bxor;
use crate::functions::int_64_clamp::int64_clamp;
use crate::functions::int_64_countlz::int64_countlz;
use crate::functions::int_64_countrz::int64_countrz;
use crate::functions::int_64_create::int64_create;
use crate::functions::int_64_div::int64_div;
use crate::functions::int_64_extract::int64_extract;
use crate::functions::int_64_fromstring::int64_fromstring;
use crate::functions::int_64_ge::int64_ge;
use crate::functions::int_64_gt::int64_gt;
use crate::functions::int_64_idiv::int64_idiv;
use crate::functions::int_64_le::int64_le;
use crate::functions::int_64_lrotate::int64_lrotate;
use crate::functions::int_64_lshift::int64_lshift;
use crate::functions::int_64_lt::int64_lt;
use crate::functions::int_64_max::int64_max;
use crate::functions::int_64_min::int64_min;
use crate::functions::int_64_mod::int64_mod;
use crate::functions::int_64_mul::int64_mul;
use crate::functions::int_64_neg::int64_neg;
use crate::functions::int_64_rem::int64_rem;
use crate::functions::int_64_replace::int64_replace;
use crate::functions::int_64_rrotate::int64_rrotate;
use crate::functions::int_64_rshift::int64_rshift;
use crate::functions::int_64_sub::int64_sub;
use crate::functions::int_64_tonumber::int64_tonumber;
use crate::functions::int_64_udiv::int64_udiv;
use crate::functions::int_64_uge::int64_uge;
use crate::functions::int_64_ugt::int_64_ugt;
use crate::functions::int_64_ule::int64_ule;
use crate::functions::int_64_ult::int64_ult;
use crate::functions::int_64_urem::int64_urem;
use crate::functions::lua_l_register::lua_l_register;
use crate::functions::lua_pushinteger_64::lua_pushinteger_64;
use crate::functions::lua_setfield::lua_setfield;
use crate::records::lua_l_reg::LuaLReg;
use crate::type_aliases::lua_state::lua_State;

pub unsafe fn luaopen_integer(l: *mut lua_State) -> core::ffi::c_int {
    // Register the integer library functions
    lua_l_register(l, c"integer".as_ptr(), INT64LIB.as_ptr());

    // Push LLONG_MAX and set it as "maxsigned"
    lua_pushinteger_64(l, i64::MAX);
    lua_setfield(l, -2, c"maxsigned".as_ptr());

    // Push LLONG_MIN and set it as "minsigned"
    lua_pushinteger_64(l, i64::MIN);
    lua_setfield(l, -2, c"minsigned".as_ptr());

    1
}

/// `int64lib` from `VM/src/lintlib.cpp`.
///
/// Every entry below was already ported (`luaur_vm::functions::int_64_*`);
/// this table used to be a single null terminator, so `luaopen_integer`
/// produced a completely empty `integer` table and every
/// `integer.add(...)` in a fixture was "attempt to index nil with 'add'".
static INT64LIB: SyncLuaLReg = SyncLuaLReg([
    LuaLReg {
        name: c"create".as_ptr(),
        func: Some(int64_create),
    },
    LuaLReg {
        name: c"tonumber".as_ptr(),
        func: Some(int64_tonumber),
    },
    LuaLReg {
        name: c"neg".as_ptr(),
        func: Some(int64_neg),
    },
    LuaLReg {
        name: c"add".as_ptr(),
        func: Some(int64_add),
    },
    LuaLReg {
        name: c"sub".as_ptr(),
        func: Some(int64_sub),
    },
    LuaLReg {
        name: c"mul".as_ptr(),
        func: Some(int64_mul),
    },
    LuaLReg {
        name: c"div".as_ptr(),
        func: Some(int64_div),
    },
    LuaLReg {
        name: c"min".as_ptr(),
        func: Some(int64_min),
    },
    LuaLReg {
        name: c"max".as_ptr(),
        func: Some(int64_max),
    },
    LuaLReg {
        name: c"rem".as_ptr(),
        func: Some(int64_rem),
    },
    LuaLReg {
        name: c"idiv".as_ptr(),
        func: Some(int64_idiv),
    },
    LuaLReg {
        name: c"udiv".as_ptr(),
        func: Some(int64_udiv),
    },
    LuaLReg {
        name: c"urem".as_ptr(),
        func: Some(int64_urem),
    },
    LuaLReg {
        name: c"mod".as_ptr(),
        func: Some(int64_mod),
    },
    LuaLReg {
        name: c"clamp".as_ptr(),
        func: Some(int64_clamp),
    },
    LuaLReg {
        name: c"band".as_ptr(),
        func: Some(int64_band),
    },
    LuaLReg {
        name: c"bor".as_ptr(),
        func: Some(int64_bor),
    },
    LuaLReg {
        name: c"bnot".as_ptr(),
        func: Some(int_64_bnot),
    },
    LuaLReg {
        name: c"bxor".as_ptr(),
        func: Some(int_64_bxor),
    },
    LuaLReg {
        name: c"lt".as_ptr(),
        func: Some(int64_lt),
    },
    LuaLReg {
        name: c"le".as_ptr(),
        func: Some(int64_le),
    },
    LuaLReg {
        name: c"ult".as_ptr(),
        func: Some(int64_ult),
    },
    LuaLReg {
        name: c"ule".as_ptr(),
        func: Some(int64_ule),
    },
    LuaLReg {
        name: c"gt".as_ptr(),
        func: Some(int64_gt),
    },
    LuaLReg {
        name: c"ge".as_ptr(),
        func: Some(int64_ge),
    },
    LuaLReg {
        name: c"ugt".as_ptr(),
        func: Some(int_64_ugt),
    },
    LuaLReg {
        name: c"uge".as_ptr(),
        func: Some(int64_uge),
    },
    LuaLReg {
        name: c"lshift".as_ptr(),
        func: Some(int64_lshift),
    },
    LuaLReg {
        name: c"rshift".as_ptr(),
        func: Some(int64_rshift),
    },
    LuaLReg {
        name: c"arshift".as_ptr(),
        func: Some(int64_arshift),
    },
    LuaLReg {
        name: c"lrotate".as_ptr(),
        func: Some(int64_lrotate),
    },
    LuaLReg {
        name: c"rrotate".as_ptr(),
        func: Some(int64_rrotate),
    },
    LuaLReg {
        name: c"extract".as_ptr(),
        func: Some(int64_extract),
    },
    LuaLReg {
        name: c"replace".as_ptr(),
        func: Some(int64_replace),
    },
    LuaLReg {
        name: c"btest".as_ptr(),
        func: Some(int64_btest),
    },
    LuaLReg {
        name: c"countrz".as_ptr(),
        func: Some(int64_countrz),
    },
    LuaLReg {
        name: c"countlz".as_ptr(),
        func: Some(int64_countlz),
    },
    LuaLReg {
        name: c"bswap".as_ptr(),
        func: Some(int64_bswap),
    },
    LuaLReg {
        name: c"fromstring".as_ptr(),
        func: Some(int64_fromstring),
    },
    LuaLReg {
        name: core::ptr::null(),
        func: None,
    },
]);

struct SyncLuaLReg([LuaLReg; 40]);
unsafe impl Sync for SyncLuaLReg {}

impl core::ops::Deref for SyncLuaLReg {
    type Target = [LuaLReg; 40];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

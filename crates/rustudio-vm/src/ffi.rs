//! Dual-backend raw Luau C API.
//!
//! Signatures match `mlua::ffi` (`mlua-sys` Luau). When called inside a `luaur`
//! VM (`Lua::exec_raw`, callbacks, coroutines), calls route to `luaur-vm`'s
//! pure-Rust C API; otherwise they route directly to `mlua-sys` (C++ Luau).
//!
//! `lua_Callbacks` is intentionally *not* cast across backends (Luau 745 added
//! fields and uses `extern "C-unwind"`); VM-level hooks go through
//! [`crate::Lua::interrupt_slot_ptr`] and [`crate::Lua::set_userthread_hook`].

#![allow(non_camel_case_types, non_snake_case, clippy::missing_safety_doc)]

use std::ffi::{c_char, c_int, c_void, CStr};

use crate::state::{active_backend, Backend};
use luaur_vm::type_aliases::lua_state::lua_State as LuaurState;

pub use mlua_c::ffi::{
    lua_Callbacks, lua_CFunction, lua_Continuation, lua_Debug, lua_Integer, lua_Number,
    lua_RsCallHook, lua_State, lua_Unsigned, LUA_CONOR, LUA_CORUN, LUA_GCCOUNT, LUA_GCSTEP,
    LUA_GLOBALSINDEX, LUA_MINSTACK, LUA_MULTRET, LUA_OK, LUA_REGISTRYINDEX, LUA_TBOOLEAN,
    LUA_TBUFFER, LUA_TFUNCTION, LUA_TINTEGER, LUA_TLIGHTUSERDATA, LUA_TNIL, LUA_TNONE,
    LUA_TNUMBER, LUA_TSTRING, LUA_TTABLE, LUA_TTHREAD, LUA_TUSERDATA, LUA_TVECTOR,
};

#[inline(always)]
unsafe fn ls(l: *mut lua_State) -> *mut LuaurState {
    l.cast()
}

#[inline(always)]
pub const fn lua_upvalueindex(i: c_int) -> c_int {
    LUA_GLOBALSINDEX - i
}


// Macro taking `(L: *mut lua_State, ...)` first so arguments after `L` can be
// forwarded directly after casting `L`.
macro_rules! api {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)? => $luaur_path:expr;)*) => {
        $(
            #[inline(always)]
            pub unsafe fn $name(L: *mut lua_State $(, $arg: $ty)* ) $(-> $ret)? {
                if active_backend() == Backend::Mlua {
                    unsafe { mlua_c::ffi::$name(L $(, $arg)*) }
                } else {
                    unsafe { $luaur_path(ls(L) $(, $arg)*) }
                }
            }
        )*
    };
}

use luaur_vm::functions::{
    lua_call::lua_call as l_call,
    lua_checkstack::lua_checkstack as l_checkstack,
    lua_concat::lua_concat as l_concat,
    lua_costatus::lua_costatus as l_costatus,
    lua_createtable::lua_createtable as l_createtable,
    lua_error::lua_error as l_error,
    lua_gc::lua_gc as l_gc,
    lua_getfenv::lua_getfenv as l_getfenv,
    lua_getfield::lua_getfield as l_getfield,
    lua_getmetatable::lua_getmetatable as l_getmetatable,
    lua_getthreaddata::lua_getthreaddata as l_getthreaddata,
    lua_gettop::lua_gettop as l_gettop,
    lua_getupvalue::lua_getupvalue as l_getupvalue,
    lua_getuserdatametatable::lua_getuserdatametatable as l_getuserdatametatable,
    lua_insert::lua_insert as l_insert,
    lua_iscfunction::lua_iscfunction as l_iscfunction,
    lua_l_checklstring::lua_l_checklstring as l_checklstring,
    lua_l_typename::lua_l_typename as l_ltypename,
    lua_l_where::lua_l_where as l_lwhere,
    lua_mainthread::lua_mainthread as l_mainthread,
    lua_namecallatom::lua_namecallatom as l_namecallatom,
    lua_newuserdatataggedwithmetatable::lua_newuserdatataggedwithmetatable as l_newud_mt,
    lua_objlen::lua_objlen as l_objlen,
    lua_pcall::lua_pcall as l_pcall,
    lua_pushboolean::lua_pushboolean as l_pushboolean,
    lua_pushinteger::lua_pushinteger as l_pushinteger,
    lua_pushlightuserdatatagged::lua_pushlightuserdatatagged as l_pushlightud,
    lua_pushlstring::lua_pushlstring as l_pushlstring_,
    lua_pushnil::lua_pushnil as l_pushnil,
    lua_pushnumber::lua_pushnumber as l_pushnumber,
    lua_pushstring::lua_pushstring as l_pushstring_,
    lua_pushvalue::lua_pushvalue as l_pushvalue,
    lua_pushvector_lapi::lua_pushvector_lua_state_f32_f32_f32_f32 as l_pushvector4,
    lua_rawcheckstack::lua_rawcheckstack as l_rawcheckstack,
    lua_rawequal::lua_rawequal as l_rawequal,
    lua_rawget::lua_rawget as l_rawget,
    lua_rawgeti::lua_rawgeti as l_rawgeti,
    lua_rawset::lua_rawset as l_rawset,
    lua_rawseti::lua_rawseti as l_rawseti,
    lua_remove::lua_remove as l_remove,
    lua_replace::lua_replace as l_replace,
    lua_setmemcat::lua_setmemcat as l_setmemcat,
    lua_setthreaddata::lua_setthreaddata as l_setthreaddata,
    lua_settop::lua_settop as l_settop,
    lua_setupvalue::lua_setupvalue as l_setupvalue,
    lua_setuserdatametatable::lua_setuserdatametatable as l_setudmt,
    lua_status::lua_status as l_status,
    lua_toboolean::lua_toboolean as l_toboolean,
    lua_tolstring::lua_tolstring as l_tolstring,
    lua_tonumberx::lua_tonumberx as l_tonumberx,
    lua_tostringatom::lua_tostringatom as l_tostringatom,
    lua_tothread::lua_tothread as l_tothread,
    lua_touserdata::lua_touserdata as l_touserdata,
    lua_touserdatatagged::lua_touserdatatagged as l_touserdatatagged,
    lua_tovector::lua_tovector as l_tovector,
    lua_type::lua_type as l_type,
    lua_userdatatag::lua_userdatatag as l_userdatatag,
    lua_xmove::lua_xmove as l_xmove,
    lua_xpush::lua_xpush as l_xpush,
};

api! {
    fn lua_call(nargs: c_int, nresults: c_int) => l_call;
    fn lua_checkstack(sz: c_int) -> c_int => l_checkstack;
    fn lua_concat(n: c_int) => l_concat;
    fn lua_costatus(co: *mut lua_State) -> c_int => |l: *mut LuaurState, co: *mut lua_State| l_costatus(l, co.cast());
    fn lua_createtable(narr: c_int, nrec: c_int) => l_createtable;
    fn lua_error() -> ! => l_error;
    fn lua_gc(what: c_int, data: c_int) -> c_int => l_gc;
    fn lua_getfenv(idx: c_int) => l_getfenv;
    fn lua_getmetatable(objindex: c_int) -> c_int => l_getmetatable;
    fn lua_getthreaddata() -> *mut c_void => l_getthreaddata;
    fn lua_gettop() -> c_int => l_gettop;
    fn lua_getupvalue(funcindex: c_int, n: c_int) -> *const c_char => l_getupvalue;
    fn lua_getuserdatametatable(tag: c_int) => l_getuserdatametatable;
    fn lua_insert(idx: c_int) => l_insert;
    fn lua_iscfunction(idx: c_int) -> c_int => l_iscfunction;
    fn lua_mainthread() -> *mut lua_State => |l: *mut LuaurState| l_mainthread(l).cast();
    fn lua_namecallatom(atom: *mut c_int) -> *const c_char => l_namecallatom;
    fn lua_newuserdatataggedwithmetatable(sz: usize, tag: c_int) -> *mut c_void => l_newud_mt;
    fn lua_pcall(nargs: c_int, nresults: c_int, errfunc: c_int) -> c_int => l_pcall;
    fn lua_pushboolean(b: c_int) => l_pushboolean;
    fn lua_pushnil() => l_pushnil;
    fn lua_pushnumber(n: lua_Number) => l_pushnumber;
    fn lua_pushvalue(idx: c_int) => l_pushvalue;
    fn lua_rawcheckstack(sz: c_int) => l_rawcheckstack;
    fn lua_rawequal(idx1: c_int, idx2: c_int) -> c_int => l_rawequal;
    fn lua_rawget(idx: c_int) -> c_int => l_rawget;
    fn lua_rawset(idx: c_int) => l_rawset;
    fn lua_remove(idx: c_int) => l_remove;
    fn lua_replace(idx: c_int) => l_replace;
    fn lua_setmemcat(category: c_int) => l_setmemcat;
    fn lua_setthreaddata(data: *mut c_void) => l_setthreaddata;
    fn lua_settop(idx: c_int) => l_settop;
    fn lua_setupvalue(funcindex: c_int, n: c_int) -> *const c_char => l_setupvalue;
    fn lua_setuserdatametatable(tag: c_int) => l_setudmt;
    fn lua_status() -> c_int => l_status;
    fn lua_toboolean(idx: c_int) -> c_int => l_toboolean;
    fn lua_tolstring(idx: c_int, len: *mut usize) -> *const c_char => l_tolstring;
    fn lua_tonumberx(idx: c_int, isnum: *mut c_int) -> lua_Number => l_tonumberx;
    fn lua_tostringatom(idx: c_int, atom: *mut c_int) -> *const c_char => l_tostringatom;
    fn lua_tothread(idx: c_int) -> *mut lua_State => |l: *mut LuaurState, idx: c_int| l_tothread(l, idx).cast();
    fn lua_touserdata(idx: c_int) -> *mut c_void => l_touserdata;
    fn lua_touserdatatagged(idx: c_int, tag: c_int) -> *mut c_void => l_touserdatatagged;
    fn lua_tovector(idx: c_int) -> *const f32 => l_tovector;
    fn lua_type(idx: c_int) -> c_int => l_type;
    fn lua_userdatatag(idx: c_int) -> c_int => l_userdatatag;
    fn luaL_checklstring(narg: c_int, len: *mut usize) -> *const c_char => l_checklstring;
    fn luaL_typename(idx: c_int) -> *const c_char => l_ltypename;
    fn luaL_where(level: c_int) => l_lwhere;
}

#[inline(always)]
pub unsafe fn lua_istable(L: *mut lua_State, idx: c_int) -> c_int {
    (lua_type(L, idx) == LUA_TTABLE) as c_int
}

#[inline(always)]
pub unsafe fn lua_pop(L: *mut lua_State, n: c_int) {
    lua_settop(L, -n - 1)
}

#[inline(always)]
pub unsafe fn lua_tonumber(L: *mut lua_State, idx: c_int) -> lua_Number {
    lua_tonumberx(L, idx, std::ptr::null_mut())
}

#[inline(always)]
pub unsafe fn lua_pushinteger(L: *mut lua_State, i: lua_Integer) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushinteger(L, i) }
    } else {
        unsafe { l_pushinteger(ls(L), i as c_int) }
    }
}

#[inline(always)]
pub unsafe fn lua_tointegerx(L: *mut lua_State, idx: c_int, isnum: *mut c_int) -> lua_Integer {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_tointegerx(L, idx, isnum) }
    } else {
        let mut ok = 0;
        let n = unsafe { l_tonumberx(ls(L), idx, &mut ok) };
        let n_int = n as lua_Integer;
        if ok != 0
            && n >= lua_Integer::MIN as lua_Number
            && n < -(lua_Integer::MIN as lua_Number)
            && n == n_int as lua_Number
        {
            if !isnum.is_null() {
                unsafe { *isnum = 1 };
            }
            return n_int;
        }
        if !isnum.is_null() {
            unsafe { *isnum = 0 };
        }
        0
    }
}

#[inline(always)]
pub unsafe fn lua_pushlightuserdata(L: *mut lua_State, p: *mut c_void) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushlightuserdata(L, p) }
    } else {
        unsafe { l_pushlightud(ls(L), p, 0) }
    }
}

#[inline(always)]
pub unsafe fn lua_pushvector(L: *mut lua_State, x: f32, y: f32, z: f32) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushvector(L, x, y, z) }
    } else {
        unsafe { l_pushvector4(ls(L), x, y, z, 0.0) }
    }
}

#[inline(always)]
pub unsafe fn lua_pushlstring(L: *mut lua_State, s: *const c_char, len: usize) -> *const c_char {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushlstring(L, s, len) }
    } else {
        unsafe {
            if len == 0 {
                l_pushlstring_(ls(L), c"".as_ptr(), 0);
            } else {
                l_pushlstring_(ls(L), s, len);
            }
            l_tolstring(ls(L), -1, std::ptr::null_mut())
        }
    }
}

#[inline(always)]
pub unsafe fn lua_pushstring(L: *mut lua_State, s: *const c_char) -> *const c_char {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushstring(L, s) }
    } else {
        unsafe {
            if s.is_null() {
                l_pushnil(ls(L));
                return std::ptr::null();
            }
            l_pushstring_(ls(L), s);
            l_tolstring(ls(L), -1, std::ptr::null_mut())
        }
    }
}

#[inline(always)]
pub unsafe fn lua_objlen(L: *mut lua_State, idx: c_int) -> usize {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_objlen(L, idx) }
    } else {
        unsafe { l_objlen(ls(L), idx) as usize }
    }
}

#[inline(always)]
pub unsafe fn lua_rawgeti(L: *mut lua_State, idx: c_int, n: lua_Integer) -> c_int {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rawgeti(L, idx, n) }
    } else {
        unsafe { l_rawgeti(ls(L), idx, n as c_int) }
    }
}

#[inline(always)]
pub unsafe fn lua_rawseti(L: *mut lua_State, idx: c_int, n: lua_Integer) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rawseti(L, idx, n) }
    } else {
        unsafe { l_rawseti(ls(L), idx, n as c_int) }
    }
}

#[inline(always)]
pub unsafe fn lua_xmove(from: *mut lua_State, to: *mut lua_State, n: c_int) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_xmove(from, to, n) }
    } else {
        unsafe { l_xmove(from.cast(), to.cast(), n) }
    }
}

#[inline(always)]
pub unsafe fn lua_xpush(from: *mut lua_State, to: *mut lua_State, idx: c_int) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_xpush(from, to, idx) }
    } else {
        unsafe { l_xpush(from.cast(), to.cast(), idx) }
    }
}

#[inline(always)]
pub unsafe fn luaL_checkstack(L: *mut lua_State, sz: c_int, msg: *const c_char) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_checkstack(L, sz, msg) }
    } else {
        let s = if msg.is_null() {
            std::borrow::Cow::Borrowed("stack overflow")
        } else {
            unsafe { CStr::from_ptr(msg) }.to_string_lossy()
        };
        unsafe { luaur_vm::functions::lua_l_checkstack::lua_l_checkstack(ls(L), sz, &s) }
    }
}

#[inline(always)]
pub unsafe fn luaL_typeerror(L: *mut lua_State, narg: c_int, tname: *const c_char) -> ! {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_typeerror(L, narg, tname) }
    } else {
        let s = unsafe { CStr::from_ptr(tname) }.to_string_lossy();
        unsafe { luaur_vm::functions::lua_l_typeerror_l::lua_l_typeerror_l(ls(L), narg, &s) }
    }
}

/// Copies `luaur-vm`'s `LuaDebug` (no `protoid`/`bytecodeid`) field-by-field into
/// `mlua-sys`'s `lua_Debug`.
pub unsafe fn lua_getinfo(
    L: *mut lua_State,
    level: c_int,
    what: *const c_char,
    ar: *mut lua_Debug,
) -> c_int {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_getinfo(L, level, what, ar) }
    } else {
        let mut lar = unsafe { std::mem::zeroed::<luaur_vm::records::lua_debug::LuaDebug>() };
        let rc = unsafe {
            luaur_vm::functions::lua_getinfo::lua_getinfo(ls(L), level, what, &mut lar)
        };
        if rc != 0 && !ar.is_null() {
            unsafe {
                std::ptr::write_bytes(ar, 0, 1);
                (*ar).name = lar.name;
                (*ar).what = lar.what;
                (*ar).source = lar.source;
                (*ar).short_src = lar.short_src;
                (*ar).linedefined = lar.linedefined;
                (*ar).currentline = lar.currentline;
                (*ar).nupvals = lar.nupvals;
                (*ar).nparams = lar.nparams;
                (*ar).isvararg = lar.isvararg;
                (*ar).userdata = lar.userdata;
                (*ar).ssbuf = lar.ssbuf;
            }
        }
        rc
    }
}

// ------------------------------------------------------- C closure bridging

unsafe fn c_shim<const N: c_int>(l: *mut LuaurState) -> c_int {
    let _bg = crate::state::BackendGuard::enter(Backend::Luaur);
    let _sg = unsafe { luaur_rt::enter_raw_state(l) };
    let up = lua_upvalueindex(N + 1);
    let p = unsafe { l_touserdata(l, up) };
    let f: lua_CFunction = unsafe { std::mem::transmute(p) };
    unsafe { f(l.cast()) }
}

type LuaurCFunction = luaur_vm::type_aliases::lua_c_function::lua_CFunction;

static C_SHIMS: [LuaurCFunction; 17] = [
    Some(c_shim::<0>),
    Some(c_shim::<1>),
    Some(c_shim::<2>),
    Some(c_shim::<3>),
    Some(c_shim::<4>),
    Some(c_shim::<5>),
    Some(c_shim::<6>),
    Some(c_shim::<7>),
    Some(c_shim::<8>),
    Some(c_shim::<9>),
    Some(c_shim::<10>),
    Some(c_shim::<11>),
    Some(c_shim::<12>),
    Some(c_shim::<13>),
    Some(c_shim::<14>),
    Some(c_shim::<15>),
    Some(c_shim::<16>),
];

pub unsafe fn lua_pushcclosurek(
    L: *mut lua_State,
    f: lua_CFunction,
    debugname: *const c_char,
    nup: c_int,
    cont: Option<lua_Continuation>,
) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushcclosurek(L, f, debugname, nup, cont) }
    } else {
        assert!(cont.is_none(), "luaur continuations are not bridged");
        let idx = usize::try_from(nup).expect("negative upvalue count");
        assert!(idx < C_SHIMS.len(), "upvalue count exceeds bridged maximum");
        unsafe {
            l_pushlightud(ls(L), f as *mut c_void, 0);
            luaur_vm::functions::lua_pushcclosurek::lua_pushcclosurek(
                ls(L),
                C_SHIMS[idx],
                debugname,
                nup + 1,
                None,
            );
        }
    }
}

// -------------------------------------- rustudio custom C++ Luau extensions

#[inline(always)]
pub unsafe fn lua_rawgetfield(L: *mut lua_State, idx: c_int, k: *const c_char) -> c_int {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rawgetfield(L, idx, k) }
    } else {
        unsafe {
            let tidx = if idx > 0 || idx <= LUA_REGISTRYINDEX { idx } else { idx - 1 };
            l_pushstring_(ls(L), k);
            l_rawget(ls(L), tidx)
        }
    }
}

#[inline(always)]
pub unsafe fn lua_pcallyieldable(
    L: *mut lua_State,
    nargs: c_int,
    nresults: c_int,
    errfunc: c_int,
) -> c_int {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pcallyieldable(L, nargs, nresults, errfunc) }
    } else {
        unsafe { l_pcall(ls(L), nargs, nresults, errfunc) }
    }
}

#[inline(always)]
pub unsafe fn lua_totalbytes(L: *mut lua_State, category: c_int) -> usize {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_totalbytes(L, category) }
    } else {
        let _ = category;
        unsafe {
            (l_gc(ls(L), mlua_c::ffi::LUA_GCCOUNT, 0) as usize) * 1024
                + l_gc(ls(L), mlua_c::ffi::LUA_GCCOUNTB, 0) as usize
        }
    }
}

#[inline(always)]
pub unsafe fn lua_setpointerencodekey(L: *mut lua_State, a: u64, b: u64, c: u64, d: u64) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_setpointerencodekey(L, a, b, c, d) }
    }
}

#[inline(always)]
pub unsafe fn lua_singlestep(L: *mut lua_State, enabled: c_int) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_singlestep(L, enabled) }
    }
}

#[inline(always)]
pub unsafe fn lua_stackdepth(L: *mut lua_State) -> c_int {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_stackdepth(L) }
    } else {
        let mut depth = 0;
        let mut ar = unsafe { std::mem::zeroed::<luaur_vm::records::lua_debug::LuaDebug>() };
        while unsafe {
            luaur_vm::functions::lua_getinfo::lua_getinfo(ls(L), depth, c"".as_ptr(), &mut ar)
        } != 0
        {
            depth += 1;
        }
        depth
    }
}

#[inline(always)]
pub unsafe fn lua_rs_callname(L: *mut lua_State, level: c_int) -> *const c_char {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rs_callname(L, level) }
    } else {
        std::ptr::null()
    }
}

#[inline(always)]
pub unsafe fn lua_rs_setcallhook(hook: Option<lua_RsCallHook>) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rs_setcallhook(hook) }
    }
}

#[inline(always)]
pub unsafe fn luaL_traceback_(
    L: *mut lua_State,
    L1: *mut lua_State,
    msg: *const c_char,
    level: c_int,
) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_traceback_(L, L1, msg, level) }
    } else {
        let _ = (L1, level);
        unsafe {
            if !msg.is_null() {
                l_pushstring_(ls(L), msg);
            } else {
                l_pushlstring_(ls(L), c"".as_ptr(), 0);
            }
            let tb = luaur_vm::functions::lua_debugtrace::lua_debugtrace(ls(L));
            l_pushstring_(ls(L), c"\nstack traceback:".as_ptr());
            if !tb.is_null() {
                l_pushstring_(ls(L), tb);
            }
            l_concat(ls(L), if !tb.is_null() { 3 } else { 2 });
        }
    }
}

#[inline(always)]
pub unsafe fn luaL_traceback(
    L: *mut lua_State,
    L1: *mut lua_State,
    msg: *const c_char,
    level: c_int,
) {
    if active_backend() == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_traceback(L, L1, msg, level) }
    } else {
        unsafe { luaL_traceback_(L, L1, msg, level) }
    }
}

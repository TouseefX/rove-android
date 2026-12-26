//! Dual-backend raw Luau C API.
//!
//! Signatures match `mlua::ffi` (`mlua-sys` Luau). Every state-taking entry
//! point routes through [`backend_of`]: inside `luaur` execution the active
//! backend guard short-circuits, and outside any guard (default `Mlua`) the
//! live `luaur` owner table identifies `luaur` states. Raw calls made outside
//! `exec_raw` (e.g. RAII guards in `Drop` such as `security::with_main_identity`)
//! therefore reach the VM that owns `L`, never C++ Luau on a `luaur` state:
//! C++ Luau's `lua_State` has an extra `finalizers` field before `userdata`, so
//! calling `mlua_c::ffi::lua_setthreaddata` on a `luaur` state writes at +144 —
//! which on `luaur` is `LG::g.strt.hash`, corrupting the string table.
//!
//! `lua_Callbacks` is intentionally *not* cast across backends (Luau 745 added
//! fields and uses `extern "C-unwind"`); VM-level hooks go through
//! [`crate::Lua::interrupt_slot_ptr`] and [`crate::Lua::set_userthread_hook`].

#![allow(non_camel_case_types, non_snake_case, clippy::missing_safety_doc)]

use std::ffi::{c_char, c_int, c_void, CStr};

use crate::state::{active_backend, Backend};
use luaur_vm::type_aliases::lua_state::lua_State as LuaurState;

pub use mlua_c::ffi::{
    lua_Callbacks, lua_CFunction, lua_Continuation, lua_Debug, lua_Destructor, lua_Integer,
    lua_Number,
    lua_RsCallHook, lua_State, lua_Unsigned, LUA_CONOR, LUA_CORUN, LUA_COSUS, LUA_ERRERR,
    LUA_ERRMEM, LUA_ERRRUN, LUA_ERRSYNTAX, LUA_GCCOUNT, LUA_GCSETGOAL, LUA_GCSTEP,
    LUA_GLOBALSINDEX, LUA_MINSTACK, LUA_MULTRET, LUA_OK, LUA_REGISTRYINDEX, LUA_TBOOLEAN,
    LUA_TBUFFER, LUA_TFUNCTION, LUA_TINTEGER, LUA_TLIGHTUSERDATA, LUA_TNIL, LUA_TNONE,
    LUA_TNUMBER, LUA_TSTRING, LUA_TTABLE, LUA_TTHREAD, LUA_TUSERDATA, LUA_TVECTOR, LUA_YIELD,
};

/// Number of registered userdata tags (identical on both backends).
pub const LUA_UTAG_LIMIT: c_int = 128;

/// Max Lua stack slots (mlua-sys vendored-build values; facade consts
/// are mlua-numbered like `LUA_GLOBALSINDEX`, derived here so they
/// always agree with the re-exported pseudo-indices).
pub const LUAI_MAXCSTACK: c_int = 1_000_000;
pub const LUAI_MAXHOSTCSTACK: c_int = -LUA_GLOBALSINDEX - 2002;

/// Backend owning `L`, checked against live `luaur` states on this thread
/// (exact even when both backends are live in one process).
#[inline]
pub unsafe fn backend_of(L: *mut lua_State) -> Backend {
    if active_backend() == Backend::Luaur || unsafe { luaur_rt::is_luaur_state(L.cast()) } {
        Backend::Luaur
    } else {
        Backend::Mlua
    }
}

/// Enters the backend of a raw `lua_State` at a VM-invoked hook boundary
/// (e.g. a raw interrupt proc installed straight into `lua_Callbacks`).
pub fn enter_raw_hook(L: *mut lua_State) -> crate::BackendGuard {
    let b = unsafe { backend_of(L) };
    crate::BackendGuard::enter(b)
}

#[inline(always)]
unsafe fn ls(l: *mut lua_State) -> *mut LuaurState {
    l.cast()
}

#[inline(always)]
pub const fn lua_upvalueindex(i: c_int) -> c_int {
    LUA_GLOBALSINDEX - i
}

/// `mlua-sys` builds C++ Luau with `LUAI_MAXCSTACK = 1_000_000`
/// (`LUA_GLOBALSINDEX = -1_002_002`), while `luaur` uses `LUAI_MAXCSTACK = 8_000`
/// (`LUA_GLOBALSINDEX = -10_002`). Every pseudo-index (`LUA_REGISTRYINDEX`,
/// `LUA_ENVIRONINDEX`, `LUA_GLOBALSINDEX`, `lua_upvalueindex(i)`) differs by
/// exactly that delta, so shift pseudo-indices into luaur's space before calling
/// any `luaur-vm` function that resolves indices through `index2addr`.
#[inline(always)]
const fn l_idx(idx: c_int) -> c_int {
    if idx <= LUA_REGISTRYINDEX {
        idx - LUA_REGISTRYINDEX + luaur_vm::macros::lua_registryindex::LUA_REGISTRYINDEX
    } else {
        idx
    }
}

macro_rules! map_idx {
    (idx $v:ident) => { l_idx($v) };
    (funcindex $v:ident) => { l_idx($v) };
    (objindex $v:ident) => { l_idx($v) };
    ($other:ident $v:ident) => { $v };
}


// Macro taking `(L: *mut lua_State, ...)` first so arguments after `L` can be
// forwarded directly after casting `L`.
macro_rules! api {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)? => $luaur_path:expr;)*) => {
        $(
            #[inline(always)]
            pub unsafe fn $name(L: *mut lua_State $(, $arg: $ty)* ) $(-> $ret)? {
                if unsafe { backend_of(L) } == Backend::Mlua {
                    unsafe { mlua_c::ffi::$name(L $(, $arg)*) }
                } else {
                    unsafe { $luaur_path(ls(L) $(, map_idx!($arg $arg))*) }
                }
            }
        )*
    };
}

use luaur_vm::functions::{
    lua_absindex::lua_absindex as l_absindex,
    lua_breakpoint::lua_breakpoint as l_breakpoint,
    lua_call::lua_call as l_call,
    lua_checkstack::lua_checkstack as l_checkstack,
    lua_clonefunction::lua_clonefunction as l_clonefunction,
    lua_concat::lua_concat as l_concat,
    lua_costatus::lua_costatus as l_costatus,
    lua_createtable::lua_createtable as l_createtable,
    lua_error::lua_error as l_error,
    lua_gc::lua_gc as l_gc,
    lua_getfenv::lua_getfenv as l_getfenv,
    lua_getfield::lua_getfield as l_getfield,
    lua_getmetatable::lua_getmetatable as l_getmetatable,
    lua_gettable::lua_gettable as l_gettable,
    lua_getthreaddata::lua_getthreaddata as l_getthreaddata,
    lua_gettop::lua_gettop as l_gettop,
    lua_getupvalue::lua_getupvalue as l_getupvalue,
    lua_getuserdatadtor::lua_getuserdatadtor as l_getuserdatadtor,
    lua_getuserdatametatable::lua_getuserdatametatable as l_getuserdatametatable,
    lua_insert::lua_insert as l_insert,
    lua_iscfunction::lua_iscfunction as l_iscfunction,
    lua_isnumber::lua_isnumber as l_isnumber,
    lua_isyieldable::lua_isyieldable as l_isyieldable,
    lua_l_checklstring::lua_l_checklstring as l_checklstring,
    lua_l_getmetafield::lua_l_getmetafield as l_l_getmetafield,
    lua_l_tolstring::lua_l_tolstring as l_l_tolstring,
    lua_l_typename::lua_l_typename as l_ltypename,
    lua_l_where::lua_l_where as l_lwhere,
    lua_mainthread::lua_mainthread as l_mainthread,
    lua_namecallatom::lua_namecallatom as l_namecallatom,
    lua_newbuffer::lua_newbuffer as l_newbuffer,
    lua_newthread::lua_newthread as l_newthread,
    lua_newuserdatadtor::lua_newuserdatadtor as l_newuserdatadtor,
    lua_newuserdatatagged::lua_newuserdatatagged as l_newuserdatatagged,
    lua_newuserdatataggedwithmetatable::lua_newuserdatataggedwithmetatable as l_newud_mt,
    lua_next::lua_next as l_next,
    lua_objlen::lua_objlen as l_objlen,
    lua_pcall::lua_pcall as l_pcall,
    lua_pushboolean::lua_pushboolean as l_pushboolean,
    lua_pushinteger::lua_pushinteger as l_pushinteger,
    lua_pushlightuserdatatagged::lua_pushlightuserdatatagged as l_pushlightud,
    lua_pushlstring::lua_pushlstring as l_pushlstring_,
    lua_pushnil::lua_pushnil as l_pushnil,
    lua_pushnumber::lua_pushnumber as l_pushnumber,
    lua_pushstring::lua_pushstring as l_pushstring_,
    lua_pushthread::lua_pushthread as l_pushthread,
    lua_pushvalue::lua_pushvalue as l_pushvalue,
    lua_pushvector_lapi::lua_pushvector_lua_state_f32_f32_f32_f32 as l_pushvector4,
    lua_rawcheckstack::lua_rawcheckstack as l_rawcheckstack,
    lua_rawequal::lua_rawequal as l_rawequal,
    lua_rawget::lua_rawget as l_rawget,
    lua_rawgeti::lua_rawgeti as l_rawgeti,
    lua_rawset::lua_rawset as l_rawset,
    lua_rawsetfield::lua_rawsetfield as l_rawsetfield,
    lua_rawseti::lua_rawseti as l_rawseti,
    lua_remove::lua_remove as l_remove,
    lua_replace::lua_replace as l_replace,
    lua_resume::lua_resume as l_resume,
    lua_setfenv::lua_setfenv as l_setfenv,
    lua_setfield::lua_setfield as l_setfield,
    lua_setmemcat::lua_setmemcat as l_setmemcat,
    lua_setmetatable::lua_setmetatable as l_setmetatable,
    lua_setreadonly::lua_setreadonly as l_setreadonly,
    lua_setsafeenv::lua_setsafeenv as l_setsafeenv,
    lua_setthreaddata::lua_setthreaddata as l_setthreaddata,
    lua_settop::lua_settop as l_settop,
    lua_setupvalue::lua_setupvalue as l_setupvalue,
    lua_setuserdatadtor::lua_setuserdatadtor as l_setuserdatadtor,
    lua_setuserdatametatable::lua_setuserdatametatable as l_setudmt,
    lua_status::lua_status as l_status,
    lua_toboolean::lua_toboolean as l_toboolean,
    lua_tobuffer::lua_tobuffer as l_tobuffer,
    lua_tocfunction::lua_tocfunction as l_tocfunction,
    lua_tolightuserdata::lua_tolightuserdata as l_tolightuserdata,
    lua_tolstring::lua_tolstring as l_tolstring,
    lua_tonumberx::lua_tonumberx as l_tonumberx,
    lua_topointer::lua_topointer as l_topointer,
    lua_tostringatom::lua_tostringatom as l_tostringatom,
    lua_tothread::lua_tothread as l_tothread,
    lua_touserdata::lua_touserdata as l_touserdata,
    lua_touserdatatagged::lua_touserdatatagged as l_touserdatatagged,
    lua_tovector::lua_tovector as l_tovector,
    lua_type::lua_type as l_type,
    lua_typename::lua_typename as l_typename,
    lua_userdatatag::lua_userdatatag as l_userdatatag,
    lua_xmove::lua_xmove as l_xmove,
    lua_xpush::lua_xpush as l_xpush,
    lua_yield::lua_yield as l_yield,
};

api! {
    fn lua_call(nargs: c_int, nresults: c_int) => l_call;
    fn lua_checkstack(sz: c_int) -> c_int => l_checkstack;
    fn lua_concat(n: c_int) => l_concat;
    fn lua_costatus(co: *mut lua_State) -> c_int => |l: *mut LuaurState, co: *mut lua_State| l_costatus(l, co.cast());
    fn lua_createtable(narr: c_int, nrec: c_int) => l_createtable;
    fn lua_error() -> ! => l_error;
    fn lua_breakpoint(funcindex: c_int, line: c_int, enabled: c_int) -> c_int => l_breakpoint;
    fn lua_clonefunction(idx: c_int) => l_clonefunction;
    fn lua_gc(what: c_int, data: c_int) -> c_int => l_gc;
    fn lua_getfenv(idx: c_int) => l_getfenv;
    fn lua_getfield(idx: c_int, k: *const c_char) -> c_int => l_getfield;
    fn lua_absindex(idx: c_int) -> c_int => l_absindex;
    fn lua_gettable(idx: c_int) -> c_int => l_gettable;
    fn luaL_getmetafield(idx: c_int, event: *const c_char) -> c_int => l_l_getmetafield;
    fn luaL_tolstring(idx: c_int, len: *mut usize) -> *const c_char => l_l_tolstring;
    fn lua_getmetatable(objindex: c_int) -> c_int => l_getmetatable;
    fn lua_getthreaddata() -> *mut c_void => l_getthreaddata;
    fn lua_gettop() -> c_int => l_gettop;
    fn lua_getupvalue(funcindex: c_int, n: c_int) -> *const c_char => l_getupvalue;
    fn lua_getuserdatametatable(tag: c_int) => l_getuserdatametatable;
    fn lua_insert(idx: c_int) => l_insert;
    fn lua_isyieldable() -> c_int => l_isyieldable;
    fn lua_iscfunction(idx: c_int) -> c_int => l_iscfunction;
    fn lua_isnumber(idx: c_int) -> c_int => l_isnumber;
    fn lua_mainthread() -> *mut lua_State => |l: *mut LuaurState| l_mainthread(l).cast();
    fn lua_namecallatom(atom: *mut c_int) -> *const c_char => l_namecallatom;
    fn lua_newbuffer(sz: usize) -> *mut c_void => l_newbuffer;
    fn lua_newthread() -> *mut lua_State => |l: *mut LuaurState| l_newthread(l).cast();
    fn lua_newuserdatatagged(sz: usize, tag: c_int) -> *mut c_void => l_newuserdatatagged;
    fn lua_next(idx: c_int) -> c_int => l_next;
    fn lua_newuserdatataggedwithmetatable(sz: usize, tag: c_int) -> *mut c_void => l_newud_mt;
    fn lua_pcall(nargs: c_int, nresults: c_int, errfunc: c_int) -> c_int => l_pcall;
    fn lua_pushboolean(b: c_int) => l_pushboolean;
    fn lua_pushnil() => l_pushnil;
    fn lua_pushnumber(n: lua_Number) => l_pushnumber;
    fn lua_pushthread() -> c_int => l_pushthread;
    fn lua_pushvalue(idx: c_int) => l_pushvalue;
    fn lua_rawcheckstack(sz: c_int) => l_rawcheckstack;
    fn lua_rawequal(idx1: c_int, idx2: c_int) -> c_int => |l: *mut LuaurState, a: c_int, b: c_int| l_rawequal(l, l_idx(a), l_idx(b));
    fn lua_rawget(idx: c_int) -> c_int => l_rawget;
    fn lua_rawset(idx: c_int) => l_rawset;
    fn lua_rawsetfield(idx: c_int, k: *const c_char) => l_rawsetfield;
    fn lua_remove(idx: c_int) => l_remove;
    fn lua_replace(idx: c_int) => l_replace;
    fn lua_setfenv(idx: c_int) -> c_int => l_setfenv;
    fn lua_setmetatable(objindex: c_int) -> c_int => l_setmetatable;
    fn lua_setreadonly(idx: c_int, enabled: c_int) => l_setreadonly;
    fn lua_setfield(idx: c_int, k: *const c_char) => l_setfield;
    fn lua_setsafeenv(idx: c_int, enabled: c_int) => l_setsafeenv;
    fn lua_setmemcat(category: c_int) => l_setmemcat;
    fn lua_setthreaddata(data: *mut c_void) => l_setthreaddata;
    fn lua_settop(top: c_int) => l_settop;
    fn lua_setupvalue(funcindex: c_int, n: c_int) -> *const c_char => l_setupvalue;
    fn lua_setuserdatametatable(tag: c_int) => l_setudmt;
    fn lua_status() -> c_int => l_status;
    fn lua_toboolean(idx: c_int) -> c_int => l_toboolean;
    fn lua_tobuffer(idx: c_int, len: *mut usize) -> *mut c_void => l_tobuffer;
    fn lua_tolightuserdata(idx: c_int) -> *mut c_void => l_tolightuserdata;
    fn lua_topointer(idx: c_int) -> *const c_void => l_topointer;
    fn lua_tolstring(idx: c_int, len: *mut usize) -> *const c_char => l_tolstring;
    fn lua_tonumberx(idx: c_int, isnum: *mut c_int) -> lua_Number => l_tonumberx;
    fn lua_tostringatom(idx: c_int, atom: *mut c_int) -> *const c_char => l_tostringatom;
    fn lua_tothread(idx: c_int) -> *mut lua_State => |l: *mut LuaurState, idx: c_int| l_tothread(l, idx).cast();
    fn lua_touserdata(idx: c_int) -> *mut c_void => l_touserdata;
    fn lua_touserdatatagged(idx: c_int, tag: c_int) -> *mut c_void => l_touserdatatagged;
    fn lua_tovector(idx: c_int) -> *const f32 => l_tovector;
    fn lua_type(idx: c_int) -> c_int => l_type;
    fn lua_typename(tp: c_int) -> *const c_char => l_typename;
    fn lua_yield(nresults: c_int) -> c_int => l_yield;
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
pub unsafe fn lua_isfunction(L: *mut lua_State, idx: c_int) -> c_int {
    (lua_type(L, idx) == LUA_TFUNCTION) as c_int
}

#[inline(always)]
pub unsafe fn lua_isthread(L: *mut lua_State, idx: c_int) -> c_int {
    (lua_type(L, idx) == LUA_TTHREAD) as c_int
}

#[inline(always)]
pub unsafe fn lua_isnoneornil(L: *mut lua_State, idx: c_int) -> c_int {
    (lua_type(L, idx) <= LUA_TNIL) as c_int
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
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushinteger(L, i) }
    } else {
        if let Ok(v) = c_int::try_from(i) {
            unsafe { l_pushinteger(ls(L), v) }
        } else {
            // luaur's `lua_pushinteger` takes `c_int`; preserve 64-bit integers
            // exactly as doubles outside the i32 range.
            unsafe { l_pushnumber(ls(L), i as lua_Number) }
        }
    }
}

#[inline(always)]
pub unsafe fn lua_tointegerx(L: *mut lua_State, idx: c_int, isnum: *mut c_int) -> lua_Integer {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_tointegerx(L, idx, isnum) }
    } else {
        let mut ok = 0;
        let n = unsafe { l_tonumberx(ls(L), l_idx(idx), &mut ok) };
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
pub unsafe fn lua_tointeger(L: *mut lua_State, idx: c_int) -> lua_Integer {
    lua_tointegerx(L, idx, std::ptr::null_mut())
}

#[inline(always)]
pub unsafe fn lua_pushlightuserdata(L: *mut lua_State, p: *mut c_void) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushlightuserdata(L, p) }
    } else {
        unsafe { l_pushlightud(ls(L), p, 0) }
    }
}

#[inline(always)]
pub unsafe fn lua_pushvector(L: *mut lua_State, x: f32, y: f32, z: f32) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushvector(L, x, y, z) }
    } else {
        unsafe { l_pushvector4(ls(L), x, y, z, 0.0) }
    }
}

#[inline(always)]
pub unsafe fn lua_pushlstring(L: *mut lua_State, s: *const c_char, len: usize) -> *const c_char {
    if unsafe { backend_of(L) } == Backend::Mlua {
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
    if unsafe { backend_of(L) } == Backend::Mlua {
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
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_objlen(L, idx) }
    } else {
        unsafe { l_objlen(ls(L), l_idx(idx)) as usize }
    }
}

#[inline(always)]
pub unsafe fn lua_rawgeti(L: *mut lua_State, idx: c_int, n: lua_Integer) -> c_int {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rawgeti(L, idx, n) }
    } else {
        unsafe { l_rawgeti(ls(L), l_idx(idx), n as c_int) }
    }
}

#[inline(always)]
pub unsafe fn lua_rawseti(L: *mut lua_State, idx: c_int, n: lua_Integer) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rawseti(L, idx, n) }
    } else {
        unsafe { l_rawseti(ls(L), l_idx(idx), n as c_int) }
    }
}

/// luaur's `lua_xmove`/`lua_xpush` omit lapi.cpp's `ensure_stack_impl(to, from, n)`
/// and `LUAU_ASSERT` (`int 3`) when `to` has no free C-frame slots; grow `to` first.
#[inline(always)]
unsafe fn ensure_xmove_stack(to: *mut LuaurState, from: *mut lua_State, n: c_int) {
    if n <= 0 {
        return;
    }
    let free = unsafe { (*(*to).ci).top.offset_from((*to).top) };
    if free < n as isize && unsafe { l_checkstack(to, n) } == 0 {
        unsafe {
            if l_checkstack(ls(from), 1) != 0 {
                let msg = c"stack overflow";
                l_pushlstring_(ls(from), msg.as_ptr(), msg.to_bytes().len());
            }
            l_error(ls(from));
        }
    }
}

#[inline(always)]
pub unsafe fn lua_xmove(from: *mut lua_State, to: *mut lua_State, n: c_int) {
    if unsafe { backend_of(from) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_xmove(from, to, n) }
    } else {
        unsafe {
            if from != to {
                ensure_xmove_stack(ls(to), from, n);
            }
            l_xmove(from.cast(), to.cast(), n);
        }
    }
}

#[inline(always)]
pub unsafe fn lua_xpush(from: *mut lua_State, to: *mut lua_State, idx: c_int) {
    if unsafe { backend_of(from) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_xpush(from, to, idx) }
    } else {
        unsafe {
            if from != to {
                ensure_xmove_stack(ls(to), from, 1);
            }
            l_xpush(from.cast(), to.cast(), l_idx(idx));
        }
    }
}

#[inline(always)]
pub unsafe fn luaL_checkstack(L: *mut lua_State, sz: c_int, msg: *const c_char) {
    if unsafe { backend_of(L) } == Backend::Mlua {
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
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_typeerror(L, narg, tname) }
    } else {
        let s = unsafe { CStr::from_ptr(tname) }.to_string_lossy();
        unsafe { luaur_vm::functions::lua_l_typeerror_l::lua_l_typeerror_l(ls(L), narg, &s) }
    }
}

#[inline(always)]
pub unsafe fn luaL_argerror(L: *mut lua_State, narg: c_int, extramsg: *const c_char) -> ! {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_argerror(L, narg, extramsg) }
    } else {
        let s = if extramsg.is_null() {
            std::borrow::Cow::Borrowed("")
        } else {
            unsafe { CStr::from_ptr(extramsg) }.to_string_lossy()
        };
        unsafe { luaur_vm::functions::lua_l_argerror_l::lua_l_argerror_l(ls(L), narg, &s) }
    }
}

#[inline(always)]
pub unsafe fn luaL_checktype(L: *mut lua_State, narg: c_int, ty: c_int) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_checktype(L, narg, ty) }
    } else {
        luaur_vm::functions::lua_l_checktype::lua_l_checktype(ls(L), narg, ty)
    }
}

#[inline(always)]
pub unsafe fn luaL_checkinteger_(L: *mut lua_State, narg: c_int) -> c_int {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_checkinteger_(L, narg) }
    } else {
        luaur_vm::functions::lua_l_checkinteger::lua_l_checkinteger(ls(L), narg)
    }
}

#[inline(always)]
pub unsafe fn luaL_optinteger_(L: *mut lua_State, narg: c_int, def: c_int) -> c_int {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_optinteger_(L, narg, def) }
    } else {
        luaur_vm::functions::lua_l_optinteger::lua_l_optinteger(ls(L), narg, def)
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
    if unsafe { backend_of(L) } == Backend::Mlua {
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
                if !what.is_null()
                    && unsafe { CStr::from_ptr(what) }.to_bytes().contains(&b'N')
                {
                    (*ar).userdata = unsafe { luaur_native_bit(ls(L), level) };
                }
            }
        }
        rc
    }
}

/// Reads `Closure::inner.l.p` through a raw pointer cast (no `ManuallyDrop`
/// `Deref` autoref on a raw-pointer deref: `dangerous_implicit_autorefs`).
#[inline(always)]
unsafe fn luaur_lclosure_proto(
    cl: *mut luaur_vm::records::closure::Closure,
) -> *mut luaur_vm::records::proto::Proto {
    let lp = std::ptr::addr_of!((*cl).inner.l)
        .cast::<luaur_vm::records::closure::LClosure>();
    unsafe { (*lp).p }
}

/// vendor/luau0-src ldebug.cpp 'N': `userdata = 1` when the frame's Proto has
/// native code (`execdata`), 0 when interpreted (or a C function).
unsafe fn luaur_native_bit(l: *mut LuaurState, level: c_int) -> *mut c_void {
    use luaur_vm::{clvalue, ttisfunction};
    unsafe {
        let p = if level < 0 {
            if (-level) as isize > (*l).top.offset_from((*l).base) {
                return std::ptr::null_mut();
            }
            let func = (*l).top.offset(level as isize);
            if !ttisfunction!(func) {
                return std::ptr::null_mut();
            }
            let cl = clvalue!(func);
            if (*cl).isC != 0 {
                std::ptr::null_mut()
            } else {
                luaur_lclosure_proto(cl)
            }
        } else if (level as isize) < (*l).ci.offset_from((*l).base_ci) {
            let ci = (*l).ci.offset(-(level as isize));
            let cl = clvalue!((*ci).func);
            if (*cl).isC != 0 {
                std::ptr::null_mut()
            } else if !(*ci).p.is_null() {
                (*ci).p
            } else {
                luaur_lclosure_proto(cl)
            }
        } else {
            std::ptr::null_mut()
        };
        (!p.is_null() && !(*p).execdata.is_null()) as usize as *mut c_void
    }
}

// ------------------------------------------------------- C closure bridging

unsafe fn c_shim<const N: c_int>(l: *mut LuaurState) -> c_int {
    let _bg = crate::state::BackendGuard::enter(Backend::Luaur);
    let _sg = unsafe { luaur_rt::enter_raw_state(l) };
    let up = lua_upvalueindex(N + 1);
    let p = unsafe { l_touserdata(l, l_idx(up)) };
    let f: lua_CFunction = unsafe { std::mem::transmute::<*mut c_void, lua_CFunction>(p) };
    unsafe { f(l.cast()) }
}

unsafe fn cont_shim<const N: c_int>(l: *mut LuaurState, status: c_int) -> c_int {
    let _bg = crate::state::BackendGuard::enter(Backend::Luaur);
    let _sg = unsafe { luaur_rt::enter_raw_state(l) };
    // Must run BEFORE `l_touserdata`: `index2addr` resolves upvalueindex through
    // `L->ci->func`, and luaur's `resume_handle` enters `cont` with `L->ci` still
    // on the inner frame that raised (so the upvalue lookup hit a Lua closure's
    // memory and jumped to null).
    unsafe { lua_cont_frame_ready(l.cast()) };
    let up = lua_upvalueindex(N + 2);
    let p = unsafe { l_touserdata(l, l_idx(up)) };
    let f: lua_Continuation = unsafe { std::mem::transmute::<*mut c_void, lua_Continuation>(p) };
    unsafe { f(l.cast(), status) }
}

type LuaurCFunction = luaur_vm::type_aliases::lua_c_function::lua_CFunction;
type LuaurContinuation = luaur_vm::type_aliases::lua_continuation::lua_Continuation;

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

static CONT_SHIMS: [LuaurContinuation; 17] = [
    Some(cont_shim::<0>),
    Some(cont_shim::<1>),
    Some(cont_shim::<2>),
    Some(cont_shim::<3>),
    Some(cont_shim::<4>),
    Some(cont_shim::<5>),
    Some(cont_shim::<6>),
    Some(cont_shim::<7>),
    Some(cont_shim::<8>),
    Some(cont_shim::<9>),
    Some(cont_shim::<10>),
    Some(cont_shim::<11>),
    Some(cont_shim::<12>),
    Some(cont_shim::<13>),
    Some(cont_shim::<14>),
    Some(cont_shim::<15>),
    Some(cont_shim::<16>),
];

/// C++ Luau interns C closure debug names as `TString`s (`luaS_new`), so callers
/// may pass a temporary buffer. `luaur` stores `CClosure.debugname` as a raw
/// `*const c_char` it never frees; intern one leaked `CStr` per distinct name so
/// temporary `CString`s (`named_c`, `name_function`) never dangle on `luaur`.
unsafe fn intern_debug_name(name: *const c_char) -> *const c_char {
    if name.is_null() || unsafe { *name } == 0 {
        return name;
    }
    static NAMES: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashSet<&'static CStr>>,
    > = std::sync::OnceLock::new();
    let c = unsafe { CStr::from_ptr(name) };
    let set = NAMES.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
    let mut set = set.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&existing) = set.get(c) {
        return existing.as_ptr();
    }
    let owned: &'static CStr = Box::leak(c.to_owned().into_boxed_c_str());
    set.insert(owned);
    owned.as_ptr()
}

/// Pushes a C function with no upvalues (mlua-sys `lua_pushcfunction`).
/// Underscore alias matching mlua-sys's `luaL_tolstring_`.
#[inline(always)]
pub unsafe fn luaL_tolstring_(L: *mut lua_State, idx: c_int, len: *mut usize) -> *const c_char {
    unsafe { luaL_tolstring(L, idx, len) }
}

/// Returns the state's Luau callbacks block, whose fields r-engine
/// writes its hooks into. The block layout is backend-specific: the
/// pointer is exact for mlua-backend states; for luaur states it is
/// cast across (the stage-2 call-site shim replaces direct writes).
pub unsafe fn lua_callbacks(L: *mut lua_State) -> *mut lua_Callbacks {
    if unsafe { backend_of(L) } == Backend::Mlua {
        mlua_c::ffi::lua_callbacks(L)
    } else {
        luaur_vm::functions::lua_callbacks::lua_callbacks(ls(L)).cast()
    }
}

/// Raises a formatted error (mlua-sys `luaL_error`); `fmt` follows C
/// `printf` conventions for any extra arguments.
///
/// # Safety
/// `fmt` must be a valid C string and any extra arguments must match
/// its conversion specifiers.
pub unsafe extern "C-unwind" fn luaL_error(L: *mut lua_State, fmt: *const c_char, _: ...) -> ! {
    if unsafe { backend_of(L) } == Backend::Mlua {
        mlua_c::ffi::luaL_error(L, fmt)
    } else {
        // luaur-vm's error formatter takes `fmt::Arguments`; r-engine's
        // call sites pass plain strings without conversions.
        luaur_vm::functions::lua_l_error_l::lua_l_error_l(ls(L), fmt, format_args!(""));
        unreachable!()
    }
}

#[inline]
pub unsafe fn lua_pushcfunction(L: *mut lua_State, f: lua_CFunction) {
    unsafe { lua_pushcclosurek(L, f, c"".as_ptr(), 0, None) }
}

/// Gets a global by name: `lua_getfield(L, LUA_GLOBALSINDEX, name)` on
/// either backend, routed through the facade `lua_getfield` so the
/// pseudo-index translation applies.
#[inline]
pub unsafe fn lua_getglobal(L: *mut lua_State, name: *const c_char) -> c_int {
    unsafe { lua_getfield(L, LUA_GLOBALSINDEX, name) }
}

/// Sets the process-wide error hook `lua_error` runs before raising the
/// value on top of the stack (r-engine's hook, mlua-sys). The luaur VM
/// has no equivalent hook; this records into the mlua-side atomic only.
pub fn lua_seterrorhook(hook: Option<unsafe extern "C-unwind" fn(L: *mut lua_State)>) {
    mlua_c::ffi::lua_seterrorhook(hook);
}

pub unsafe fn lua_pushcclosurek(
    L: *mut lua_State,
    f: lua_CFunction,
    debugname: *const c_char,
    nup: c_int,
    cont: Option<lua_Continuation>,
) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pushcclosurek(L, f, debugname, nup, cont) }
    } else {
        let idx = usize::try_from(nup).expect("negative upvalue count");
        assert!(idx < C_SHIMS.len(), "upvalue count exceeds bridged maximum");
        unsafe {
            // Extra trailing upvalues (nup + 1 = target fn, nup + 2 = target
            // continuation) leave user upvalues 1..=nup at their indices.
            l_pushlightud(ls(L), f as *mut c_void, 0);
            l_pushlightud(
                ls(L),
                cont.map_or(std::ptr::null_mut(), |c| c as *mut c_void),
                0,
            );
            luaur_vm::functions::lua_pushcclosurek::lua_pushcclosurek(
                ls(L),
                C_SHIMS[idx],
                intern_debug_name(debugname),
                nup + 2,
                if cont.is_some() { CONT_SHIMS[idx] } else { None },
            );
        }
    }
}

// -------------------------------------- rustudio custom C++ Luau extensions

#[inline(always)]
pub unsafe fn lua_rawgetfield(L: *mut lua_State, idx: c_int, k: *const c_char) -> c_int {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_rawgetfield(L, idx, k) }
    } else {
        unsafe {
            let tidx = l_idx(if idx > 0 || idx <= LUA_REGISTRYINDEX { idx } else { idx - 1 });
            l_pushstring_(ls(L), k);
            l_rawget(ls(L), tidx)
        }
    }
}

/// Restores the continuation's own `CallInfo` at the start of a C continuation
/// on `luaur`. Upstream `ldo.cpp` `resume_handle` sets `L->ci = ci` and runs
/// `luaF_close(L, ci->base)` *before* calling `cl->c.cont`, and `resume_continue`
/// clears `LUA_CALLINFO_HANDLE`. `luaur`'s `resume_handle` calls `cont` while
/// `L->ci` still points at the inner frame the error unwound past (making
/// `lua_gettop` count dead inner slots and `luau_poscall` pop the wrong frame),
/// and never closes those frames' open upvalues when `cont` raises. Both resume
/// paths set `L->base = ci->base` before `cont`, so the continuation frame is the
/// topmost frame with `ci->base == L->base`. No-op on mlua.
#[inline(always)]
pub unsafe fn lua_cont_frame_ready(L: *mut lua_State) {
    if unsafe { backend_of(L) } != Backend::Luaur {
        return;
    }
    unsafe {
        use luaur_vm::functions::lua_f_close::luaF_close;
        use luaur_vm::macros::lua_callinfo_handle::LUA_CALLINFO_HANDLE;

        let l = ls(L);
        let mut ci = (*l).ci;
        while ci > (*l).base_ci && (*ci).base != (*l).base {
            ci = ci.sub(1);
        }
        if ci > (*l).base_ci {
            (*l).ci = ci;
            (*ci).flags &= !(LUA_CALLINFO_HANDLE as u32);
            if !(*l).openupval.is_null() && (*(*l).openupval).v as usize >= (*ci).base as usize {
                luaF_close(l, (*ci).base);
            }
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
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_pcallyieldable(L, nargs, nresults, errfunc) }
    } else {
        if errfunc != 0 {
            return unsafe { l_pcall(ls(L), nargs, nresults, errfunc) };
        }
        unsafe {
            use luaur_vm::functions::lua_d_callint::lua_d_callint;
            use luaur_vm::functions::lua_d_pcall::luaD_pcall;
            use luaur_vm::functions::lua_isyieldable::lua_isyieldable;
            use luaur_vm::macros::c_call_yield::C_CALL_YIELD;
            use luaur_vm::macros::isyielded::isyielded;
            use luaur_vm::macros::lua_callinfo_handle::LUA_CALLINFO_HANDLE;
            use luaur_vm::records::closure::CClosure;
            use luaur_vm::type_aliases::stk_id::StkId;

            struct Ctx {
                func: StkId,
                nresults: c_int,
            }
            unsafe fn run(l: *mut LuaurState, ud: *mut c_void) {
                let ctx = &*(ud as *const Ctx);
                let prep = lua_isyieldable(l) != 0;
                lua_d_callint(l, ctx.func, ctx.nresults, prep);
            }

            let l = ls(L);
            let cl = luaur_vm::clvalue!((*(*l).ci).func);
            let c = core::ptr::addr_of!((*cl).inner.c).cast::<CClosure>();
            let Some(cont) = (*c).cont else {
                return l_pcall(l, nargs, nresults, errfunc);
            };
            (*(*l).ci).flags |= LUA_CALLINFO_HANDLE as u32;
            let mut ctx = Ctx {
                func: (*l).top.sub((nargs + 1) as usize),
                nresults,
            };
            let savedfunc = luaur_vm::savestack!(l, ctx.func);
            let status = luaD_pcall(
                l,
                Some(run),
                (&mut ctx as *mut Ctx).cast(),
                savedfunc,
                0,
            );
            luaur_vm::expandstacklimit!(l, (*l).top);
            if status == 0 && isyielded(l) {
                return C_CALL_YIELD;
            }
            (*(*l).ci).flags &= !(LUA_CALLINFO_HANDLE as u32);
            cont(l, status)
        }
    }
}

#[inline(always)]
pub unsafe fn lua_totalbytes(L: *mut lua_State, category: c_int) -> usize {
    if unsafe { backend_of(L) } == Backend::Mlua {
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
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_setpointerencodekey(L, a, b, c, d) }
    } else {
        unsafe { (*(*ls(L)).global).ptrenckey = [a, b, c, d] };
    }
}

unsafe extern "C-unwind" {
    #[link_name = "lua_setcfunctionname"]
    fn mlua_lua_setcfunctionname(l: *mut lua_State, idx: c_int, name: *const c_char);
}

/// vendor/luau0-src lapi.cpp:1845: give the C closure at `idx` a debug name
/// (`debug.info(f, "n")`, argument errors). No-op on Lua closures.
#[inline(always)]
pub unsafe fn lua_setcfunctionname(L: *mut lua_State, idx: c_int, name: *const c_char) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_lua_setcfunctionname(L, idx, name) }
    } else if !name.is_null() {
        use luaur_vm::{clvalue, ttisfunction};
        unsafe {
            let l = ls(L);
            let o = luaur_vm::functions::index_2_addr::index2addr(l, l_idx(idx));
            if !ttisfunction!(o) {
                return;
            }
            let cl = clvalue!(o);
            if (*cl).isC == 0 {
                return;
            }
            let cc_ptr = std::ptr::addr_of!((*cl).inner.c) as *mut luaur_vm::records::closure::CClosure;
            (*cc_ptr).debugname = intern_debug_name(name);
        }
    }
}

/// Whether the table at `idx` is the VM's main thread globals (`mainthread->gt`),
/// which `getfenv`/`setfenv` must never expose to game scripts. Luaur-only
/// (Mlua implements `publicenv`/`threadenv` inside vendor/luau0-src lbaselib.cpp).
#[inline(always)]
pub unsafe fn lua_rs_ismainthreadenv(L: *mut lua_State, idx: c_int) -> c_int {
    if unsafe { backend_of(L) } == Backend::Mlua {
        return 0;
    }
    use luaur_vm::{hvalue, ttistable};
    unsafe {
        let l = ls(L);
        let o = luaur_vm::functions::index_2_addr::index2addr(l, l_idx(idx));
        let mt = (*(*l).global).mainthread;
        if mt.is_null() || !ttistable!(o) {
            return 0;
        }
        (hvalue!(o) == (*mt).gt) as c_int
    }
}

#[inline(always)]
pub unsafe fn lua_singlestep(L: *mut lua_State, enabled: c_int) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_singlestep(L, enabled) }
    } else {
        unsafe { luaur_vm::functions::lua_singlestep::lua_singlestep(ls(L), enabled) }
    }
}

#[inline(always)]
pub unsafe fn lua_stackdepth(L: *mut lua_State) -> c_int {
    if unsafe { backend_of(L) } == Backend::Mlua {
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
pub unsafe fn lua_clonetable(L: *mut lua_State, idx: c_int) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_clonetable(L, idx) }
    } else {
        unsafe { luaur_vm::functions::lua_clonetable::lua_clonetable(ls(L), idx) }
    }
}

#[inline(always)]
pub unsafe fn lua_rs_callname(L: *mut lua_State, level: c_int) -> *const c_char {
    if unsafe { backend_of(L) } == Backend::Mlua {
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
    if unsafe { backend_of(L1) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_traceback_(L, L1, msg, level) }
    } else {
        let msg_str = if msg.is_null() {
            None
        } else {
            Some(unsafe { CStr::from_ptr(msg) }.to_string_lossy())
        };
        let msg_ref = msg_str.as_deref();
        unsafe {
            luaur_vm::functions::lua_l_traceback::lua_l_traceback(
                ls(L),
                ls(L1),
                msg_ref,
                level,
            )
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
    if unsafe { backend_of(L1) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luaL_traceback(L, L1, msg, level) }
    } else {
        unsafe { luaL_traceback_(L, L1, msg, level) }
    }
}

/// Pointer to the VM's `lua_Callbacks.interrupt` slot (also a VM-unique key
/// while the VM is alive) on whichever backend owns `L`.
#[inline(always)]
pub unsafe fn interrupt_slot_of(L: *mut lua_State) -> *mut Option<crate::InterruptProc> {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { std::ptr::addr_of_mut!((*mlua_c::ffi::lua_callbacks(L)).interrupt) }
    } else {
        unsafe {
            std::ptr::addr_of_mut!(
                (*luaur_vm::functions::lua_callbacks::lua_callbacks(ls(L))).interrupt
            )
            .cast()
        }
    }
}

unsafe extern "C-unwind" {
    #[link_name = "lua_hostcall"]
    fn mlua_lua_hostcall(l: *mut lua_State, delta: c_int);
}

/// rustudio's C-call-depth adjustment (see vendor/luau0-src PATCHES.md):
/// +1 on entering host code inside a continuation-bearing C closure, -1 on exit.
#[inline(always)]
pub unsafe fn lua_hostcall(L: *mut lua_State, delta: c_int) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_lua_hostcall(L, delta) }
    } else {
        unsafe {
            let l = ls(L);
            (*l).nCcalls = (*l).nCcalls.wrapping_add(delta as u16);
        }
    }
}

// ---------------------------------------------------------------------------
// r-engine `mlua::ffi` surface (D5 facade completeness): every name
// r-engine's pinned source reaches through `mlua::ffi::` is wrapped
// here except `lua_callbacks` — the backends' `lua_Callbacks` layouts
// diverge, so field access stays behind facade accessors (see
// `interrupt_slot_of`) and r-engine's direct field writes need an
// accessor shim at swap time. The 76 patched-VM externs r-engine
// declares itself (work counters et al.) likewise remain: they need
// instrumentation inside luaur-vm, not wrappers.
// ---------------------------------------------------------------------------

/// `lua_tostring` is a C macro over `lua_tolstring` upstream (no symbol
/// in `mlua-sys`); r-engine calls it as a function, so provide it.
#[inline(always)]
pub unsafe fn lua_tostring(L: *mut lua_State, idx: c_int) -> *const c_char {
    lua_tolstring(L, idx, std::ptr::null_mut())
}

/// The Luau binding name in `mlua-sys` (`lua_resume` is the C API name;
/// both spellings are exported, the underscore is primary).
#[inline(always)]
pub unsafe fn lua_resume_(L: *mut lua_State, from: *mut lua_State, nargs: c_int) -> c_int {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_resume_(L, from, nargs) }
    } else {
        unsafe { l_resume(ls(L), from.cast(), nargs) }
    }
}

#[inline(always)]
pub unsafe fn lua_resume(L: *mut lua_State, from: *mut lua_State, nargs: c_int) -> c_int {
    lua_resume_(L, from, nargs)
}

/// Trailing-underscore aliases: r-engine's patched `mlua-sys` binding
/// names for the functions above. Forward to the primary wrappers so
/// both backends agree.
#[inline(always)]
pub unsafe fn lua_pushinteger_(L: *mut lua_State, i: c_int) {
    lua_pushinteger(L, i as lua_Integer)
}

#[inline(always)]
pub unsafe fn lua_pushlstring_(L: *mut lua_State, s: *const c_char, len: usize) {
    lua_pushlstring(L, s, len);
}

#[inline(always)]
pub unsafe fn lua_pushstring_(L: *mut lua_State, s: *const c_char) {
    lua_pushstring(L, s);
}

#[inline(always)]
pub unsafe fn lua_rawgeti_(L: *mut lua_State, idx: c_int, n: c_int) -> c_int {
    lua_rawgeti(L, idx, n as lua_Integer)
}

#[inline(always)]
pub unsafe fn lua_rawseti_(L: *mut lua_State, idx: c_int, n: c_int) {
    lua_rawseti(L, idx, n as lua_Integer)
}

/// `luaur` spells the destructor/c-function types as `Option<fn>` over
/// its own state pointer; `mlua-sys` spells them as bare fn pointers
/// over the C++ state. Same ABI — convert by transmuting the pointer.
type LuaurDestructor = unsafe extern "C" fn(*mut LuaurState, *mut c_void);
type LuaurCFunctionInner = unsafe fn(*mut LuaurState) -> c_int;

#[inline(always)]
pub unsafe fn lua_getuserdatadtor(L: *mut lua_State, tag: c_int) -> Option<lua_Destructor> {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_getuserdatadtor(L, tag) }
    } else {
        unsafe {
            l_getuserdatadtor(ls(L), tag)
                .map(|f| std::mem::transmute::<LuaurDestructor, lua_Destructor>(f))
        }
    }
}

#[inline(always)]
pub unsafe fn lua_setuserdatadtor(L: *mut lua_State, tag: c_int, dtor: Option<lua_Destructor>) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_setuserdatadtor(L, tag, dtor) }
    } else {
        let d = dtor.map(|f| unsafe { std::mem::transmute::<lua_Destructor, LuaurDestructor>(f) });
        unsafe { l_setuserdatadtor(ls(L), tag, d) }
    }
}

#[inline(always)]
pub unsafe fn lua_tocfunction(L: *mut lua_State, idx: c_int) -> Option<lua_CFunction> {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_tocfunction(L, idx) }
    } else {
        unsafe {
            l_tocfunction(ls(L), l_idx(idx))
                .map(|f| std::mem::transmute::<LuaurCFunctionInner, lua_CFunction>(f))
        }
    }
}

/// Mirrors `mlua-sys`'s generic: allocate a tagged userdata holding
/// `data`, with a destructor that drops it in place.
#[inline(always)]
pub unsafe fn lua_newuserdata_t<T>(L: *mut lua_State, data: T) -> *mut T {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::lua_newuserdata_t(L, data) }
    } else {
        // luaur's userdata destructor takes the pointer only (no state).
        unsafe extern "C" fn destructor<T>(ud: *mut c_void) {
            unsafe { std::ptr::drop_in_place(ud as *mut T) }
        }
        let ud_ptr = unsafe {
            l_newuserdatadtor(ls(L), std::mem::size_of::<T>(), Some(destructor::<T>))
        } as *mut T;
        unsafe { std::ptr::write(ud_ptr, data) };
        ud_ptr
    }
}

/// JIT control: `mlua` routes to the C++ codegen; `luaur` to
/// `luaur-code-gen` (feature-unified on by `luaur-rt`'s default).
/// `supported` takes no state, so it keys off the active-backend
/// guard — callers inside VM execution (r-engine's engine thread,
/// inside `exec_raw`) get the owning backend.
#[inline(always)]
pub unsafe fn luau_codegen_supported() -> c_int {
    if active_backend() == Backend::Luaur {
        luaur_code_gen::functions::luau_codegen_supported::luau_codegen_supported()
    } else {
        mlua_c::ffi::luau_codegen_supported()
    }
}

#[inline(always)]
pub unsafe fn luau_codegen_compile(L: *mut lua_State, idx: c_int) {
    if unsafe { backend_of(L) } == Backend::Mlua {
        unsafe { mlua_c::ffi::luau_codegen_compile(L, idx) }
    } else {
        unsafe {
            luaur_code_gen::functions::luau_codegen_compile::luau_codegen_compile(
                ls(L),
                l_idx(idx),
            )
        }
    }
}

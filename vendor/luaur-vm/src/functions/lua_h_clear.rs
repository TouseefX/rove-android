use crate::enums::lua_type::lua_Type;
use crate::macros::dummynode::dummynode;
use crate::macros::sizenode::sizenode;
use crate::records::lua_node::LuaNode;
use crate::records::lua_table::LuaTable;

// `write_bytes(..., 0, ...)` relies on LUA_TNIL == 0 and TKey::tt_next == 0
// encoding `tt = LUA_TNIL, next = 0` (matching upstream Luau commit d991dad).
const _: () = assert!(lua_Type::LUA_TNIL as i32 == 0);

#[inline]
unsafe fn maybesetaboundary(t: *mut LuaTable, boundary: core::ffi::c_int) {
    if (*t).union.aboundary <= 0 {
        (*t).union.aboundary = -boundary;
    }
}

#[allow(non_snake_case)]
pub unsafe fn lua_h_clear(tt: *mut LuaTable) {
    // Clear array part in bulk (cache-line memset, upstream Luau #3196).
    if (*tt).sizearray > 0 {
        core::ptr::write_bytes((*tt).array, 0, (*tt).sizearray as usize);
    }

    maybesetaboundary(tt, 0);

    if (*tt).node != dummynode as *mut LuaNode {
        let size = sizenode!(tt);
        (*tt).union.lastfree = size;

        // Clear hash part in bulk: zeroing each LuaNode sets val.tt = LUA_TNIL,
        // key.tt = LUA_TNIL, and key.next = 0.
        core::ptr::write_bytes((*tt).node, 0, size as usize);
    }

    (*tt).tmcache = !0u8;
}

#[allow(unused_imports)]
pub use lua_h_clear as luaH_clear;

use crate::enums::lua_type::lua_Type;
use crate::functions::lua_h_getnum::lua_h_getnum;
use crate::functions::lua_l_argerror_l::lua_l_argerror_l;
use crate::functions::lua_l_checkany::lua_l_checkany;
use crate::functions::lua_l_checkinteger::lua_l_checkinteger;
use crate::functions::lua_l_checktype::lua_l_checktype;
use crate::functions::lua_o_rawequal_obj::luaO_rawequalObj;
use crate::functions::lua_pushinteger::lua_pushinteger;
use crate::functions::lua_pushnil::lua_pushnil;
use crate::functions::lua_t_gettmbyobj::lua_t_gettmbyobj;
use crate::functions::luai_veceq::luai_veceq;
use crate::macros::bvalue::bvalue;
use crate::macros::dummynode::dummynode;
use crate::macros::equalobj::equalobj;
use crate::macros::gcvalue::gcvalue;
use crate::macros::hvalue::hvalue;
use crate::macros::iscollectable::iscollectable;
use crate::macros::lightuserdatatag::lightuserdatatag;
use crate::macros::lvalue::lvalue;
use crate::macros::nvalue::nvalue;
use crate::macros::pvalue::pvalue;
use crate::macros::ttisnil::ttisnil;
use crate::macros::ttistable::ttistable;
use crate::macros::vvalue::vvalue;
use crate::records::lua_node::LuaNode;
use crate::records::lua_table::LuaTable;
use crate::type_aliases::lua_state::lua_State;
use crate::type_aliases::stk_id::StkId;
use crate::type_aliases::t_value::TValue;
use crate::type_aliases::tms::TMS;

/// Tag-specialized raw array scan (matches upstream Luau `luaH_rawfind`),
/// returning `0` if not found and falling through to hash probing only if the
/// contiguous array part had no `nil` hole before `sizearray` and a hash part exists.
#[inline]
unsafe fn rawfind(t: *const LuaTable, startpos: core::ffi::c_int, value: *const TValue) -> i32 {
    let sizearray = (*t).sizearray;
    let val_tt = (*value).tt;

    if val_tt == lua_Type::LUA_TNIL as i32 {
        return 0;
    }

    let mut i = startpos;
    if i <= sizearray {
        let arr = (*t).array;
        let mut idx = (i - 1) as usize;
        let end = sizearray as usize;

        match val_tt {
            x if x == lua_Type::LUA_TNUMBER as i32 => {
                let target = nvalue!(value);
                while idx < end {
                    let e = arr.add(idx);
                    if ttisnil!(e) {
                        return 0;
                    }
                    if (*e).tt == val_tt && nvalue!(e) == target {
                        return (idx + 1) as i32;
                    }
                    idx += 1;
                }
            }
            x if x == lua_Type::LUA_TINTEGER as i32 => {
                let target = lvalue!(value);
                while idx < end {
                    let e = arr.add(idx);
                    if ttisnil!(e) {
                        return 0;
                    }
                    if (*e).tt == val_tt && lvalue!(e) == target {
                        return (idx + 1) as i32;
                    }
                    idx += 1;
                }
            }
            x if x == lua_Type::LUA_TBOOLEAN as i32 => {
                let target = bvalue!(value);
                while idx < end {
                    let e = arr.add(idx);
                    if ttisnil!(e) {
                        return 0;
                    }
                    if (*e).tt == val_tt && bvalue!(e) == target {
                        return (idx + 1) as i32;
                    }
                    idx += 1;
                }
            }
            x if x == lua_Type::LUA_TLIGHTUSERDATA as i32 => {
                let target_p = pvalue!(value);
                let target_tag = lightuserdatatag!(value);
                while idx < end {
                    let e = arr.add(idx);
                    if ttisnil!(e) {
                        return 0;
                    }
                    if (*e).tt == val_tt
                        && pvalue!(e) == target_p
                        && lightuserdatatag!(e) == target_tag
                    {
                        return (idx + 1) as i32;
                    }
                    idx += 1;
                }
            }
            x if x == lua_Type::LUA_TVECTOR as i32 => {
                let target_v = vvalue!(value).as_ptr();
                while idx < end {
                    let e = arr.add(idx);
                    if ttisnil!(e) {
                        return 0;
                    }
                    if (*e).tt == val_tt && luai_veceq(vvalue!(e).as_ptr(), target_v) {
                        return (idx + 1) as i32;
                    }
                    idx += 1;
                }
            }
            _ => {
                // Collectable values (strings, tables, functions, userdata, buffers, etc.)
                // with no __eq metamethod use pointer identity.
                let target_gc = gcvalue!(value);
                while idx < end {
                    let e = arr.add(idx);
                    if ttisnil!(e) {
                        return 0;
                    }
                    if (*e).tt == val_tt && gcvalue!(e) == target_gc {
                        return (idx + 1) as i32;
                    }
                    idx += 1;
                }
            }
        }

        if sizearray == core::ffi::c_int::MAX {
            return 0;
        }
        i = sizearray + 1;
    }

    if (*t).node == dummynode as *mut LuaNode {
        return 0;
    }

    loop {
        let e = lua_h_getnum(t as *mut LuaTable, i);
        if ttisnil!(e) {
            return 0;
        }
        if luaO_rawequalObj(e, value) != 0 {
            return i;
        }
        if i == core::ffi::c_int::MAX {
            return 0;
        }
        i += 1;
    }
}

#[export_name = "luaur_tfind"]
#[allow(non_snake_case)]
pub unsafe fn tfind(L: *mut lua_State) -> core::ffi::c_int {
    let mut init = 1;
    let nargs = (*L).top.offset_from((*L).base) as core::ffi::c_int;

    if nargs < 1 || !ttistable!((*L).base) {
        lua_l_checktype(L, 1, lua_Type::LUA_TTABLE as core::ffi::c_int);
    }
    if nargs < 2 {
        lua_l_checkany(L, 2);
    }
    if nargs >= 3 && !ttisnil!((*L).base.add(2)) {
        init = lua_l_checkinteger(L, 3);
    }
    if init < 1 {
        lua_l_argerror_l(L, 3, "index out of range");
    }

    let t = hvalue!((*L).base);

    if init > (*t).sizearray && (*t).node == dummynode as *mut LuaNode {
        lua_pushnil(L);
        return 1;
    }

    // Fast array search when __eq metamethod is absent/unused (no mutation or stack relocation).
    let val = (*L).base.add(1);
    if !iscollectable!(val) || ttisnil!(lua_t_gettmbyobj(L, val, TMS::TM_EQ)) {
        let index = rawfind(t, init, val);
        if index != 0 {
            lua_pushinteger(L, index);
        } else {
            lua_pushnil(L);
        }
        return 1;
    }

    let mut i = init;
    loop {
        let e: *const TValue = lua_h_getnum(t, i);
        if ttisnil!(e) {
            break;
        }

        let v: StkId = (*L).base.offset(1);

        if equalobj!(L, v, e) {
            lua_pushinteger(L, i);
            return 1;
        }
        if i == core::ffi::c_int::MAX {
            break;
        }
        i += 1;
    }

    lua_pushnil(L);
    1
}

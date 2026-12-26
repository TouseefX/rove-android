use crate::enums::lua_type::lua_Type;
use crate::functions::lua_tointegerx::lua_tointegerx;
use crate::functions::tag_error::tag_error;
use crate::type_aliases::lua_state::lua_State;

pub fn lua_l_checkinteger(L: *mut lua_State, narg: core::ffi::c_int) -> core::ffi::c_int {
    let mut isnum: core::ffi::c_int = 0;

    // lvm/lauxlib.cpp `luaL_checkinteger`: `int d = (int)lua_tointegerx(L, narg, &isnum);`
    // Call it directly. Routing this through a transmuted function pointer defeats
    // inlining and forces an indirect call on every argument conversion, which costs
    // real time in the string/table builtins (e.g. `string.byte`).
    let d = unsafe { lua_tointegerx(L, narg, &mut isnum) };

    if isnum == 0 {
        unsafe {
            tag_error(L, narg, lua_Type::LUA_TNUMBER as core::ffi::c_int);
        }
    }

    d
}

// lualib.h name
#[allow(non_snake_case)]
pub use lua_l_checkinteger as luaL_checkinteger;

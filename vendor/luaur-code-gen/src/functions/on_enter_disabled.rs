use crate::type_aliases::lua_state::lua_State;
use luaur_vm::macros::lua_callinfo_native::LUA_CALLINFO_NATIVE;
use luaur_vm::records::lua_state::lua_State as LuaStateInternal;

/// `onEnterDisabled` (CodeGenContext.cpp:466-472):
///
/// ```cpp
/// static int onEnterDisabled(lua_State* L, Proto* proto)
/// {
///     // If the function wasn't entered natively, it cannot be resumed natively later
///     L->ci->flags &= ~LUA_CALLINFO_NATIVE;
///     return 1;
/// }
/// ```
///
/// This used to be a stub that returned 1 without clearing the flag, with a
/// comment saying the layout "isn't provided". It is: `lua_State::ci` is a
/// `*mut CallInfo` and `CallInfo::flags` is a `c_uint`. Without the clear a
/// frame stays marked native after the VM decided not to execute it natively,
/// which is observable from Lua: `buffers.luau` samples `luaG_isnative` on
/// entry and on exit and saw `entry=true exit=false` only because the *entry*
/// was wrong -- the flag was never cleared when native execution was disabled.
#[allow(non_snake_case)]
pub unsafe extern "C" fn on_enter_disabled(
    L: *mut lua_State,
    _proto: *mut core::ffi::c_void,
) -> i32 {
    let l_internal = L as *mut LuaStateInternal;
    if !l_internal.is_null() && !(*l_internal).ci.is_null() {
        let lua_callinfo_native = LUA_CALLINFO_NATIVE as core::ffi::c_uint;
        (*(*l_internal).ci).flags &= !lua_callinfo_native;
    }

    1
}

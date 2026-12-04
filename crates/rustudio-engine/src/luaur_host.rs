//! Experimental luaur host bindings; not yet used by the game runtime.
//! Identity teardown, capability checks and Roblox datatype registration still
//! need porting before these can be installed in a session.

use luaur_rt::Lua;

/// Prototype the userdata `__type` metadata used by Rustudio's host types.
/// This operates only on a userdata created by this luaur VM. Production
/// registration, locked metatables, and all Roblox datatypes remain unported.
#[allow(dead_code)]
pub(crate) fn set_userdata_type(lua: &Lua, userdata: luaur_rt::AnyUserData, name: &str) -> luaur_rt::Result<()> {
    use luaur_vm::functions::{
        lua_getmetatable::lua_getmetatable, lua_pushboolean::lua_pushboolean,
        lua_pushlstring::lua_pushlstring, lua_setfield::lua_setfield,
    };
    use luaur_vm::macros::lua_pop::lua_pop;
    let set: bool = unsafe {
        lua.exec_raw(userdata, |state| {
            let has = lua_getmetatable(state, 1) != 0;
            if has {
                lua_pushlstring(state, name.as_ptr().cast(), name.len());
                lua_setfield(state, -2, b"__type\0".as_ptr().cast());
                lua_pop(state, 1);
            }
            lua_pushboolean(state, i32::from(has));
        })?
    };
    if set { Ok(()) } else { Err(luaur_rt::Error::runtime("userdata has no metatable")) }
}

/// The luaur callback uses the C ABI rather than mlua's C-unwind ABI. Keep
/// this callback allocation- and panic-free: a Rust unwind may not cross it.
/// Destruction cleanup and the rest of the engine security hooks are not yet
/// implemented, so this prototype is deliberately not installed in the app.
unsafe extern "C" fn inherit_thread_identity(
    parent: *mut luaur_vm::type_aliases::lua_state::lua_State,
    child: *mut luaur_vm::type_aliases::lua_state::lua_State,
) {
    if !parent.is_null() && !child.is_null() {
        let identity = luaur_vm::functions::lua_getthreaddata::lua_getthreaddata(parent);
        unsafe { luaur_vm::functions::lua_setthreaddata::lua_setthreaddata(child, identity) };
    }
}

/// Install the identity inheritance hook only when no other hook is present.
#[allow(dead_code)]
pub(crate) fn install_identity_hook(lua: &Lua) -> luaur_rt::Result<()> {
    use luaur_vm::functions::{lua_callbacks::lua_callbacks, lua_pushboolean::lua_pushboolean};
    let installed: bool = unsafe {
        lua.exec_raw((), |state| {
            let callbacks = &mut *lua_callbacks(state);
            let vacant = callbacks.userthread.is_none();
            if vacant {
                callbacks.userthread = Some(inherit_thread_identity);
            }
            lua_pushboolean(state, i32::from(vacant));
        })?
    };
    if installed { Ok(()) } else { Err(luaur_rt::Error::runtime("thread hook already installed")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn userdata_fields_methods_and_type_metadata_work() {
        struct Counter(i64);
        impl luaur_rt::UserData for Counter {
            fn add_fields<F: luaur_rt::UserDataFields<Self>>(fields: &mut F) {
                fields.add_field_method_get("Value", |_, this| Ok(this.0));
                fields.add_field_method_set("Value", |_, this, value: i64| { this.0 = value; Ok(()) });
            }
            fn add_methods<M: luaur_rt::UserDataMethods<Self>>(methods: &mut M) {
                methods.add_method_mut("Increment", |_, this, by: i64| { this.0 += by; Ok(this.0) });
                methods.add_meta_method(luaur_rt::MetaMethod::ToString, |_, _, ()| Ok("Counter"));
            }
        }
        let lua = Lua::new();
        let ud = lua.create_userdata(Counter(3)).unwrap();
        set_userdata_type(&lua, ud.clone(), "Instance").unwrap();
        lua.globals().set("counter", ud.clone()).unwrap();
        let result: (String, String, i64) = lua.load(
            "counter.Value = 7; return typeof(counter), tostring(counter), counter:Increment(5)"
        ).eval().unwrap();
        assert_eq!(result, ("Instance".to_owned(), "Counter".to_owned(), 12));
        assert_eq!(ud.borrow::<Counter>().unwrap().0, 12);
    }

    #[test]
    fn child_threads_inherit_identity_and_existing_hooks_are_not_overwritten() {
        use luaur_vm::functions::{lua_getthreaddata::lua_getthreaddata, lua_setthreaddata::lua_setthreaddata};
        let lua = Lua::new();
        install_identity_hook(&lua).unwrap();
        assert!(install_identity_hook(&lua).is_err());
        unsafe { lua.exec_raw::<(), _>((), |state| lua_setthreaddata(state, 5usize as *mut _)).unwrap() };
        let read_identity = lua.create_function(|lua, ()| {
            let state = lua.current_thread().to_pointer() as *mut luaur_vm::type_aliases::lua_state::lua_State;
            Ok(lua_getthreaddata(state) as usize)
        }).unwrap();
        lua.globals().set("identity", read_identity).unwrap();
        let (ok, identity): (bool, i64) = lua.load(
            "local child = coroutine.create(function() return identity() end); return coroutine.resume(child)"
        ).eval().unwrap();
        assert!(ok);
        assert_eq!(identity, 5);
    }

}

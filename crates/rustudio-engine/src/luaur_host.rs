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
        lua_replace::lua_replace,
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
            lua_replace(state, 1);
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

/// Match the engine's thread-data encoding: an unset identity is a game
/// script, and nonzero pointers carry identity + 1 without an allocation.
/// This is not a capability check; a caller must still enforce the engine's
/// existing rules at every privileged API boundary.
#[allow(dead_code)]
pub(crate) fn identity(thread: &luaur_rt::Thread) -> u8 {
    let state = thread.state();
    let raw = luaur_vm::functions::lua_getthreaddata::lua_getthreaddata(state) as usize;
    if raw == 0 { 2 } else { (raw - 1) as u8 }
}

#[allow(dead_code)]
pub(crate) fn set_identity(thread: &luaur_rt::Thread, identity: u8) {
    unsafe {
        luaur_vm::functions::lua_setthreaddata::lua_setthreaddata(
            thread.state(), (identity as usize + 1) as *mut _,
        );
    }
}

/// Temporarily change one rooted thread's identity, restoring it even if the
/// Rust caller unwinds. This does not confer privileges on any other VM.
#[allow(dead_code)]
pub(crate) fn with_identity<R>(thread: &luaur_rt::Thread, value: u8, f: impl FnOnce() -> R) -> R {
    struct Restore<'a> { thread: &'a luaur_rt::Thread, data: *mut std::ffi::c_void }
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            unsafe { luaur_vm::functions::lua_setthreaddata::lua_setthreaddata(self.thread.state(), self.data) }
        }
    }
    let data = luaur_vm::functions::lua_getthreaddata::lua_getthreaddata(thread.state());
    let _restore = Restore { thread, data };
    set_identity(thread, value);
    f()
}

/// A per-resume wall-time budget prototype for a luaur host. This uses the
/// VM's normal safepoint interrupts, not the mlua runtime's cross-thread
/// watchdog, and is not yet installed in live game sessions.
#[allow(dead_code)]
pub(crate) struct ResumeBudget {
    started: std::cell::Cell<Option<std::time::Instant>>,
    timed_out: std::cell::Cell<bool>,
    limit: std::time::Duration,
}

#[allow(dead_code)]
impl ResumeBudget {
    pub(crate) fn install(lua: &Lua, limit: std::time::Duration) -> std::rc::Rc<Self> {
        let budget = std::rc::Rc::new(Self {
            started: std::cell::Cell::new(None),
            timed_out: std::cell::Cell::new(false),
            limit,
        });
        let captured = budget.clone();
        lua.set_interrupt(move |_| {
            if let Some(started) = captured.started.get() {
                if captured.timed_out.get() || started.elapsed() >= captured.limit {
                    captured.timed_out.set(true);
                    return Err(luaur_rt::Error::runtime("Script timeout: exhausted allowed execution time"));
                }
            }
            Ok(luaur_rt::VmState::Continue)
        });
        budget
    }

    pub(crate) fn begin(&self) {
        self.timed_out.set(false);
        self.started.set(Some(std::time::Instant::now()));
    }

    /// Check this before accepting a resume result: guest code can catch the
    /// interrupt error with pcall, but it must not turn an expired run into success.
    pub(crate) fn timed_out(&self) -> bool {
        self.timed_out.get()
    }

    pub(crate) fn end(&self) {
        self.started.set(None);
        self.timed_out.set(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use luaur_rt::Value;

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

    #[test]
    fn thread_identity_restores_and_nested_coroutines_inherit() {
        let lua = Lua::new();
        let other = Lua::new();
        install_identity_hook(&lua).unwrap();
        install_identity_hook(&other).unwrap();
        let main = lua.current_thread();
        assert_eq!(identity(&main), 2);
        let read = lua.create_function(|lua, ()| Ok(identity(&lua.current_thread()))).unwrap();
        lua.globals().set("identity", read).unwrap();
        with_identity(&main, 4, || {
            let result: (bool, bool, u8) = lua.load(r#"
                local outer = coroutine.create(function()
                    local inner = coroutine.create(function() return identity() end)
                    return coroutine.resume(inner)
                end)
                return coroutine.resume(outer)
            "#).eval().unwrap();
            assert_eq!(result, (true, true, 4));
            assert_eq!(identity(&other.current_thread()), 2);
        });
        assert_eq!(identity(&main), 2);
        let raised = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_identity(&main, 5, || panic!("restore identity"));
        }));
        assert!(raised.is_err());
        assert_eq!(identity(&main), 2);
    }

    #[test]
    fn resume_budget_interrupts_then_allows_a_new_resume() {
        let lua = Lua::new();
        let budget = ResumeBudget::install(&lua, std::time::Duration::from_millis(5));
        let infinite = lua.load("local x = 0 while true do x += 1 end").into_function().unwrap();
        budget.begin();
        let err = infinite.call::<()>(()).expect_err("loop must hit the VM interrupt");
        assert!(err.to_string().contains("Script timeout"), "{err}");
        assert!(budget.timed_out.get());
        budget.end();
        budget.begin();
        let value: i64 = lua.load("return 42").eval().unwrap();
        budget.end();
        assert_eq!(value, 42);
    }

    #[test]
    fn guarded_callback_observes_inherited_identity() {
        let lua = Lua::new();
        install_identity_hook(&lua).unwrap();
        lua.globals().set("guarded", lua.create_function(|lua, ()| {
            if identity(&lua.current_thread()) != 4 {
                return Err(luaur_rt::Error::runtime("permission denied"));
            }
            Ok("allowed")
        }).unwrap()).unwrap();
        let source = "local co = coroutine.create(function() return guarded() end); return coroutine.resume(co)";
        let (ok, _): (bool, Value) = lua.load(source).eval().unwrap();
        assert!(!ok, "ordinary game identity must not get core access");
        let result = with_identity(&lua.current_thread(), 4, || lua.load(source).eval::<(bool, String)>()).unwrap();
        assert_eq!(result, (true, "allowed".into()));
        let (ok, _): (bool, Value) = lua.load(source).eval().unwrap();
        assert!(!ok, "temporary elevation must not leak");
    }

}

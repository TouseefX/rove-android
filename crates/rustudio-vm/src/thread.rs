//! `Thread` (coroutine) handle unified across `mlua` and `luaur`.

use std::fmt;

pub use crate::types::ThreadStatus;
use crate::{
    Error, FromLuaMulti, Function, IntoLua, IntoLuaMulti, Lua, MultiValue, Result, Value, WeakLua,
};

#[derive(Clone)]
pub enum Thread {
    Mlua(mlua_c::Thread),
    Luaur(luaur_rt::Thread),
}

impl fmt::Debug for Thread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Thread({:p}, {:?})", self.to_pointer(), self.status())
    }
}

impl PartialEq for Thread {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Thread::Mlua(a), Thread::Mlua(b)) => a == b,
            (Thread::Luaur(a), Thread::Luaur(b)) => a == b,
            _ => false,
        }
    }
}

impl Thread {
    pub fn lua(&self) -> Lua {
        match self {
            Thread::Mlua(t) => Lua::Mlua(t.weak_lua().upgrade()),
            Thread::Luaur(t) => Lua::Luaur(t.lua()),
        }
    }

    pub fn weak_lua(&self) -> WeakLua {
        match self {
            Thread::Mlua(t) => WeakLua::Mlua(t.weak_lua().clone()),
            Thread::Luaur(t) => WeakLua::Luaur(t.lua().weak()),
        }
    }

    pub fn resume<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R> {
        let lua = self.lua();
        let _g = lua.enter();
        let mv = args.into_lua_multi(&lua)?;
        let out = match self {
            Thread::Mlua(t) => {
                let mut m = mlua_c::MultiValue::with_capacity(mv.len());
                for v in mv {
                    m.push_back(v.into_mlua()?);
                }
                let r = t.resume::<mlua_c::MultiValue>(m).map_err(Error::from)?;
                MultiValue::from_vec(r.into_iter().map(Value::from_mlua).collect())
            }
            Thread::Luaur(t) => {
                let mut m = luaur_rt::MultiValue::new();
                for v in mv {
                    m.push_back(v.into_luaur()?);
                }
                let r = t.resume::<luaur_rt::MultiValue>(m).map_err(Error::from)?;
                MultiValue::from_vec(r.into_iter().map(Value::from_luaur).collect())
            }
        };
        R::from_lua_multi(out, &lua)
    }

    pub fn resume_error<R: FromLuaMulti>(&self, error: impl IntoLua) -> Result<R> {
        let lua = self.lua();
        let _g = lua.enter();
        let err = error.into_lua(&lua)?;
        let out = match self {
            Thread::Mlua(t) => {
                let r = t
                    .resume_error::<mlua_c::MultiValue>(err.into_mlua()?)
                    .map_err(Error::from)?;
                MultiValue::from_vec(r.into_iter().map(Value::from_mlua).collect())
            }
            Thread::Luaur(t) => {
                let r = t
                    .resume_error::<luaur_rt::MultiValue>(err.into_luaur()?)
                    .map_err(Error::from)?;
                MultiValue::from_vec(r.into_iter().map(Value::from_luaur).collect())
            }
        };
        R::from_lua_multi(out, &lua)
    }

    #[inline]
    pub fn status(&self) -> ThreadStatus {
        match self {
            Thread::Mlua(t) => t.status().into(),
            Thread::Luaur(t) => t.status().into(),
        }
    }

    #[inline] pub fn is_resumable(&self) -> bool { self.status() == ThreadStatus::Resumable }
    #[inline] pub fn is_running(&self) -> bool { self.status() == ThreadStatus::Running }
    #[inline] pub fn is_normal(&self) -> bool { self.status() == ThreadStatus::Normal }
    #[inline] pub fn is_finished(&self) -> bool { self.status() == ThreadStatus::Finished }
    #[inline] pub fn is_error(&self) -> bool { self.status() == ThreadStatus::Error }

    pub fn reset(&self, func: Function) -> Result<()> {
        match (self, func) {
            (Thread::Mlua(t), Function::Mlua(f)) => t.reset(f).map_err(Error::from),
            (Thread::Luaur(t), Function::Luaur(f)) => t.reset(f).map_err(Error::from),
            _ => Err(Error::runtime("function belongs to another VM")),
        }
    }

    /// Raw coroutine `lua_State` pointer (matches `mlua::Thread::state`).
    pub fn state(&self) -> *mut crate::ffi::lua_State {
        match self {
            Thread::Mlua(t) => t.state(),
            Thread::Luaur(t) => t.state().cast(),
        }
    }

    pub fn to_pointer(&self) -> *const std::ffi::c_void {
        match self {
            Thread::Mlua(t) => t.to_pointer(),
            Thread::Luaur(t) => t.to_pointer(),
        }
    }

    pub fn equals(&self, other: &Thread) -> Result<bool> {
        match (self, other) {
            (Thread::Mlua(a), Thread::Mlua(b)) => Ok(a.to_pointer() == b.to_pointer()),
            (Thread::Luaur(a), Thread::Luaur(b)) => Ok(a == b),
            _ => Ok(false),
        }
    }
}

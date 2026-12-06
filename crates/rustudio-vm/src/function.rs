//! `Function` handle unified across `mlua` and `luaur`.

use std::fmt;

use crate::{
    Error, FromLuaMulti, FunctionInfo, IntoLua, IntoLuaMulti, Lua, MultiValue, Result, Table, Value,
    WeakLua,
};

#[derive(Clone)]
pub enum Function {
    Mlua(mlua_c::Function),
    Luaur(luaur_rt::Function),
}

impl fmt::Debug for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Function({:p})", self.to_pointer())
    }
}

impl PartialEq for Function {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Function::Mlua(a), Function::Mlua(b)) => a == b,
            (Function::Luaur(a), Function::Luaur(b)) => a == b,
            _ => false,
        }
    }
}

impl Function {
    pub fn lua(&self) -> Lua {
        match self {
            Function::Mlua(f) => Lua::Mlua(f.weak_lua().upgrade()),
            Function::Luaur(f) => Lua::Luaur(f.lua()),
        }
    }

    pub fn weak_lua(&self) -> WeakLua {
        match self {
            Function::Mlua(f) => WeakLua::Mlua(f.weak_lua().clone()),
            Function::Luaur(f) => WeakLua::Luaur(f.lua().weak()),
        }
    }

    pub fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R> {
        let lua = self.lua();
        let _g = lua.enter();
        let mv = args.into_lua_multi(&lua)?;
        let out = match self {
            Function::Mlua(f) => {
                let mut m = mlua_c::MultiValue::with_capacity(mv.len());
                for v in mv {
                    m.push_back(v.into_mlua()?);
                }
                let r = f.call::<mlua_c::MultiValue>(m).map_err(Error::from)?;
                MultiValue::from_vec(r.into_iter().map(Value::from_mlua).collect())
            }
            Function::Luaur(f) => {
                let mut m = luaur_rt::MultiValue::new();
                for v in mv {
                    m.push_back(v.into_luaur()?);
                }
                let r = f.call::<luaur_rt::MultiValue>(m).map_err(Error::from)?;
                MultiValue::from_vec(r.into_iter().map(Value::from_luaur).collect())
            }
        };
        R::from_lua_multi(out, &lua)
    }

    pub fn bind(&self, args: impl IntoLuaMulti) -> Result<Function> {
        let lua = self.lua();
        let mv = args.into_lua_multi(&lua)?;
        match self {
            Function::Mlua(f) => {
                let mut m = mlua_c::MultiValue::with_capacity(mv.len());
                for v in mv {
                    m.push_back(v.into_mlua()?);
                }
                f.bind(m).map(Function::Mlua).map_err(Error::from)
            }
            Function::Luaur(f) => {
                let mut m = luaur_rt::MultiValue::new();
                for v in mv {
                    m.push_back(v.into_luaur()?);
                }
                f.bind(m).map(Function::Luaur).map_err(Error::from)
            }
        }
    }

    pub fn environment(&self) -> Option<Table> {
        match self {
            Function::Mlua(f) => f.environment().map(Table::Mlua),
            Function::Luaur(f) => f.environment().map(Table::Luaur),
        }
    }

    pub fn set_environment(&self, env: Table) -> Result<bool> {
        match (self, env) {
            (Function::Mlua(f), Table::Mlua(t)) => f.set_environment(t).map_err(Error::from),
            (Function::Luaur(f), Table::Luaur(t)) => f.set_environment(t).map_err(Error::from),
            _ => Err(Error::runtime("environment table belongs to another VM")),
        }
    }

    pub fn info(&self) -> FunctionInfo {
        match self {
            Function::Mlua(f) => FunctionInfo::from(f.info()),
            Function::Luaur(f) => FunctionInfo::from(f.info()),
        }
    }

    pub fn to_pointer(&self) -> *const std::ffi::c_void {
        match self {
            Function::Mlua(f) => f.to_pointer(),
            Function::Luaur(f) => f.to_pointer(),
        }
    }

    pub fn equals(&self, other: &Function) -> Result<bool> {
        match (self, other) {
            (Function::Mlua(a), Function::Mlua(b)) => Ok(a.to_pointer() == b.to_pointer()),
            (Function::Luaur(a), Function::Luaur(b)) => Ok(a == b),
            _ => Ok(false),
        }
    }

    pub fn deep_clone(&self) -> Result<Function> {
        match self {
            Function::Mlua(f) => f.deep_clone().map(Function::Mlua).map_err(Error::from),
            Function::Luaur(f) => {
                let lua = f.lua();
                let clonefn: luaur_rt::Function = lua
                    .globals()
                    .raw_get("clonefunction")
                    .map_err(Error::from)?;
                clonefn.call(f.clone()).map(Function::Luaur).map_err(Error::from)
            }
        }
    }

    pub fn wrap<F, A, R>(func: F) -> WrappedFunction<F, A, R>
    where
        F: Fn(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        WrappedFunction(func, std::marker::PhantomData)
    }

    pub fn wrap_mut<F, A, R>(func: F) -> WrappedFunctionMut<F, A, R>
    where
        F: FnMut(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        WrappedFunctionMut(func, std::marker::PhantomData)
    }
}

pub struct WrappedFunction<F, A, R>(pub F, pub(crate) std::marker::PhantomData<fn(A) -> R>);
impl<F, A, R> IntoLua for WrappedFunction<F, A, R>
where
    F: Fn(&Lua, A) -> Result<R> + 'static,
    A: FromLuaMulti,
    R: IntoLuaMulti,
{
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        lua.create_function(self.0).map(Value::Function)
    }
}

pub struct WrappedFunctionMut<F, A, R>(pub F, pub(crate) std::marker::PhantomData<fn(A) -> R>);
impl<F, A, R> IntoLua for WrappedFunctionMut<F, A, R>
where
    F: FnMut(&Lua, A) -> Result<R> + 'static,
    A: FromLuaMulti,
    R: IntoLuaMulti,
{
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        lua.create_function_mut(self.0).map(Value::Function)
    }
}

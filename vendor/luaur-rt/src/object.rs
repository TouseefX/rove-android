//! [`ObjectLike`] — uniform member access / invocation on tables and userdata.
//! Mirrors `mlua::ObjectLike`.

use crate::{AnyUserData, FromLua, FromLuaMulti, Function, IntoLua, IntoLuaMulti, Result, Table, Value};

fn call_meta<R: FromLuaMulti>(owner: Value, mt: Option<Table>, args: impl IntoLuaMulti, lua: &crate::Lua) -> Result<R> {
    let mt = mt.ok_or_else(|| crate::Error::runtime("attempt to call a non-function object"))?;
    let f: Function = mt.raw_get("__call")?;
    let mut mv = args.into_lua_multi(lua)?;
    mv.push_front(owner);
    f.call::<R>(mv)
}

/// Common operations on Lua objects that support indexing and calls.
pub trait ObjectLike {
    fn get<V: FromLua>(&self, key: impl IntoLua) -> Result<V>;
    fn set(&self, key: impl IntoLua, value: impl IntoLua) -> Result<()>;
    fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R>;
    fn call_method<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R>;
    fn call_function<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R>;
}

impl ObjectLike for AnyUserData {
    fn get<V: FromLua>(&self, key: impl IntoLua) -> Result<V> {
        AnyUserData::get(self, key)
    }
    fn set(&self, key: impl IntoLua, value: impl IntoLua) -> Result<()> {
        AnyUserData::set(self, key, value)
    }
    fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R> {
        let lua = self.lua();
        let mt = match self.get_metatable() {
            Ok(mt) => Some(mt),
            Err(_) => None,
        };
        call_meta(Value::UserData(self.clone()), mt, args, &lua)
    }
    fn call_method<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> {
        AnyUserData::call_method(self, name, args)
    }
    fn call_function<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> {
        AnyUserData::call_function(self, name, args)
    }
}

impl ObjectLike for Table {
    fn get<V: FromLua>(&self, key: impl IntoLua) -> Result<V> {
        Table::get(self, key)
    }
    fn set(&self, key: impl IntoLua, value: impl IntoLua) -> Result<()> {
        Table::set(self, key, value)
    }
    fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R> {
        call_meta(Value::Table(self.clone()), self.get_metatable(), args, &self.lua())
    }
    fn call_method<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> {
        Table::call_method(self, name, args)
    }
    fn call_function<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> {
        Table::call_function(self, name, args)
    }
}

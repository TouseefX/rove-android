//! `UserData` traits and `AnyUserData`, bridged onto both backends through a
//! `#[repr(transparent)]` wrapper so inline userdata memory layout is identical
//! to registering `T` directly.

use std::any::TypeId;
use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};

use crate::{
    Error, FromLua, FromLuaMulti, IntoLua, IntoLuaMulti, Lua, LuaString, MaybeSend, MultiValue,
    Result, Table, Value, WeakLua,
};

/// Transparent bridge registered with the backend VM. Because it is
/// `#[repr(transparent)]`, `mlua`'s inline userdata slot holds `T` at offset 0,
/// keeping `ltypes.rs` / `runtime_routes.rs` raw reads valid on mlua.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Ud<T>(pub T);

pub trait UserData: Sized {
    #[allow(unused_variables)]
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {}
    #[allow(unused_variables)]
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {}
}

pub trait UserDataFields<T> {
    fn add_field<V>(&mut self, name: impl Into<String>, value: V)
    where
        V: IntoLua + 'static;

    fn add_field_method_get<M, R>(&mut self, name: impl Into<String>, method: M)
    where
        M: Fn(&Lua, &T) -> Result<R> + MaybeSend + 'static,
        R: IntoLua;

    fn add_field_method_set<M, A>(&mut self, name: impl Into<String>, method: M)
    where
        M: FnMut(&Lua, &mut T, A) -> Result<()> + MaybeSend + 'static,
        A: FromLua;

    fn add_field_function_get<F, R>(&mut self, name: impl Into<String>, function: F)
    where
        F: Fn(&Lua, AnyUserData) -> Result<R> + MaybeSend + 'static,
        R: IntoLua;

    fn add_field_function_set<F, A>(&mut self, name: impl Into<String>, function: F)
    where
        F: FnMut(&Lua, AnyUserData, A) -> Result<()> + MaybeSend + 'static,
        A: FromLua;

    fn add_meta_field<V>(&mut self, name: impl Into<String>, value: V)
    where
        V: IntoLua + 'static;

    fn add_meta_field_with<F, R>(&mut self, name: impl Into<String>, f: F)
    where
        F: FnOnce(&Lua) -> Result<R> + 'static,
        R: IntoLua;
}

pub trait UserDataMethods<T> {
    fn add_method<M, A, R>(&mut self, name: impl Into<String>, method: M)
    where
        M: Fn(&Lua, &T, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;

    fn add_method_mut<M, A, R>(&mut self, name: impl Into<String>, method: M)
    where
        M: FnMut(&Lua, &mut T, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;

    fn add_function<F, A, R>(&mut self, name: impl Into<String>, function: F)
    where
        F: Fn(&Lua, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;

    fn add_function_mut<F, A, R>(&mut self, name: impl Into<String>, function: F)
    where
        F: FnMut(&Lua, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;

    fn add_meta_method<M, A, R>(&mut self, name: impl Into<String>, method: M)
    where
        M: Fn(&Lua, &T, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;

    fn add_meta_method_mut<M, A, R>(&mut self, name: impl Into<String>, method: M)
    where
        M: FnMut(&Lua, &mut T, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;

    fn add_meta_function<F, A, R>(&mut self, name: impl Into<String>, function: F)
    where
        F: Fn(&Lua, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;

    fn add_meta_function_mut<F, A, R>(&mut self, name: impl Into<String>, function: F)
    where
        F: FnMut(&Lua, A) -> Result<R> + MaybeSend + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti;
}

// ---------------------------------------------------------------- adapters

/// Converts a `mlua` value/multi-value into a facade type implementing our traits.
pub struct FromMlua<T>(pub T);

impl<T: FromLua> mlua_c::FromLua for FromMlua<T> {
    fn from_lua(value: mlua_c::Value, lua: &mlua_c::Lua) -> mlua_c::Result<Self> {
        let f_lua = Lua::Mlua(lua.clone());
        T::from_lua(Value::from_mlua(value), &f_lua)
            .map(FromMlua)
            .map_err(mlua_c::Error::from)
    }
}
pub struct FromMluaMulti<T>(pub T);

impl<T: FromLuaMulti> mlua_c::FromLuaMulti for FromMluaMulti<T> {
    fn from_lua_multi(values: mlua_c::MultiValue, lua: &mlua_c::Lua) -> mlua_c::Result<Self> {
        let f_lua = Lua::Mlua(lua.clone());
        let mv = MultiValue::from_vec(values.into_iter().map(Value::from_mlua).collect());
        T::from_lua_args(mv, 1, None, &f_lua)
            .map(FromMluaMulti)
            .map_err(mlua_c::Error::from)
    }
}

/// Converts a facade type into a `mlua` value/multi-value.
pub struct IntoMlua<T>(pub T);

impl<T: IntoLua> mlua_c::IntoLua for IntoMlua<T> {
    fn into_lua(self, lua: &mlua_c::Lua) -> mlua_c::Result<mlua_c::Value> {
        let f_lua = Lua::Mlua(lua.clone());
        self.0
            .into_lua(&f_lua)
            .and_then(Value::into_mlua)
            .map_err(mlua_c::Error::from)
    }
}
pub struct IntoMluaMulti<T>(pub T);

impl<T: IntoLuaMulti> mlua_c::IntoLuaMulti for IntoMluaMulti<T> {
    fn into_lua_multi(self, lua: &mlua_c::Lua) -> mlua_c::Result<mlua_c::MultiValue> {
        let f_lua = Lua::Mlua(lua.clone());
        let mv = self.0.into_lua_multi(&f_lua).map_err(mlua_c::Error::from)?;
        let mut out = mlua_c::MultiValue::with_capacity(mv.len());
        for v in mv {
            out.push_back(v.into_mlua().map_err(mlua_c::Error::from)?);
        }
        Ok(out)
    }
}

/// Converts a `luaur` value/multi-value into a facade type.
pub struct FromLuaur<T>(pub T);

impl<T: FromLua> luaur_rt::FromLua for FromLuaur<T> {
    fn from_lua(value: luaur_rt::Value, lua: &luaur_rt::Lua) -> luaur_rt::Result<Self> {
        let f_lua = Lua::Luaur(lua.clone());
        T::from_lua(Value::from_luaur(value), &f_lua)
            .map(FromLuaur)
            .map_err(luaur_rt::Error::from)
    }
}
pub struct FromLuaurMulti<T>(pub T);

impl<T: FromLuaMulti> luaur_rt::FromLuaMulti for FromLuaurMulti<T> {
    fn from_lua_multi(values: luaur_rt::MultiValue, lua: &luaur_rt::Lua) -> luaur_rt::Result<Self> {
        let f_lua = Lua::Luaur(lua.clone());
        let mv = MultiValue::from_vec(values.into_iter().map(Value::from_luaur).collect());
        T::from_lua_args(mv, 1, None, &f_lua)
            .map(FromLuaurMulti)
            .map_err(luaur_rt::Error::from)
    }
}

/// Converts a facade type into a `luaur` value/multi-value.
pub struct IntoLuaur<T>(pub T);

impl<T: IntoLua> luaur_rt::IntoLua for IntoLuaur<T> {
    fn into_lua(self, lua: &luaur_rt::Lua) -> luaur_rt::Result<luaur_rt::Value> {
        let f_lua = Lua::Luaur(lua.clone());
        self.0
            .into_lua(&f_lua)
            .and_then(Value::into_luaur)
            .map_err(luaur_rt::Error::from)
    }
}
pub struct IntoLuaurMulti<T>(pub T);

impl<T: IntoLuaMulti> luaur_rt::IntoLuaMulti for IntoLuaurMulti<T> {
    fn into_lua_multi(self, lua: &luaur_rt::Lua) -> luaur_rt::Result<luaur_rt::MultiValue> {
        let f_lua = Lua::Luaur(lua.clone());
        let mv = self.0.into_lua_multi(&f_lua).map_err(luaur_rt::Error::from)?;
        let mut out = luaur_rt::MultiValue::new();
        for v in mv {
            out.push_back(v.into_luaur().map_err(luaur_rt::Error::from)?);
        }
        Ok(out)
    }
}

// ------------------------------------------------------------- mlua bridge

struct MluaFields<'a, F, T>(&'a mut F, PhantomData<T>);
struct MluaMethods<'a, M, T>(&'a mut M, PhantomData<T>);

impl<T: UserData + 'static> mlua_c::UserData for Ud<T> {
    fn add_fields<F: mlua_c::UserDataFields<Self>>(fields: &mut F) {
        T::add_fields(&mut MluaFields(fields, PhantomData));
    }
    fn add_methods<M: mlua_c::UserDataMethods<Self>>(methods: &mut M) {
        T::add_methods(&mut MluaMethods(methods, PhantomData));
    }
}

impl<F: mlua_c::UserDataFields<Ud<T>>, T: 'static> UserDataFields<T> for MluaFields<'_, F, T> {
    fn add_field<V: IntoLua + 'static>(&mut self, name: impl Into<String>, value: V) {
        self.0.add_field(name, IntoMlua(value));
    }
    fn add_field_method_get<M, R>(&mut self, name: impl Into<String>, method: M)
    where
        M: Fn(&Lua, &T) -> Result<R> + 'static,
        R: IntoLua,
    {
        self.0.add_field_method_get(name, move |m_lua, this: &Ud<T>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            method(&lua, &this.0).map(IntoMlua).map_err(mlua_c::Error::from)
        });
    }
    fn add_field_method_set<M, A>(&mut self, name: impl Into<String>, mut method: M)
    where
        M: FnMut(&Lua, &mut T, A) -> Result<()> + 'static,
        A: FromLua,
    {
        self.0.add_field_method_set(name, move |m_lua, this: &mut Ud<T>, arg: FromMlua<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            method(&lua, &mut this.0, arg.0).map_err(mlua_c::Error::from)
        });
    }
    fn add_field_function_get<G, R>(&mut self, name: impl Into<String>, function: G)
    where
        G: Fn(&Lua, AnyUserData) -> Result<R> + 'static,
        R: IntoLua,
    {
        self.0.add_field_function_get(name, move |m_lua, ud: mlua_c::AnyUserData| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            function(&lua, AnyUserData::Mlua(ud)).map(IntoMlua).map_err(mlua_c::Error::from)
        });
    }
    fn add_field_function_set<G, A>(&mut self, name: impl Into<String>, mut function: G)
    where
        G: FnMut(&Lua, AnyUserData, A) -> Result<()> + 'static,
        A: FromLua,
    {
        self.0.add_field_function_set(name, move |m_lua, ud: mlua_c::AnyUserData, arg: FromMlua<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            function(&lua, AnyUserData::Mlua(ud), arg.0).map_err(mlua_c::Error::from)
        });
    }
    fn add_meta_field<V: IntoLua + 'static>(&mut self, name: impl Into<String>, value: V) {
        self.0.add_meta_field(name, IntoMlua(value));
    }
    fn add_meta_field_with<G, R>(&mut self, name: impl Into<String>, f: G)
    where
        G: FnOnce(&Lua) -> Result<R> + 'static,
        R: IntoLua,
    {
        self.0.add_meta_field_with(name, move |m_lua| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            f(&lua).map(IntoMlua).map_err(mlua_c::Error::from)
        });
    }
}

impl<M: mlua_c::UserDataMethods<Ud<T>>, T: 'static> UserDataMethods<T> for MluaMethods<'_, M, T> {
    fn add_method<G, A, R>(&mut self, name: impl Into<String>, method: G)
    where
        G: Fn(&Lua, &T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_method(name, move |m_lua, this: &Ud<T>, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            method(&lua, &this.0, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
    fn add_method_mut<G, A, R>(&mut self, name: impl Into<String>, mut method: G)
    where
        G: FnMut(&Lua, &mut T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_method_mut(name, move |m_lua, this: &mut Ud<T>, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            method(&lua, &mut this.0, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
    fn add_function<G, A, R>(&mut self, name: impl Into<String>, function: G)
    where
        G: Fn(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_function(name, move |m_lua, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            function(&lua, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
    fn add_function_mut<G, A, R>(&mut self, name: impl Into<String>, mut function: G)
    where
        G: FnMut(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_function_mut(name, move |m_lua, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            function(&lua, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
    fn add_meta_method<G, A, R>(&mut self, name: impl Into<String>, method: G)
    where
        G: Fn(&Lua, &T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_meta_method(name.into(), move |m_lua, this: &Ud<T>, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            method(&lua, &this.0, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
    fn add_meta_method_mut<G, A, R>(&mut self, name: impl Into<String>, mut method: G)
    where
        G: FnMut(&Lua, &mut T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_meta_method_mut(name.into(), move |m_lua, this: &mut Ud<T>, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            method(&lua, &mut this.0, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
    fn add_meta_function<G, A, R>(&mut self, name: impl Into<String>, function: G)
    where
        G: Fn(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_meta_function(name.into(), move |m_lua, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            function(&lua, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
    fn add_meta_function_mut<G, A, R>(&mut self, name: impl Into<String>, mut function: G)
    where
        G: FnMut(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_meta_function_mut(name.into(), move |m_lua, args: FromMluaMulti<A>| {
            let lua = Lua::Mlua(m_lua.clone());
            let _g = lua.enter();
            function(&lua, args.0).map(IntoMluaMulti).map_err(mlua_c::Error::from)
        });
    }
}

// ------------------------------------------------------------- luaur bridge

struct LuaurFields<'a, F, T>(&'a mut F, PhantomData<T>);
struct LuaurMethods<'a, M, T>(&'a mut M, PhantomData<T>);

impl<T: UserData + 'static> luaur_rt::UserData for Ud<T> {
    fn add_fields<F: luaur_rt::UserDataFields<Self>>(fields: &mut F) {
        T::add_fields(&mut LuaurFields(fields, PhantomData));
    }
    fn add_methods<M: luaur_rt::UserDataMethods<Self>>(methods: &mut M) {
        T::add_methods(&mut LuaurMethods(methods, PhantomData));
    }
}

impl<F: luaur_rt::UserDataFields<Ud<T>>, T: 'static> UserDataFields<T> for LuaurFields<'_, F, T> {
    fn add_field<V: IntoLua + 'static>(&mut self, name: impl Into<String>, value: V) {
        self.0.add_field(name, IntoLuaur(value));
    }
    fn add_field_method_get<G, R>(&mut self, name: impl Into<String>, method: G)
    where
        G: Fn(&Lua, &T) -> Result<R> + 'static,
        R: IntoLua,
    {
        self.0.add_field_method_get(name, move |l_lua, this: &Ud<T>| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            method(&lua, &this.0).map(IntoLuaur).map_err(luaur_rt::Error::from)
        });
    }
    fn add_field_method_set<G, A>(&mut self, name: impl Into<String>, method: G)
    where
        G: FnMut(&Lua, &mut T, A) -> Result<()> + 'static,
        A: FromLua,
    {
        let cell = RefCell::new(method);
        self.0.add_field_method_set(name, move |l_lua, this: &mut Ud<T>, arg: FromLuaur<A>| {
            let mut f = cell.try_borrow_mut().map_err(|_| luaur_rt::Error::RecursiveMutCallback)?;
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            (*f)(&lua, &mut this.0, arg.0).map_err(luaur_rt::Error::from)
        });
    }
    fn add_field_function_get<G, R>(&mut self, name: impl Into<String>, function: G)
    where
        G: Fn(&Lua, AnyUserData) -> Result<R> + 'static,
        R: IntoLua,
    {
        self.0.add_field_function_get(name, move |l_lua, ud: luaur_rt::AnyUserData| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            function(&lua, AnyUserData::Luaur(ud)).map(IntoLuaur).map_err(luaur_rt::Error::from)
        });
    }
    fn add_field_function_set<G, A>(&mut self, name: impl Into<String>, function: G)
    where
        G: FnMut(&Lua, AnyUserData, A) -> Result<()> + 'static,
        A: FromLua,
    {
        let cell = RefCell::new(function);
        self.0.add_field_function_set(name, move |l_lua, ud: luaur_rt::AnyUserData, arg: FromLuaur<A>| {
            let mut f = cell.try_borrow_mut().map_err(|_| luaur_rt::Error::RecursiveMutCallback)?;
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            (*f)(&lua, AnyUserData::Luaur(ud), arg.0).map_err(luaur_rt::Error::from)
        });
    }
    fn add_meta_field<V: IntoLua + 'static>(&mut self, name: impl Into<String>, value: V) {
        self.0.add_meta_field(name, IntoLuaur(value));
    }
    fn add_meta_field_with<G, R>(&mut self, name: impl Into<String>, f: G)
    where
        G: FnOnce(&Lua) -> Result<R> + 'static,
        R: IntoLua,
    {
        self.0.add_meta_field_with(name, move |l_lua| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            f(&lua).map(IntoLuaur).map_err(luaur_rt::Error::from)
        });
    }
}

impl<M: luaur_rt::UserDataMethods<Ud<T>>, T: 'static> UserDataMethods<T> for LuaurMethods<'_, M, T> {
    fn add_method<G, A, R>(&mut self, name: impl Into<String>, method: G)
    where
        G: Fn(&Lua, &T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_method(name, move |l_lua, this: &Ud<T>, args: FromLuaurMulti<A>| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            method(&lua, &this.0, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
    fn add_method_mut<G, A, R>(&mut self, name: impl Into<String>, method: G)
    where
        G: FnMut(&Lua, &mut T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        let cell = RefCell::new(method);
        self.0.add_method_mut(name, move |l_lua, this: &mut Ud<T>, args: FromLuaurMulti<A>| {
            let mut f = cell.try_borrow_mut().map_err(|_| luaur_rt::Error::RecursiveMutCallback)?;
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            (*f)(&lua, &mut this.0, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
    fn add_function<G, A, R>(&mut self, name: impl Into<String>, function: G)
    where
        G: Fn(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_function(name, move |l_lua, args: FromLuaurMulti<A>| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            function(&lua, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
    fn add_function_mut<G, A, R>(&mut self, name: impl Into<String>, mut function: G)
    where
        G: FnMut(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_function_mut(name, move |l_lua, args: FromLuaurMulti<A>| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            function(&lua, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
    fn add_meta_method<G, A, R>(&mut self, name: impl Into<String>, method: G)
    where
        G: Fn(&Lua, &T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_meta_method(name.into(), move |l_lua, this: &Ud<T>, args: FromLuaurMulti<A>| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            method(&lua, &this.0, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
    fn add_meta_method_mut<G, A, R>(&mut self, name: impl Into<String>, method: G)
    where
        G: FnMut(&Lua, &mut T, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        let cell = RefCell::new(method);
        self.0.add_meta_method_mut(name.into(), move |l_lua, this: &mut Ud<T>, args: FromLuaurMulti<A>| {
            let mut f = cell.try_borrow_mut().map_err(|_| luaur_rt::Error::RecursiveMutCallback)?;
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            (*f)(&lua, &mut this.0, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
    fn add_meta_function<G, A, R>(&mut self, name: impl Into<String>, function: G)
    where
        G: Fn(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        self.0.add_meta_function(name.into(), move |l_lua, args: FromLuaurMulti<A>| {
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            function(&lua, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
    fn add_meta_function_mut<G, A, R>(&mut self, name: impl Into<String>, function: G)
    where
        G: FnMut(&Lua, A) -> Result<R> + 'static,
        A: FromLuaMulti,
        R: IntoLuaMulti,
    {
        let cell = RefCell::new(function);
        self.0.add_meta_function_mut(name.into(), move |l_lua, args: FromLuaurMulti<A>| {
            let mut f = cell.try_borrow_mut().map_err(|_| luaur_rt::Error::RecursiveMutCallback)?;
            let lua = Lua::Luaur(l_lua.clone());
            let _g = lua.enter();
            (*f)(&lua, args.0).map(IntoLuaurMulti).map_err(luaur_rt::Error::from)
        });
    }
}

// -------------------------------------------------------------- AnyUserData

/// Borrowed userdata handle (mirrors `mlua::UserDataRef`, which carries no
/// lifetime: the mlua backend pins the value through its registry guard).
/// The luaur guard's lifetime is erased to `'static` at construction; the
/// cell it points into is owned by the Lua userdata payload, which stays
/// alive for the duration of any callback that receives this handle.
pub enum UserDataRef<T: 'static> {
    MluaBridged(mlua_c::UserDataRef<Ud<T>>),
    MluaDirect(mlua_c::UserDataRef<T>),
    LuaurBridged(luaur_rt::UserDataRef<'static, Ud<T>>),
    LuaurDirect(luaur_rt::UserDataRef<'static, T>),
}

impl<T> Deref for UserDataRef<T> {
    type Target = T;
    fn deref(&self) -> &T {
        match self {
            UserDataRef::MluaBridged(r) => &r.0,
            UserDataRef::MluaDirect(r) => r,
            UserDataRef::LuaurBridged(r) => &r.0,
            UserDataRef::LuaurDirect(r) => r,
        }
    }
}

/// Mutably borrowed userdata handle (mirrors `mlua::UserDataRefMut`; see
/// [`UserDataRef`] for the lifetime-erasure note).
pub enum UserDataRefMut<T: 'static> {
    MluaBridged(mlua_c::UserDataRefMut<Ud<T>>),
    MluaDirect(mlua_c::UserDataRefMut<T>),
    LuaurBridged(luaur_rt::UserDataRefMut<'static, Ud<T>>),
    LuaurDirect(luaur_rt::UserDataRefMut<'static, T>),
}

impl<T> Deref for UserDataRefMut<T> {
    type Target = T;
    fn deref(&self) -> &T {
        match self {
            UserDataRefMut::MluaBridged(r) => &r.0,
            UserDataRefMut::MluaDirect(r) => r,
            UserDataRefMut::LuaurBridged(r) => &r.0,
            UserDataRefMut::LuaurDirect(r) => r,
        }
    }
}
impl<T> DerefMut for UserDataRefMut<T> {
    fn deref_mut(&mut self) -> &mut T {
        match self {
            UserDataRefMut::MluaBridged(r) => &mut r.0,
            UserDataRefMut::MluaDirect(r) => r,
            UserDataRefMut::LuaurBridged(r) => &mut r.0,
            UserDataRefMut::LuaurDirect(r) => r,
        }
    }
}

impl<T: 'static> FromLua for UserDataRef<T> {
    fn from_lua(value: Value, _lua: &Lua) -> Result<Self> {
        match value {
            Value::UserData(u) => u.borrow(),
            other => Err(crate::traits::conv_err(other.type_name(), "userdata", None)),
        }
    }
}

impl<T: 'static> FromLua for UserDataRefMut<T> {
    fn from_lua(value: Value, _lua: &Lua) -> Result<Self> {
        match value {
            Value::UserData(u) => u.borrow_mut(),
            other => Err(crate::traits::conv_err(other.type_name(), "userdata", None)),
        }
    }
}

impl<T: fmt::Display> fmt::Display for UserDataRef<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

impl<T: fmt::Display> fmt::Display for UserDataRefMut<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

/// Registry builder handed to `Lua::register_userdata_type` closures
/// (mirrors `mlua::UserDataRegistry`).
pub struct UserDataRegistry<T> {
    lua: Lua,
    inner: UserDataRegistryInner<T>,
    error: std::rc::Rc<std::cell::RefCell<Option<Error>>>,
}

enum UserDataRegistryInner<T> {
    // The mlua backend registry is owned by the `register_userdata_type`
    // closure frame; this handle is only dereferenced inside it.
    Mlua(std::ptr::NonNull<mlua_c::UserDataRegistry<T>>),
    Luaur(std::marker::PhantomData<T>),
}

impl<T> UserDataRegistry<T> {
    pub(crate) fn new_mlua(
        lua: Lua,
        reg: &mut mlua_c::UserDataRegistry<T>,
        error: std::rc::Rc<std::cell::RefCell<Option<Error>>>,
    ) -> Self {
        UserDataRegistry {
            lua,
            inner: UserDataRegistryInner::Mlua(std::ptr::NonNull::from(reg)),
            error,
        }
    }

    pub(crate) fn new_luaur(
        lua: Lua,
        error: std::rc::Rc<std::cell::RefCell<Option<Error>>>,
    ) -> Self {
        UserDataRegistry {
            lua,
            inner: UserDataRegistryInner::Luaur(std::marker::PhantomData),
            error,
        }
    }

    fn record(&self, err: Error) {
        let mut slot = self.error.borrow_mut();
        if slot.is_none() {
            *slot = Some(err);
        }
    }

    /// Adds a metamethod field to the type's metatable (mirrors
    /// `mlua::UserDataRegistry::add_meta_field` via `UserDataFields`).
    /// Conversion failures are deferred and surface from
    /// `Lua::register_userdata_type`, like mlua's registry.
    pub fn add_meta_field<V>(&mut self, name: impl Into<String>, value: V)
    where
        V: IntoLua + 'static,
    {
        let name = name.into();
        match &mut self.inner {
            UserDataRegistryInner::Mlua(ptr) => {
                use mlua_c::UserDataFields as _;
                match value.into_lua(&self.lua).and_then(|v| v.into_mlua()) {
                    Ok(bv) => {
                        // SAFETY: the registry outlives this handle (see the
                        // field comment); we hold the only reference here.
                        let reg = unsafe { &mut *ptr.as_ptr() };
                        reg.add_meta_field(name, bv);
                    }
                    Err(e) => self.record(e),
                }
            }
            UserDataRegistryInner::Luaur(_) => {
                // The luaur backend has no userdata-type registry hooks;
                // meta fields are validated then dropped (stage-2 kernel).
                if let Err(e) = value.into_lua(&self.lua) {
                    self.record(e);
                }
            }
        }
    }
}

#[derive(Clone)]
pub enum AnyUserData {
    Mlua(mlua_c::AnyUserData),
    Luaur(luaur_rt::AnyUserData),
}

impl fmt::Debug for AnyUserData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AnyUserData({:p})", self.to_pointer())
    }
}

impl PartialEq for AnyUserData {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (AnyUserData::Mlua(a), AnyUserData::Mlua(b)) => a == b,
            (AnyUserData::Luaur(a), AnyUserData::Luaur(b)) => a == b,
            _ => false,
        }
    }
}

impl AnyUserData {
    pub fn is<T: 'static>(&self) -> bool {
        match self {
            AnyUserData::Mlua(u) => u.is::<Ud<T>>() || u.is::<T>(),
            AnyUserData::Luaur(u) => u.is::<Ud<T>>() || u.is::<T>(),
        }
    }

    pub fn type_id(&self) -> Option<TypeId> {
        match self {
            AnyUserData::Mlua(u) => u.type_id(),
            AnyUserData::Luaur(u) => u.type_id(),
        }
    }

    /// The userdata's type name: its metatable's `__type` field when
    /// present, else `"userdata"` (mirrors `mlua::AnyUserData::type_name`;
    /// the luaur backend does not consult `__type` yet).
    pub fn type_name(&self) -> Result<LuaString> {
        match self {
            AnyUserData::Mlua(u) => u.type_name().map(LuaString::Mlua).map_err(Error::from),
            AnyUserData::Luaur(u) => Ok(LuaString::Luaur(u.lua().create_string(b"userdata"))),
        }
    }

    /// Sets the associated user value (mirrors
    /// `mlua::AnyUserData::set_user_value`).
    #[inline]
    pub fn set_user_value(&self, v: impl IntoLua) -> Result<()> {
        self.set_nth_user_value(1, v)
    }

    /// Returns the associated user value (mirrors
    /// `mlua::AnyUserData::user_value`).
    #[inline]
    pub fn user_value<V: FromLua>(&self) -> Result<V> {
        self.nth_user_value(1)
    }

    /// Sets the associated `n`th user value (`1..=65535`). On the luaur
    /// backend (which has no uservalue storage) values live in a hidden
    /// metatable field keyed by index instead.
    pub fn set_nth_user_value(&self, n: usize, v: impl IntoLua) -> Result<()> {
        if n < 1 || n > u16::MAX as usize {
            return Err(Error::runtime("user value index out of bounds"));
        }
        let v = v.into_lua(&self.lua())?;
        match self {
            AnyUserData::Mlua(u) => u.set_nth_user_value(n, v.into_mlua()?).map_err(Error::from),
            AnyUserData::Luaur(u) => u
                .set(format!("__rustudio_uservalue_{n}"), v.into_luaur()?)
                .map_err(Error::from),
        }
    }

    /// Returns the associated `n`th user value.
    pub fn nth_user_value<V: FromLua>(&self, n: usize) -> Result<V> {
        match self {
            AnyUserData::Mlua(u) => {
                let v: mlua_c::Value = u.nth_user_value(n).map_err(Error::from)?;
                V::from_lua(Value::from_mlua(v), &self.lua())
            }
            AnyUserData::Luaur(u) => {
                let v: luaur_rt::Value = u
                    .get(format!("__rustudio_uservalue_{n}"))
                    .map_err(Error::from)?;
                V::from_lua(Value::from_luaur(v), &self.lua())
            }
        }
    }

    pub fn borrow<T: 'static>(&self) -> Result<UserDataRef<T>> {
        match self {
            AnyUserData::Mlua(u) => {
                if u.is::<Ud<T>>() {
                    u.borrow::<Ud<T>>()
                        .map(UserDataRef::MluaBridged)
                        .map_err(Error::from)
                } else {
                    u.borrow::<T>()
                        .map(UserDataRef::MluaDirect)
                        .map_err(Error::from)
                }
            }
            AnyUserData::Luaur(u) => {
                if u.is::<Ud<T>>() {
                    u.borrow::<Ud<T>>()
                        .map(|r| UserDataRef::LuaurBridged(unsafe { std::mem::transmute(r) }))
                        .map_err(Error::from)
                } else {
                    u.borrow::<T>()
                        .map(|r| UserDataRef::LuaurDirect(unsafe { std::mem::transmute(r) }))
                        .map_err(Error::from)
                }
            }
        }
    }

    pub fn borrow_mut<T: 'static>(&self) -> Result<UserDataRefMut<T>> {
        match self {
            AnyUserData::Mlua(u) => {
                if u.is::<Ud<T>>() {
                    u.borrow_mut::<Ud<T>>()
                        .map(UserDataRefMut::MluaBridged)
                        .map_err(Error::from)
                } else {
                    u.borrow_mut::<T>()
                        .map(UserDataRefMut::MluaDirect)
                        .map_err(Error::from)
                }
            }
            AnyUserData::Luaur(u) => {
                if u.is::<Ud<T>>() {
                    u.borrow_mut::<Ud<T>>()
                        .map(|r| UserDataRefMut::LuaurBridged(unsafe { std::mem::transmute(r) }))
                        .map_err(Error::from)
                } else {
                    u.borrow_mut::<T>()
                        .map(|r| UserDataRefMut::LuaurDirect(unsafe { std::mem::transmute(r) }))
                        .map_err(Error::from)
                }
            }
        }
    }

    pub fn take<T: 'static>(&self) -> Result<T> {
        match self {
            AnyUserData::Mlua(u) => {
                if u.is::<Ud<T>>() {
                    u.take::<Ud<T>>().map(|v| v.0).map_err(Error::from)
                } else {
                    u.take::<T>().map_err(Error::from)
                }
            }
            AnyUserData::Luaur(u) => {
                if u.is::<Ud<T>>() {
                    u.take::<Ud<T>>().map(|v| v.0).map_err(Error::from)
                } else {
                    u.take::<T>().map_err(Error::from)
                }
            }
        }
    }

    pub fn lua(&self) -> Lua {
        match self {
            AnyUserData::Mlua(u) => Lua::Mlua(u.weak_lua().upgrade()),
            AnyUserData::Luaur(u) => Lua::Luaur(u.lua()),
        }
    }

    pub fn weak_lua(&self) -> WeakLua {
        match self {
            AnyUserData::Mlua(u) => WeakLua::Mlua(u.weak_lua().clone()),
            AnyUserData::Luaur(u) => WeakLua::Luaur(u.weak_lua()),
        }
    }

    pub fn to_pointer(&self) -> *const std::ffi::c_void {
        match self {
            AnyUserData::Mlua(u) => u.to_pointer(),
            AnyUserData::Luaur(u) => u.to_pointer(),
        }
    }

    pub fn equals(&self, other: &AnyUserData) -> Result<bool> {
        match (self, other) {
            (AnyUserData::Mlua(a), AnyUserData::Mlua(b)) => Ok(a.to_pointer() == b.to_pointer()),
            (AnyUserData::Luaur(a), AnyUserData::Luaur(b)) => Ok(a == b),
            _ => Ok(false),
        }
    }

    pub fn metatable(&self) -> Result<Table> {
        match self {
            AnyUserData::Mlua(u) => {
                // `UserDataMetatable` does not expose its inner `Table` in mlua
                // 0.12; read the real metatable off the stack (not __metatable).
                let lua = u.weak_lua().upgrade();
                unsafe {
                    lua.exec_raw::<mlua_c::Table>(u.clone(), |l| {
                        if mlua_c::ffi::lua_getmetatable(l, -1) == 0 {
                            mlua_c::ffi::lua_pushnil(l);
                        }
                        // mlua's exec_raw returns everything left on the stack:
                        // consume the userdata argument so only `mt` remains.
                        mlua_c::ffi::lua_replace(l, 1);
                    })
                }
                .map(Table::Mlua)
                .map_err(Error::from)
            }
            AnyUserData::Luaur(u) => u.get_metatable().map(Table::Luaur).map_err(Error::from),
        }
    }

    pub fn get_metatable(&self) -> Result<Table> {
        self.metatable()
    }

    pub fn set_metatable(&self, metatable: Option<Table>) -> Result<()> {
        match (self, metatable) {
            (AnyUserData::Luaur(u), Some(Table::Luaur(t))) => u.set_metatable(Some(t)).map_err(Error::from),
            (AnyUserData::Luaur(u), None) => u.set_metatable(None).map_err(Error::from),
            (AnyUserData::Luaur(_), Some(_)) => Err(crate::Error::runtime("metatable belongs to another VM")),
            (AnyUserData::Mlua(_), _) => Err(crate::Error::runtime("AnyUserData::set_metatable is mlua-raw only")),
        }
    }

    pub fn get<V: FromLua>(&self, key: impl IntoLua) -> Result<V> {
        let lua = self.lua();
        let k = key.into_lua(&lua)?;
        let v = match (self, k) {
            (AnyUserData::Mlua(u), k) => {
                Value::from_mlua(
                mlua_c::ObjectLike::get::<mlua_c::Value>(u, k.into_mlua()?).map_err(Error::from)?,
            )
            }
            (AnyUserData::Luaur(u), k) => {
                Value::from_luaur(u.get::<luaur_rt::Value>(k.into_luaur()?).map_err(Error::from)?)
            }
        };
        V::from_lua(v, &lua)
    }

    pub fn set(&self, key: impl IntoLua, value: impl IntoLua) -> Result<()> {
        let lua = self.lua();
        let k = key.into_lua(&lua)?;
        let v = value.into_lua(&lua)?;
        match (self, k, v) {
            (AnyUserData::Mlua(u), k, v) => {
                mlua_c::ObjectLike::set(u, k.into_mlua()?, v.into_mlua()?).map_err(Error::from)
            }
            (AnyUserData::Luaur(u), k, v) => u
                .set(k.into_luaur()?, v.into_luaur()?)
                .map_err(Error::from),
        }
    }

    pub fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R> {
        let lua = self.lua();
        let mv = args.into_lua_multi(&lua)?;
        let mut with_self = MultiValue::with_capacity(mv.len() + 1);
        with_self.push_front(Value::UserData(self.clone()));
        with_self.extend(mv);
        let call_fn: Value = match self {
            AnyUserData::Luaur(u) => {
                let mt = u.get_metatable().map_err(Error::from)?;
                Table::Luaur(mt).get("__call")?
            }
            AnyUserData::Mlua(_) => {
                let getm: crate::Function = lua.globals().raw_get("getmetatable")?;
                let mt: Table = getm.call(self.clone())?;
                mt.raw_get("__call")?
            }
        };
        crate::Function::from_lua(call_fn, &lua)?.call(with_self)
    }

    pub fn call_method<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> {
        let f: crate::Function = self.get(name)?;
        let lua = self.lua();
        let mut mv = args.into_lua_multi(&lua)?;
        mv.push_front(Value::UserData(self.clone()));
        f.call(mv)
    }

    pub fn call_function<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> {
        let f: crate::Function = self.get(name)?;
        f.call(args)
    }
}


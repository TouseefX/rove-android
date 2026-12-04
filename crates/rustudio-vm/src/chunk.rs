//! `Compiler`, `Chunk`, and `ChunkMode` unified across `mlua` and `luaur`.

use crate::{Error, FromLuaMulti, Function, IntoLuaMulti, Result, Table};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkMode {
    Text,
    Binary,
}

#[derive(Debug, Clone)]
pub enum Compiler {
    Mlua(mlua_c::chunk::Compiler),
    Luaur(luaur_rt::Compiler),
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}

impl Compiler {
    pub fn new() -> Self {
        Self::for_backend(crate::default_backend())
    }

    pub fn for_backend(backend: crate::Backend) -> Self {
        match backend {
            crate::Backend::Mlua => Compiler::Mlua(mlua_c::chunk::Compiler::new()),
            crate::Backend::Luaur => {
                luaur_common::set_all_flags(true);
                Compiler::Luaur(luaur_rt::Compiler::new())
            }
        }
    }

    pub fn set_optimization_level(self, level: u8) -> Self {
        match self {
            Compiler::Mlua(c) => Compiler::Mlua(c.set_optimization_level(level)),
            Compiler::Luaur(c) => Compiler::Luaur(c.set_optimization_level(level)),
        }
    }
    pub fn set_debug_level(self, level: u8) -> Self {
        match self {
            Compiler::Mlua(c) => Compiler::Mlua(c.set_debug_level(level)),
            Compiler::Luaur(c) => Compiler::Luaur(c.set_debug_level(level)),
        }
    }
    pub fn set_type_info_level(self, level: u8) -> Self {
        match self {
            Compiler::Mlua(c) => Compiler::Mlua(c.set_type_info_level(level)),
            Compiler::Luaur(c) => Compiler::Luaur(c.set_type_info_level(level)),
        }
    }
    pub fn set_coverage_level(self, level: u8) -> Self {
        match self {
            Compiler::Mlua(c) => Compiler::Mlua(c.set_coverage_level(level)),
            Compiler::Luaur(c) => Compiler::Luaur(c.set_coverage_level(level)),
        }
    }
    pub fn set_vector_ctor(self, ctor: impl Into<String>) -> Self {
        let ctor = ctor.into();
        match self {
            Compiler::Mlua(c) => Compiler::Mlua(c.set_vector_ctor(ctor)),
            Compiler::Luaur(c) => Compiler::Luaur(c.set_vector_ctor(ctor)),
        }
    }
    pub fn set_vector_type(self, ty: impl Into<String>) -> Self {
        let ty = ty.into();
        match self {
            Compiler::Mlua(c) => Compiler::Mlua(c.set_vector_type(ty)),
            Compiler::Luaur(c) => Compiler::Luaur(c.set_vector_type(ty)),
        }
    }
    pub fn set_mutable_globals<S: Into<String>>(self, globals: impl IntoIterator<Item = S>) -> Self {
        match self {
            Compiler::Mlua(c) => Compiler::Mlua(c.set_mutable_globals(globals)),
            Compiler::Luaur(c) => {
                Compiler::Luaur(c.set_mutable_globals(globals.into_iter().map(Into::into)))
            }
        }
    }

    pub fn compile(&self, source: impl AsRef<[u8]>) -> Result<Vec<u8>> {
        match self {
            Compiler::Mlua(c) => c.compile(source).map_err(Error::from),
            Compiler::Luaur(c) => c.compile(source).map_err(Error::from),
        }
    }
}

enum ChunkInner {
    Mlua(mlua_c::chunk::Chunk<'static>),
    Luaur(luaur_rt::Chunk),
}

/// A not-yet-executed piece of Luau source or bytecode.
pub struct Chunk {
    lua: crate::Lua,
    inner: ChunkInner,
    /// Owns the source bytes `mlua`'s `Chunk<'static>` borrows until the chunk
    /// is compiled/executed. Declared after `inner` so `inner` drops first.
    _source: Option<std::sync::Arc<[u8]>>,
    binary: bool,
}

impl Chunk {
    pub(crate) fn new_mlua(
        lua: crate::Lua,
        source: std::sync::Arc<[u8]>,
        f: impl FnOnce(&'static [u8]) -> mlua_c::chunk::Chunk<'_>,
    ) -> Self {
        // SAFETY: `_source` keeps `source` alive for at least as long as `inner`,
        // and dropping `mlua::chunk::Chunk` never reads the borrowed slice.
        let static_src: &'static [u8] = unsafe { std::mem::transmute::<&[u8], &'static [u8]>(&source[..]) };
        Chunk { lua, _source: Some(source), inner: ChunkInner::Mlua(f(static_src)), binary: false }
    }
    pub(crate) fn new_luaur(lua: crate::Lua, c: luaur_rt::Chunk) -> Self {
        Chunk { lua, _source: None, inner: ChunkInner::Luaur(c), binary: false }
    }

    pub fn set_name(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        self.inner = match self.inner {
            ChunkInner::Mlua(c) => ChunkInner::Mlua(c.set_name(name)),
            ChunkInner::Luaur(c) => ChunkInner::Luaur(c.set_name(name)),
        };
        self
    }

    pub fn set_environment(mut self, env: Table) -> Self {
        self.inner = match (self.inner, env) {
            (ChunkInner::Mlua(c), Table::Mlua(t)) => ChunkInner::Mlua(c.set_environment(t)),
            (ChunkInner::Luaur(c), Table::Luaur(t)) => ChunkInner::Luaur(c.set_environment(t)),
            (inner, _) => inner,
        };
        self
    }

    pub fn set_mode(mut self, mode: ChunkMode) -> Self {
        self.binary = mode == ChunkMode::Binary;
        self.inner = match self.inner {
            ChunkInner::Mlua(c) => ChunkInner::Mlua(c.set_mode(match mode {
                ChunkMode::Text => mlua_c::chunk::ChunkMode::Text,
                ChunkMode::Binary => mlua_c::chunk::ChunkMode::Binary,
            })),
            ChunkInner::Luaur(c) => ChunkInner::Luaur(c.set_mode(match mode {
                ChunkMode::Text => luaur_rt::ChunkMode::Text,
                ChunkMode::Binary => luaur_rt::ChunkMode::Binary,
            })),
        };
        self
    }

    pub fn set_compiler(mut self, compiler: Compiler) -> Self {
        self.inner = match (self.inner, compiler) {
            (ChunkInner::Mlua(c), Compiler::Mlua(comp)) => ChunkInner::Mlua(c.set_compiler(comp)),
            (ChunkInner::Luaur(c), Compiler::Luaur(comp)) => ChunkInner::Luaur(c.set_compiler(comp)),
            (inner, _) => inner,
        };
        self
    }

    pub fn into_function(self) -> Result<Function> {
        let _g = self.lua.enter();
        match self.inner {
            ChunkInner::Mlua(c) => c.into_function().map(Function::Mlua).map_err(Error::from),
            ChunkInner::Luaur(c) => c.into_function().map(Function::Luaur).map_err(Error::from),
        }
    }

    pub fn call<R: FromLuaMulti>(self, args: impl IntoLuaMulti) -> Result<R> {
        self.into_function()?.call(args)
    }

    pub fn exec(self) -> Result<()> {
        let _g = self.lua.enter();
        match self.inner {
            ChunkInner::Mlua(c) => c.exec().map_err(Error::from),
            ChunkInner::Luaur(c) => c.exec().map_err(Error::from),
        }
    }

    pub fn eval<R: FromLuaMulti>(self) -> Result<R> {
        let _g = self.lua.enter();
        if self.binary {
            return self.call(());
        }
        match self.inner {
            ChunkInner::Mlua(c) => {
                let lua = self.lua.clone();
                let r = c.eval::<mlua_c::MultiValue>().map_err(Error::from)?;
                let mv = crate::MultiValue::from_vec(r.into_iter().map(crate::Value::from_mlua).collect());
                R::from_lua_multi(mv, &lua)
            }
            ChunkInner::Luaur(c) => {
                let lua = self.lua.clone();
                let r = c.eval::<luaur_rt::MultiValue>().map_err(Error::from)?;
                let mv = crate::MultiValue::from_vec(r.into_iter().map(crate::Value::from_luaur).collect());
                R::from_lua_multi(mv, &lua)
            }
        }
    }
}

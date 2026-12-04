//! Luau `buffer` handle unified across `mlua` and `luaur`.

use std::fmt;

use crate::{Lua, Result};

#[derive(Clone)]
pub enum Buffer {
    Mlua(mlua_c::Buffer),
    Luaur(luaur_rt::Buffer),
}

impl fmt::Debug for Buffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Buffer(len={})", self.len())
    }
}
impl PartialEq for Buffer {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Buffer::Mlua(a), Buffer::Mlua(b)) => a.to_pointer() == b.to_pointer(),
            (Buffer::Luaur(a), Buffer::Luaur(b)) => a.to_pointer() == b.to_pointer(),
            _ => false,
        }
    }
}

impl Buffer {
    pub fn lua(&self) -> Lua {
        match self {
            Buffer::Mlua(b) => Lua::Mlua(b.weak_lua().upgrade()),
            Buffer::Luaur(b) => Lua::Luaur(b.lua()),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        match self {
            Buffer::Mlua(b) => b.len(),
            Buffer::Luaur(b) => b.len(),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn to_vec(&self) -> Vec<u8> {
        match self {
            Buffer::Mlua(b) => b.to_vec(),
            Buffer::Luaur(b) => b.to_vec(),
        }
    }

    #[inline]
    pub fn read_bytes<const N: usize>(&self, offset: usize) -> [u8; N] {
        match self {
            Buffer::Mlua(b) => b.read_bytes(offset),
            Buffer::Luaur(b) => b.read_bytes(offset),
        }
    }

    #[inline]
    pub fn write_bytes(&self, offset: usize, bytes: &[u8]) {
        match self {
            Buffer::Mlua(b) => b.write_bytes(offset, bytes),
            Buffer::Luaur(b) => b.write_bytes(offset, bytes),
        }
    }

    pub fn to_pointer(&self) -> *const std::ffi::c_void {
        match self {
            Buffer::Mlua(b) => mlua_c::Value::Buffer(b.clone()).to_pointer(),
            Buffer::Luaur(b) => b.to_pointer(),
        }
    }

    pub fn equals(&self, other: &Buffer) -> Result<bool> {
        match (self, other) {
            (Buffer::Mlua(a), Buffer::Mlua(b)) => mlua_c::Value::Buffer(a.clone())
                .equals(&mlua_c::Value::Buffer(b.clone()))
                .map_err(crate::Error::from),
            (Buffer::Luaur(a), Buffer::Luaur(b)) => a.equals(b).map_err(crate::Error::from),
            _ => Ok(false),
        }
    }
}

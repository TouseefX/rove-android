//! `LuaString` handle unified across `mlua` and `luaur`.

use std::fmt;

use crate::{BorrowedBytes, BorrowedStr, Error, Lua, Result};

#[derive(Clone)]
pub enum LuaString {
    Mlua(mlua_c::LuaString),
    Luaur(luaur_rt::LuaString),
}

impl fmt::Debug for LuaString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_string_lossy())
    }
}
impl fmt::Display for LuaString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string_lossy())
    }
}

impl PartialEq for LuaString {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (LuaString::Mlua(a), LuaString::Mlua(b)) => a == b,
            (LuaString::Luaur(a), LuaString::Luaur(b)) => a.with_bytes(|ab| b.with_bytes(|bb| ab == bb)),
            _ => false,
        }
    }
}
impl Eq for LuaString {}
impl std::hash::Hash for LuaString {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.with_bytes(|b| b.hash(state));
    }
}

impl LuaString {
    pub fn lua(&self) -> Lua {
        match self {
            LuaString::Mlua(s) => Lua::Mlua(s.weak_lua().upgrade()),
            LuaString::Luaur(s) => Lua::Luaur(s.lua()),
        }
    }

    #[inline]
    pub fn as_bytes(&self) -> BorrowedBytes {
        match self {
            LuaString::Mlua(s) => BorrowedBytes::Mlua(s.as_bytes()),
            LuaString::Luaur(s) => BorrowedBytes::Luaur(s.as_bytes()),
        }
    }

    pub fn as_bytes_with_nul(&self) -> BorrowedBytes {
        match self {
            LuaString::Mlua(s) => BorrowedBytes::Mlua(s.as_bytes_with_nul()),
            LuaString::Luaur(s) => BorrowedBytes::Luaur(s.as_bytes_with_nul()),
        }
    }

    #[inline]
    pub fn with_bytes<R>(&self, f: impl FnOnce(&[u8]) -> R) -> R {
        match self {
            LuaString::Mlua(s) => {
                let b = s.as_bytes();
                f(&b)
            }
            LuaString::Luaur(s) => s.with_bytes(f),
        }
    }

    #[inline]
    pub fn to_str(&self) -> Result<BorrowedStr> {
        match self {
            LuaString::Mlua(s) => s.to_str().map(BorrowedStr::Mlua).map_err(Error::from),
            LuaString::Luaur(s) => s.to_str().map(BorrowedStr::Luaur).map_err(Error::from),
        }
    }

    #[inline]
    pub fn to_string_lossy(&self) -> String {
        match self {
            LuaString::Mlua(s) => s.to_string_lossy(),
            LuaString::Luaur(s) => s.to_string_lossy(),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        match self {
            LuaString::Mlua(s) => s.as_bytes().len(),
            LuaString::Luaur(s) => s.with_bytes(|b| b.len()),
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn to_pointer(&self) -> *const std::ffi::c_void {
        match self {
            LuaString::Mlua(s) => s.to_pointer(),
            LuaString::Luaur(s) => s.to_pointer(),
        }
    }

    pub fn equals(&self, other: &LuaString) -> Result<bool> {
        Ok(self == other)
    }
}

impl TryFrom<&LuaString> for BorrowedStr {
    type Error = Error;
    fn try_from(s: &LuaString) -> Result<Self> {
        s.to_str()
    }
}
impl From<&LuaString> for BorrowedBytes {
    fn from(s: &LuaString) -> Self {
        s.as_bytes()
    }
}

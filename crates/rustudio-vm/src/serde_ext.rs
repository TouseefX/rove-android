//! Serde conversion support (`LuaSerdeExt` + options), mirroring
//! `mlua::serde` behind the `serde` feature. Conversion delegates to the
//! owning backend's serde machinery; options are facade-owned structs
//! translated field-by-field (the luaur backend's options have no
//! `recursion_limit` field, so it is not forwarded there).

use serde::{DeserializeOwned, Serialize};

use crate::{Error, Lua, Result, Table, Value};

/// Options for [`LuaSerdeExt::to_value_with`] (mirrors
/// `mlua::serde::SerializeOptions`).
#[derive(Debug, Clone, Copy)]
pub struct SerializeOptions {
    /// Maximum nesting depth for containers and newtype wrappers.
    pub recursion_limit: usize,
    /// Attach the array metatable to serialized sequences.
    pub set_array_metatable: bool,
    /// Serialize `None` to [`Value::NULL`] instead of `Nil`.
    pub serialize_none_to_null: bool,
    /// Serialize `()` / unit structs to [`Value::NULL`] instead of `Nil`.
    pub serialize_unit_to_null: bool,
    /// Serialize `serde_json::Number` with arbitrary precision to a Lua number.
    pub detect_serde_json_arbitrary_precision: bool,
}

impl Default for SerializeOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl SerializeOptions {
    /// Returns a new instance with default parameters.
    pub const fn new() -> Self {
        SerializeOptions {
            recursion_limit: 128,
            set_array_metatable: true,
            serialize_none_to_null: true,
            serialize_unit_to_null: true,
            detect_serde_json_arbitrary_precision: false,
        }
    }

    #[must_use]
    pub const fn recursion_limit(mut self, limit: usize) -> Self {
        self.recursion_limit = limit;
        self
    }

    #[must_use]
    pub const fn set_array_metatable(mut self, enabled: bool) -> Self {
        self.set_array_metatable = enabled;
        self
    }

    #[must_use]
    pub const fn serialize_none_to_null(mut self, enabled: bool) -> Self {
        self.serialize_none_to_null = enabled;
        self
    }

    #[must_use]
    pub const fn serialize_unit_to_null(mut self, enabled: bool) -> Self {
        self.serialize_unit_to_null = enabled;
        self
    }

    #[must_use]
    pub const fn detect_serde_json_arbitrary_precision(mut self, enabled: bool) -> Self {
        self.detect_serde_json_arbitrary_precision = enabled;
        self
    }
}

/// Options for [`LuaSerdeExt::from_value_with`] (mirrors
/// `mlua::serde::DeserializeOptions`).
#[derive(Debug, Clone, Copy)]
pub struct DeserializeOptions {
    /// Maximum nesting depth for tables.
    pub recursion_limit: usize,
    /// Error on unsupported table value types instead of skipping them.
    pub deny_unsupported_types: bool,
    /// Error on recursive tables instead of ignoring subsequent visits.
    pub deny_recursive_tables: bool,
    /// Iterate table keys in sorted order.
    pub sort_keys: bool,
    /// Encode empty Lua tables as an array instead of a map.
    pub encode_empty_tables_as_array: bool,
    /// Enable detection of mixed tables.
    pub detect_mixed_tables: bool,
}

impl Default for DeserializeOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl DeserializeOptions {
    /// Returns a new instance with default parameters.
    pub const fn new() -> Self {
        DeserializeOptions {
            recursion_limit: 128,
            deny_unsupported_types: true,
            deny_recursive_tables: true,
            sort_keys: false,
            encode_empty_tables_as_array: false,
            detect_mixed_tables: false,
        }
    }

    #[must_use]
    pub const fn recursion_limit(mut self, limit: usize) -> Self {
        self.recursion_limit = limit;
        self
    }

    #[must_use]
    pub const fn deny_unsupported_types(mut self, enabled: bool) -> Self {
        self.deny_unsupported_types = enabled;
        self
    }

    #[must_use]
    pub const fn deny_recursive_tables(mut self, enabled: bool) -> Self {
        self.deny_recursive_tables = enabled;
        self
    }

    #[must_use]
    pub const fn sort_keys(mut self, enabled: bool) -> Self {
        self.sort_keys = enabled;
        self
    }

    #[must_use]
    pub const fn encode_empty_tables_as_array(mut self, enabled: bool) -> Self {
        self.encode_empty_tables_as_array = enabled;
        self
    }

    #[must_use]
    pub const fn detect_mixed_tables(mut self, enabled: bool) -> Self {
        self.detect_mixed_tables = enabled;
        self
    }
}

/// Conversion between serde types and Lua values (mirrors
/// `mlua::LuaSerdeExt`).
pub trait LuaSerdeExt {
    /// The serde `null` value ([`Value::NULL`]).
    fn null(&self) -> Value;

    /// An empty table with the array metatable attached.
    fn array_metatable(&self) -> Table;

    /// Converts `T` into a [`Value`] with default options.
    fn to_value<T>(&self, t: &T) -> Result<Value>
    where
        T: Serialize + ?Sized,
    {
        self.to_value_with(t, SerializeOptions::new())
    }

    /// Converts `T` into a [`Value`] with `options`.
    fn to_value_with<T>(&self, t: &T, options: SerializeOptions) -> Result<Value>
    where
        T: Serialize + ?Sized;

    /// Deserializes a [`Value`] into `T` with default options.
    #[allow(clippy::wrong_self_convention)]
    fn from_value<T: DeserializeOwned>(&self, value: Value) -> Result<T> {
        self.from_value_with(value, DeserializeOptions::new())
    }

    /// Deserializes a [`Value`] into `T` with `options`.
    #[allow(clippy::wrong_self_convention)]
    fn from_value_with<T: DeserializeOwned>(&self, value: Value, options: DeserializeOptions) -> Result<T>;
}

fn ser_opts_mlua(o: &SerializeOptions) -> mlua_c::serde::SerializeOptions {
    let mut opts = mlua_c::serde::SerializeOptions::default();
    opts.recursion_limit = o.recursion_limit;
    opts.set_array_metatable = o.set_array_metatable;
    opts.serialize_none_to_null = o.serialize_none_to_null;
    opts.serialize_unit_to_null = o.serialize_unit_to_null;
    opts.detect_serde_json_arbitrary_precision = o.detect_serde_json_arbitrary_precision;
    opts
}

fn ser_opts_luaur(o: &SerializeOptions) -> luaur_rt::serde::SerializeOptions {
    let mut opts = luaur_rt::serde::SerializeOptions::default();
    opts.set_array_metatable = o.set_array_metatable;
    opts.serialize_none_to_null = o.serialize_none_to_null;
    opts.serialize_unit_to_null = o.serialize_unit_to_null;
    opts.detect_serde_json_arbitrary_precision = o.detect_serde_json_arbitrary_precision;
    opts
}

fn de_opts_mlua(o: &DeserializeOptions) -> mlua_c::serde::DeserializeOptions {
    let mut opts = mlua_c::serde::DeserializeOptions::default();
    opts.recursion_limit = o.recursion_limit;
    opts.deny_unsupported_types = o.deny_unsupported_types;
    opts.deny_recursive_tables = o.deny_recursive_tables;
    opts.sort_keys = o.sort_keys;
    opts.encode_empty_tables_as_array = o.encode_empty_tables_as_array;
    opts.detect_mixed_tables = o.detect_mixed_tables;
    opts
}

fn de_opts_luaur(o: &DeserializeOptions) -> luaur_rt::serde::DeserializeOptions {
    let mut opts = luaur_rt::serde::DeserializeOptions::default();
    opts.deny_unsupported_types = o.deny_unsupported_types;
    opts.deny_recursive_tables = o.deny_recursive_tables;
    opts.sort_keys = o.sort_keys;
    opts.encode_empty_tables_as_array = o.encode_empty_tables_as_array;
    opts.detect_mixed_tables = o.detect_mixed_tables;
    opts
}

impl LuaSerdeExt for Lua {
    fn null(&self) -> Value {
        Value::NULL
    }

    fn array_metatable(&self) -> Table {
        match self {
            Lua::Mlua(m) => {
                use mlua_c::LuaSerdeExt as _;
                Table::Mlua(m.array_metatable())
            }
            Lua::Luaur(l) => {
                use luaur_rt::LuaSerdeExt as _;
                Table::Luaur(l.array_metatable())
            }
        }
    }

    fn to_value_with<T>(&self, t: &T, options: SerializeOptions) -> Result<Value>
    where
        T: Serialize + ?Sized,
    {
        match self {
            Lua::Mlua(m) => {
                use mlua_c::LuaSerdeExt as _;
                m.to_value_with(t, ser_opts_mlua(&options))
                    .map(Value::from_mlua)
                    .map_err(Error::from)
            }
            Lua::Luaur(l) => {
                use luaur_rt::LuaSerdeExt as _;
                l.to_value_with(t, ser_opts_luaur(&options))
                    .map(Value::from_luaur)
                    .map_err(Error::from)
            }
        }
    }

    fn from_value_with<T: DeserializeOwned>(&self, value: Value, options: DeserializeOptions) -> Result<T> {
        match self {
            Lua::Mlua(m) => {
                use mlua_c::LuaSerdeExt as _;
                m.from_value_with(value.into_mlua()?, de_opts_mlua(&options))
                    .map_err(Error::from)
            }
            Lua::Luaur(l) => {
                use luaur_rt::LuaSerdeExt as _;
                l.from_value_with(value.into_luaur()?, de_opts_luaur(&options))
                    .map_err(Error::from)
            }
        }
    }
}

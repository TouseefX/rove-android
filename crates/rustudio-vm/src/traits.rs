//! Conversion traits (`FromLua`, `IntoLua`, `FromLuaMulti`, `IntoLuaMulti`),
//! `MultiValue` / `Variadic`, `ObjectLike`, and blanket impls matching `mlua` 0.12.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::ffi::{CStr, CString, OsStr, OsString};
use std::hash::{BuildHasher, Hash};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

use bstr::BString;

use crate::{
    AnyUserData, BorrowedBytes, BorrowedStr, Buffer, Error, Function, Integer, LightUserData, Lua,
    LuaString, Number, Result, Table, Thread, UserData, Value, Vector,
};

pub trait MaybeSend {}
impl<T> MaybeSend for T {}
pub trait MaybeSync {}
impl<T> MaybeSync for T {}

pub trait IntoLua: Sized {
    fn into_lua(self, lua: &Lua) -> Result<Value>;
}

pub trait FromLua: Sized {
    fn from_lua(value: Value, lua: &Lua) -> Result<Self>;

    fn from_lua_arg(value: Value, pos: usize, to: Option<&str>, lua: &Lua) -> Result<Self> {
        Self::from_lua(value, lua).map_err(|err| match err {
            Error::BadArgument { .. } => err,
            cause => Error::BadArgument {
                to: to.map(String::from),
                pos,
                name: None,
                cause: std::sync::Arc::new(cause),
            },
        })
    }
}

pub trait IntoLuaMulti: Sized {
    fn into_lua_multi(self, lua: &Lua) -> Result<MultiValue>;
}

pub trait FromLuaMulti: Sized {
    fn from_lua_multi(values: MultiValue, lua: &Lua) -> Result<Self>;

    /// Converts callback arguments starting at 1-based position `i`, tagging
    /// conversion failures with `BadArgument { pos, to }` (matches mlua 0.12).
    #[inline]
    fn from_lua_args(args: MultiValue, i: usize, to: Option<&str>, lua: &Lua) -> Result<Self> {
        let _ = (i, to);
        Self::from_lua_multi(args, lua)
    }
}

#[derive(Default, Debug, Clone)]
pub struct MultiValue(VecDeque<Value>);

impl MultiValue {
    pub const fn new() -> Self {
        Self(VecDeque::new())
    }
    pub fn with_capacity(capacity: usize) -> Self {
        Self(VecDeque::with_capacity(capacity))
    }
    pub fn from_vec(vec: Vec<Value>) -> Self {
        Self(vec.into())
    }
    pub fn into_vec(self) -> Vec<Value> {
        self.0.into()
    }
}

impl Deref for MultiValue {
    type Target = VecDeque<Value>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl DerefMut for MultiValue {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl From<Vec<Value>> for MultiValue {
    fn from(v: Vec<Value>) -> Self {
        Self(v.into())
    }
}
impl From<MultiValue> for Vec<Value> {
    fn from(v: MultiValue) -> Self {
        v.0.into()
    }
}
impl FromIterator<Value> for MultiValue {
    fn from_iter<I: IntoIterator<Item = Value>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}
impl Extend<Value> for MultiValue {
    fn extend<I: IntoIterator<Item = Value>>(&mut self, iter: I) {
        self.0.extend(iter);
    }
}
impl IntoIterator for MultiValue {
    type Item = Value;
    type IntoIter = std::collections::vec_deque::IntoIter<Value>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
impl<'a> IntoIterator for &'a MultiValue {
    type Item = &'a Value;
    type IntoIter = std::collections::vec_deque::Iter<'a, Value>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
impl PartialEq for MultiValue {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Variadic<T>(Vec<T>);

impl<T> Variadic<T> {
    pub const fn new() -> Self {
        Self(Vec::new())
    }
    pub fn with_capacity(capacity: usize) -> Self {
        Self(Vec::with_capacity(capacity))
    }
}
impl<T> Deref for Variadic<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl<T> DerefMut for Variadic<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
impl<T> From<Vec<T>> for Variadic<T> {
    fn from(v: Vec<T>) -> Self {
        Self(v)
    }
}
impl<T> FromIterator<T> for Variadic<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}
impl<T> IntoIterator for Variadic<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
impl<'a, T> IntoIterator for &'a Variadic<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

// ---------------------------------------------------------------- primitives

pub(crate) fn conv_err(from: &'static str, to: &str, message: Option<String>) -> Error {
    Error::FromLuaConversionError {
        from,
        to: to.to_owned(),
        message,
    }
}

impl IntoLua for Value {
    fn into_lua(self, _: &Lua) -> Result<Value> {
        Ok(self)
    }
}
impl IntoLua for &Value {
    fn into_lua(self, _: &Lua) -> Result<Value> {
        Ok(self.clone())
    }
}
impl FromLua for Value {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        Ok(value)
    }
}


impl IntoLua for bool {
    fn into_lua(self, _: &Lua) -> Result<Value> {
        Ok(Value::Boolean(self))
    }
}
impl FromLua for bool {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Boolean(b) => Ok(b),
            Value::Nil => Ok(false),
            _ => Ok(true),
        }
    }
}

impl IntoLua for LightUserData {
    fn into_lua(self, _: &Lua) -> Result<Value> {
        Ok(Value::LightUserData(self))
    }
}
impl FromLua for LightUserData {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::LightUserData(p) => Ok(p),
            other => Err(conv_err(other.type_name(), "lightuserdata", None)),
        }
    }
}

impl IntoLua for Vector {
    fn into_lua(self, _: &Lua) -> Result<Value> {
        Ok(Value::Vector(self))
    }
}
impl FromLua for Vector {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Vector(v) => Ok(v),
            other => Err(conv_err(other.type_name(), "Vector", None)),
        }
    }
}

macro_rules! int_conv {
    ($($t:ty),*) => {$(
        impl IntoLua for $t {
            fn into_lua(self, _: &Lua) -> Result<Value> {
                Ok(Value::Integer(self as Integer))
            }
        }
        impl FromLua for $t {
            fn from_lua(value: Value, _: &Lua) -> Result<Self> {
                match value {
                    Value::Integer(n) => <$t>::try_from(n).map_err(|e| conv_err("integer", stringify!($t), Some(e.to_string()))),
                    Value::Number(n) if n.is_finite() && n.fract() == 0.0 && n >= <$t>::MIN as f64 && n <= <$t>::MAX as f64 => Ok(n as $t),
                    other => Err(conv_err(other.type_name(), stringify!($t), None)),
                }
            }
        }
    )*};
}
int_conv!(i8, u8, i16, u16, i32, u32, i64, isize, usize);
int_conv!(u64);

macro_rules! float_conv {
    ($($t:ty),*) => {$(
        impl IntoLua for $t {
            fn into_lua(self, _: &Lua) -> Result<Value> {
                Ok(Value::Number(self as Number))
            }
        }
        impl FromLua for $t {
            fn from_lua(value: Value, _: &Lua) -> Result<Self> {
                match value {
                    Value::Number(n) => Ok(n as $t),
                    Value::Integer(n) => Ok(n as $t),
                    other => Err(conv_err(other.type_name(), stringify!($t), None)),
                }
            }
        }
    )*};
}
float_conv!(f32, f64);

impl IntoLua for String {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(self.as_bytes())?))
    }
}
impl FromLua for String {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::String(s) => s.to_str().map(|s| s.to_string()),
            other => Err(conv_err(other.type_name(), "String", None)),
        }
    }
}
impl IntoLua for &str {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(self.as_bytes())?))
    }
}
impl IntoLua for Cow<'_, str> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.as_ref().into_lua(lua)
    }
}
impl IntoLua for Box<str> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.as_ref().into_lua(lua)
    }
}
impl FromLua for Box<str> {
    fn from_lua(value: Value, lua: &Lua) -> Result<Self> {
        String::from_lua(value, lua).map(String::into_boxed_str)
    }
}
impl IntoLua for char {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.to_string().into_lua(lua)
    }
}
impl FromLua for char {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::String(s) => {
                let text = s.to_str()?;
                let mut it = text.chars();
                match (it.next(), it.next()) {
                    (Some(c), None) => Ok(c),
                    _ => Err(conv_err("string", "char", Some("expected single character".into()))),
                }
            }
            other => Err(conv_err(other.type_name(), "char", None)),
        }
    }
}

impl IntoLua for CString {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(self.as_bytes())?))
    }
}
impl FromLua for CString {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::String(s) => CString::new(s.as_bytes().to_vec()).map_err(|e| conv_err("string", "CString", Some(e.to_string()))),
            other => Err(conv_err(other.type_name(), "CString", None)),
        }
    }
}
impl IntoLua for &CStr {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(self.to_bytes())?))
    }
}
impl IntoLua for PathBuf {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.to_string_lossy().into_lua(lua)
    }
}
impl FromLua for PathBuf {
    fn from_lua(value: Value, lua: &Lua) -> Result<Self> {
        String::from_lua(value, lua).map(PathBuf::from)
    }
}
impl IntoLua for &Path {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.to_string_lossy().into_lua(lua)
    }
}
impl IntoLua for OsString {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.as_os_str().into_lua(lua)
    }
}
impl FromLua for OsString {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::String(s) => {
                let bytes = s.as_bytes().to_vec();
                #[cfg(unix)]
                {
                    use std::os::unix::ffi::OsStringExt;
                    Ok(OsString::from_vec(bytes))
                }
                #[cfg(not(unix))]
                {
                    Ok(String::from_utf8_lossy(&bytes).into_owned().into())
                }
            }
            other => Err(conv_err(other.type_name(), "OsString", None)),
        }
    }
}
impl IntoLua for BString {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(self)?))
    }
}
impl FromLua for BString {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::String(s) => Ok(s.as_bytes().to_vec().into()),
            Value::Buffer(buf) => Ok(buf.to_vec().into()),
            other => Err(conv_err(other.type_name(), "BString", None)),
        }
    }
}
impl IntoLua for &OsStr {
    #[cfg(unix)]
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        use std::os::unix::ffi::OsStrExt;
        Ok(Value::String(lua.create_string(self.as_bytes())?))
    }
    #[cfg(not(unix))]
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.to_string_lossy().into_lua(lua)
    }
}

// ------------------------------------------------------------------ handles

macro_rules! handle_conv {
    ($t:ty, $variant:ident, $name:literal) => {
        impl IntoLua for $t {
            fn into_lua(self, _: &Lua) -> Result<Value> {
                Ok(Value::$variant(self))
            }
        }
        impl IntoLua for &$t {
            fn into_lua(self, _: &Lua) -> Result<Value> {
                Ok(Value::$variant(self.clone()))
            }
        }
        impl FromLua for $t {
            fn from_lua(value: Value, _: &Lua) -> Result<Self> {
                match value {
                    Value::$variant(v) => Ok(v),
                    other => Err(conv_err(other.type_name(), $name, None)),
                }
            }
        }
    };
}
handle_conv!(LuaString, String, "string");
handle_conv!(Table, Table, "table");
handle_conv!(Function, Function, "function");
handle_conv!(Thread, Thread, "thread");
handle_conv!(AnyUserData, UserData, "userdata");
handle_conv!(Buffer, Buffer, "buffer");

impl<T: UserData + 'static> IntoLua for T {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::UserData(lua.create_userdata(self)?))
    }
}

impl IntoLua for BorrowedStr {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.as_ref().into_lua(lua)
    }
}
impl FromLua for BorrowedStr {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::String(s) => s.to_str(),
            other => Err(conv_err(other.type_name(), "string", None)),
        }
    }
}
impl IntoLua for BorrowedBytes {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(&self)?))
    }
}
impl FromLua for BorrowedBytes {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::String(s) => Ok(s.as_bytes()),
            other => Err(conv_err(other.type_name(), "string", None)),
        }
    }
}

impl IntoLua for Error {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        self.to_string().into_lua(lua)
    }
}
impl FromLua for Error {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Error(e) => Ok(*e),
            other => Ok(Error::RuntimeError(
                other.to_string().unwrap_or_else(|_| format!("{:?}", other)),
            )),
        }
    }
}

// ------------------------------------------------------------- collections

impl<T: IntoLua> IntoLua for Option<T> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        match self {
            Some(v) => v.into_lua(lua),
            None => Ok(Value::Nil),
        }
    }
}
impl<T: FromLua> FromLua for Option<T> {
    fn from_lua(value: Value, lua: &Lua) -> Result<Self> {
        match value {
            Value::Nil => Ok(None),
            v => T::from_lua(v, lua).map(Some),
        }
    }
}

impl<T: IntoLua> IntoLua for Vec<T> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::Table(lua.create_sequence_from(self)?))
    }
}
impl<T: FromLua> FromLua for Vec<T> {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Table(t) => t.sequence_values::<T>().collect(),
            other => Err(conv_err(other.type_name(), "table", None)),
        }
    }
}

impl IntoLua for &[u8] {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(self)?))
    }
}
impl<const N: usize> IntoLua for &[u8; N] {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        Ok(Value::String(lua.create_string(self)?))
    }
}
// Note: like mlua 0.12, by-value `[u8; N]` uses the generic `[T; N]` table impl
// (specializing it conflicts with `[T; N]: IntoLua` under coherence); pass
// `&bytes[..]` / `&[u8; N]` or `Lua::create_string` for a Lua string.

impl<T: IntoLua, const N: usize> IntoLua for [T; N] {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        let t = lua.create_table_with_capacity(N, 0)?;
        for v in self {
            t.raw_push(v.into_lua(lua)?)?;
        }
        Ok(Value::Table(t))
    }
}
impl<T: FromLua, const N: usize> FromLua for [T; N] {
    fn from_lua(value: Value, lua: &Lua) -> Result<Self> {
        let v = Vec::<T>::from_lua(value, lua)?;
        let len = v.len();
        v.try_into().map_err(|_| conv_err("table", "array", Some(format!("expected {N} items, got {len}"))))
    }
}

impl<K: Eq + Hash + IntoLua, V: IntoLua, S: BuildHasher> IntoLua for HashMap<K, V, S> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        let t = lua.create_table_with_capacity(0, self.len())?;
        for (k, v) in self {
            t.raw_set(k.into_lua(lua)?, v.into_lua(lua)?)?;
        }
        Ok(Value::Table(t))
    }
}
impl<K: Eq + Hash + FromLua, V: FromLua, S: BuildHasher + Default> FromLua for HashMap<K, V, S> {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Table(t) => t.pairs::<K, V>().collect(),
            other => Err(conv_err(other.type_name(), "table", None)),
        }
    }
}

impl<K: Ord + IntoLua, V: IntoLua> IntoLua for BTreeMap<K, V> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        let t = lua.create_table_with_capacity(0, self.len())?;
        for (k, v) in self {
            t.raw_set(k.into_lua(lua)?, v.into_lua(lua)?)?;
        }
        Ok(Value::Table(t))
    }
}
impl<K: Ord + FromLua, V: FromLua> FromLua for BTreeMap<K, V> {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Table(t) => t.pairs::<K, V>().collect(),
            other => Err(conv_err(other.type_name(), "table", None)),
        }
    }
}

impl<T: Eq + Hash + IntoLua, S: BuildHasher> IntoLua for HashSet<T, S> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        let t = lua.create_table_with_capacity(0, self.len())?;
        for v in self {
            t.raw_set(v.into_lua(lua)?, true)?;
        }
        Ok(Value::Table(t))
    }
}
impl<T: Eq + Hash + FromLua, S: BuildHasher + Default> FromLua for HashSet<T, S> {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Table(t) => t.pairs::<T, Value>().filter(|kv| !matches!(kv, Ok((_, Value::Boolean(false)) | (_, Value::Nil)))).map(|kv| kv.map(|(k, _)| k)).collect(),
            other => Err(conv_err(other.type_name(), "table", None)),
        }
    }
}
impl<T: Ord + IntoLua> IntoLua for BTreeSet<T> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        let t = lua.create_table_with_capacity(0, self.len())?;
        for v in self {
            t.raw_set(v.into_lua(lua)?, true)?;
        }
        Ok(Value::Table(t))
    }
}
impl<T: Ord + FromLua> FromLua for BTreeSet<T> {
    fn from_lua(value: Value, _: &Lua) -> Result<Self> {
        match value {
            Value::Table(t) => t.pairs::<T, Value>().filter(|kv| !matches!(kv, Ok((_, Value::Boolean(false)) | (_, Value::Nil)))).map(|kv| kv.map(|(k, _)| k)).collect(),
            other => Err(conv_err(other.type_name(), "table", None)),
        }
    }
}

impl<L: IntoLua, R: IntoLua> IntoLua for either::Either<L, R> {
    fn into_lua(self, lua: &Lua) -> Result<Value> {
        match self {
            either::Either::Left(l) => l.into_lua(lua),
            either::Either::Right(r) => r.into_lua(lua),
        }
    }
}
impl<L: FromLua, R: FromLua> FromLua for either::Either<L, R> {
    fn from_lua(value: Value, lua: &Lua) -> Result<Self> {
        match L::from_lua(value.clone(), lua) {
            Ok(l) => Ok(either::Either::Left(l)),
            Err(_) => R::from_lua(value, lua).map(either::Either::Right),
        }
    }
}

// ------------------------------------------------------------------- multi

impl<T: IntoLua> IntoLuaMulti for T {
    fn into_lua_multi(self, lua: &Lua) -> Result<MultiValue> {
        let mut v = MultiValue::with_capacity(1);
        v.push_back(self.into_lua(lua)?);
        Ok(v)
    }
}
impl<T: FromLua> FromLuaMulti for T {
    fn from_lua_multi(mut values: MultiValue, lua: &Lua) -> Result<Self> {
        T::from_lua(values.pop_front().unwrap_or(Value::Nil), lua)
    }

    #[inline]
    fn from_lua_args(mut args: MultiValue, i: usize, to: Option<&str>, lua: &Lua) -> Result<Self> {
        T::from_lua_arg(args.pop_front().unwrap_or(Value::Nil), i, to, lua)
    }
}

impl IntoLuaMulti for MultiValue {
    fn into_lua_multi(self, _: &Lua) -> Result<MultiValue> {
        Ok(self)
    }
}
impl FromLuaMulti for MultiValue {
    fn from_lua_multi(values: MultiValue, _: &Lua) -> Result<Self> {
        Ok(values)
    }
}
impl IntoLuaMulti for &MultiValue {
    fn into_lua_multi(self, _: &Lua) -> Result<MultiValue> {
        Ok(self.clone())
    }
}

impl IntoLuaMulti for () {
    fn into_lua_multi(self, _: &Lua) -> Result<MultiValue> {
        Ok(MultiValue::new())
    }
}
impl FromLuaMulti for () {
    fn from_lua_multi(_: MultiValue, _: &Lua) -> Result<Self> {
        Ok(())
    }
}

impl<T: IntoLua, E: IntoLua> IntoLuaMulti for std::result::Result<T, E> {
    fn into_lua_multi(self, lua: &Lua) -> Result<MultiValue> {
        match self {
            Ok(v) => v.into_lua_multi(lua),
            Err(e) => e.into_lua_multi(lua),
        }
    }
}

impl<T: IntoLua> IntoLuaMulti for Variadic<T> {
    fn into_lua_multi(self, lua: &Lua) -> Result<MultiValue> {
        let mut out = MultiValue::with_capacity(self.len());
        for v in self.0 {
            let lv = v.into_lua(lua)?;
            if !lv.is_nil() {
                out.push_back(lv);
            } else {
                out.push_back(Value::Nil);
            }
        }
        Ok(out)
    }
}
impl<T: FromLua> FromLuaMulti for Variadic<T> {
    fn from_lua_multi(values: MultiValue, lua: &Lua) -> Result<Self> {
        values.into_iter().map(|v| T::from_lua(v, lua)).collect()
    }
}

// Like mlua 0.12 (`impl_tuple!`), every element except the last is a single
// value (`IntoLua`/`FromLua`) and the last is multi (`IntoLuaMulti`/`FromLuaMulti`),
// so `()`, nested tuples, `MultiValue`, `Variadic<T>`, and generic `A: FromLuaMulti`
// tails all work as callback arguments.
macro_rules! tuple_conv {
    () => {};
    ($last:ident $($name:ident)*) => {
        tuple_conv!($($name)*);
        tuple_conv_impl!($($name)* $last);
    };
}
macro_rules! tuple_conv_impl {
    ($last:ident $($name:ident)*) => {
        impl<$($name,)* $last> IntoLuaMulti for ($($name,)* $last,)
        where
            $($name: IntoLua,)*
            $last: IntoLuaMulti,
        {
            #[allow(non_snake_case)]
            fn into_lua_multi(self, lua: &Lua) -> Result<MultiValue> {
                let ($($name,)* $last,) = self;
                let mut out = MultiValue::new();
                $(out.push_back($name.into_lua(lua)?);)*
                out.extend($last.into_lua_multi(lua)?);
                Ok(out)
            }
        }
        impl<$($name,)* $last> FromLuaMulti for ($($name,)* $last,)
        where
            $($name: FromLua,)*
            $last: FromLuaMulti,
        {
            #[allow(non_snake_case)]
            fn from_lua_multi(mut values: MultiValue, lua: &Lua) -> Result<Self> {
                $(let $name = FromLua::from_lua(values.pop_front().unwrap_or(Value::Nil), lua)?;)*
                let $last = FromLuaMulti::from_lua_multi(values, lua)?;
                Ok(($($name,)* $last,))
            }

            #[allow(unused_mut, non_snake_case)]
            fn from_lua_args(mut args: MultiValue, mut i: usize, to: Option<&str>, lua: &Lua) -> Result<Self> {
                $(
                    let $name = FromLua::from_lua_arg(args.pop_front().unwrap_or(Value::Nil), i, to, lua)?;
                    i += 1;
                )*
                let $last = FromLuaMulti::from_lua_args(args, i, to, lua)?;
                Ok(($($name,)* $last,))
            }
        }
    };
}
tuple_conv!(A B C D E F G H I J K L M N O P);

// --------------------------------------------------------------- ObjectLike

pub trait ObjectLike {
    fn get<V: FromLua>(&self, key: impl IntoLua) -> Result<V>;
    fn set(&self, key: impl IntoLua, value: impl IntoLua) -> Result<()>;
    fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R>;
    fn call_method<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R>;
    fn call_function<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R>;

    /// Converts the object to a string, invoking `__tostring` if present
    /// (mirrors `mlua::ObjectLike::to_string`).
    fn to_string(&self) -> Result<String>;
}

impl ObjectLike for AnyUserData {
    fn get<V: FromLua>(&self, key: impl IntoLua) -> Result<V> { AnyUserData::get(self, key) }
    fn set(&self, key: impl IntoLua, value: impl IntoLua) -> Result<()> { AnyUserData::set(self, key, value) }
    fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R> { AnyUserData::call(self, args) }
    fn call_method<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> { AnyUserData::call_method(self, name, args) }
    fn call_function<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> { AnyUserData::call_function(self, name, args) }
    fn to_string(&self) -> Result<String> { Value::UserData(self.clone()).to_string() }
}
impl ObjectLike for Table {
    fn get<V: FromLua>(&self, key: impl IntoLua) -> Result<V> { Table::get(self, key) }
    fn set(&self, key: impl IntoLua, value: impl IntoLua) -> Result<()> { Table::set(self, key, value) }
    fn call<R: FromLuaMulti>(&self, args: impl IntoLuaMulti) -> Result<R> { Table::call(self, args) }
    fn call_method<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> { Table::call_method(self, name, args) }
    fn call_function<R: FromLuaMulti>(&self, name: &str, args: impl IntoLuaMulti) -> Result<R> { Table::call_function(self, name, args) }
    fn to_string(&self) -> Result<String> { Value::Table(self.clone()).to_string() }
}

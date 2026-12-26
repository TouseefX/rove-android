//! Unified [`Error`] / [`Result`] surface mirroring `mlua` 0.12.

use std::fmt;
use std::sync::Arc;

pub type Result<T> = std::result::Result<T, Error>;
pub type DynStdError = dyn std::error::Error + Send + Sync + 'static;

/// An error that can occur during navigation in the Luau
/// `require-by-string` system (mirrors mlua's `NavigateError`).
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum NavigateError {
    /// The path is ambiguous (more than one candidate matches).
    Ambiguous,
    /// The requested path could not be found.
    NotFound,
    /// Another error occurred during navigation.
    Other(Error),
}

#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Error {
    SyntaxError {
        message: String,
        incomplete_input: bool,
    },
    RuntimeError(String),
    MemoryError(String),
    GarbageCollectorError(String),
    SafetyError(String),
    MemoryControlNotAvailable,
    RecursiveMutCallback,
    CallbackDestructed,
    StackError,
    BindError,
    BadArgument {
        to: Option<String>,
        pos: usize,
        name: Option<String>,
        cause: Arc<Error>,
    },
    FromLuaConversionError {
        from: &'static str,
        to: String,
        message: Option<String>,
    },
    ToLuaConversionError {
        from: &'static str,
        to: &'static str,
        message: Option<String>,
    },
    CoroutineUnresumable,
    CoroutineInactive,
    UserDataTypeMismatch,
    UserDataDestructed,
    UserDataBorrowError,
    UserDataBorrowMutError,
    MismatchedRegistryKey,
    PreviouslyResumedPanic,
    ExternalError(Arc<DynStdError>),
    WithContext {
        context: String,
        cause: Arc<Error>,
    },
    CallbackError {
        traceback: String,
        cause: Arc<Error>,
    },
}

impl Error {
    pub fn runtime<S: fmt::Display>(message: S) -> Self {
        Error::RuntimeError(message.to_string())
    }

    pub fn external<T: Into<Box<DynStdError>>>(err: T) -> Self {
        let boxed: Box<DynStdError> = err.into();
        match boxed.downcast::<Self>() {
            Ok(err) => *err,
            Err(boxed) => Error::ExternalError(boxed.into()),
        }
    }

    pub fn from_reason<S: Into<String>>(reason: S) -> Self {
        Error::RuntimeError(reason.into())
    }

    pub fn downcast_ref<T: std::error::Error + 'static>(&self) -> Option<&T> {
        match self {
            Error::ExternalError(err) => err.downcast_ref(),
            Error::BadArgument { cause, .. }
            | Error::CallbackError { cause, .. }
            | Error::WithContext { cause, .. } => cause.downcast_ref(),
            _ => None,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::SyntaxError { message, .. } => write!(f, "{message}"),
            Error::RuntimeError(msg) => write!(f, "{msg}"),
            Error::MemoryError(msg) => write!(f, "memory error: {msg}"),
            Error::GarbageCollectorError(msg) => write!(f, "garbage collector error: {msg}"),
            Error::SafetyError(msg) => write!(f, "safety error: {msg}"),
            Error::MemoryControlNotAvailable => write!(f, "memory control not available"),
            Error::RecursiveMutCallback => write!(f, "mutable callback called recursively"),
            Error::CallbackDestructed => write!(f, "a destructed callback or userdata method was called"),
            Error::StackError => write!(f, "out of Lua stack slots"),
            Error::BindError => write!(f, "too many arguments to Function::bind"),
            Error::BadArgument { to, pos, name, cause } => {
                if let Some(name) = name {
                    write!(f, "bad argument `{name}`")?;
                } else {
                    write!(f, "bad argument #{pos}")?;
                }
                if let Some(to) = to {
                    write!(f, " to `{to}`")?;
                }
                write!(f, ": {cause}")
            }
            Error::FromLuaConversionError { from, to, message } => {
                write!(f, "error converting Lua {from} to {to}")?;
                if let Some(m) = message {
                    write!(f, " ({m})")?;
                }
                Ok(())
            }
            Error::ToLuaConversionError { from, to, message } => {
                write!(f, "error converting {from} to Lua {to}")?;
                if let Some(m) = message {
                    write!(f, " ({m})")?;
                }
                Ok(())
            }
            Error::CoroutineUnresumable | Error::CoroutineInactive => write!(f, "cannot resume this coroutine"),
            Error::UserDataTypeMismatch => write!(f, "userdata type mismatch"),
            Error::UserDataDestructed => write!(f, "userdata used after being destructed"),
            Error::UserDataBorrowError => write!(f, "userdata already mutably borrowed"),
            Error::UserDataBorrowMutError => write!(f, "userdata already borrowed"),
            Error::MismatchedRegistryKey => write!(f, "registry key used with the wrong Lua instance"),
            Error::PreviouslyResumedPanic => write!(f, "previously resumed panic returned again"),
            Error::ExternalError(err) => write!(f, "{err}"),
            Error::WithContext { context, cause } => write!(f, "{context}\n{cause}"),
            Error::CallbackError { traceback, cause } => {
                write!(f, "{cause}")?;
                if !traceback.is_empty() {
                    write!(f, "\n{traceback}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::ExternalError(err) => Some(&**err),
            Error::CallbackError { cause, .. } => Some(&**cause),
            Error::WithContext { cause, .. } => Some(&**cause),
            Error::BadArgument { cause, .. } => Some(&**cause),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct ExternalMessage(String);
impl fmt::Display for ExternalMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ExternalMessage {}

impl From<mlua_c::Error> for Error {
    fn from(e: mlua_c::Error) -> Self {
        use mlua_c::Error as M;
        match e {
            M::SyntaxError { message, incomplete_input } => Error::SyntaxError { message, incomplete_input },
            M::RuntimeError(s) => Error::RuntimeError(s),
            M::MemoryError(s) => Error::MemoryError(s),
            M::SafetyError(s) => Error::SafetyError(s),
            M::MemoryControlNotAvailable => Error::MemoryControlNotAvailable,
            M::RecursiveMutCallback => Error::RecursiveMutCallback,
            M::CallbackDestructed => Error::CallbackDestructed,
            M::StackError => Error::StackError,
            M::BindError => Error::BindError,
            M::BadArgument { to, pos, name, cause } => Error::BadArgument {
                to,
                pos,
                name,
                cause: Arc::new(Error::from((*cause).clone())),
            },
            M::FromLuaConversionError { from, to, message } => Error::FromLuaConversionError { from, to, message },
            M::CoroutineUnresumable => Error::CoroutineUnresumable,
            M::UserDataTypeMismatch => Error::UserDataTypeMismatch,
            M::UserDataDestructed => Error::UserDataDestructed,
            M::UserDataBorrowError => Error::UserDataBorrowError,
            M::UserDataBorrowMutError => Error::UserDataBorrowMutError,
            M::MismatchedRegistryKey => Error::MismatchedRegistryKey,
            M::PreviouslyResumedPanic => Error::PreviouslyResumedPanic,
            M::WithContext { context, cause } => Error::WithContext {
                context,
                cause: Arc::new(Error::from((*cause).clone())),
            },
            M::CallbackError { traceback, cause } => Error::CallbackError {
                traceback,
                cause: Arc::new(Error::from((*cause).clone())),
            },
            // mlua without `error-send` erases Send+Sync on DynStdError; keep
            // the message in a Send+Sync wrapper so facade Error stays Send+Sync.
            M::ExternalError(err) => Error::ExternalError(Arc::new(ExternalMessage(err.to_string()))),
            other => Error::RuntimeError(other.to_string()),
        }
    }
}

impl From<Error> for mlua_c::Error {
    fn from(e: Error) -> Self {
        use mlua_c::Error as M;
        match e {
            Error::SyntaxError { message, incomplete_input } => M::SyntaxError { message, incomplete_input },
            Error::RuntimeError(s) => M::RuntimeError(s),
            Error::MemoryError(s) => M::MemoryError(s),
            // LUA_ERRGCMM does not exist on Luau (mlua gates it to lua52/lua53).
            Error::GarbageCollectorError(s) => M::RuntimeError(s),
            Error::SafetyError(s) => M::SafetyError(s),
            Error::MemoryControlNotAvailable => M::MemoryControlNotAvailable,
            Error::RecursiveMutCallback => M::RecursiveMutCallback,
            Error::CallbackDestructed => M::CallbackDestructed,
            Error::StackError => M::StackError,
            Error::BindError => M::BindError,
            Error::BadArgument { to, pos, name, cause } => M::BadArgument {
                to,
                pos,
                name,
                cause: Arc::new(mlua_c::Error::from((*cause).clone())),
            },
            Error::FromLuaConversionError { from, to, message } => M::FromLuaConversionError { from, to, message },
            // mlua 0.12 removed ToLuaConversionError.
            Error::ToLuaConversionError { from, to, message } => M::RuntimeError(
                message.unwrap_or_else(|| format!("error converting {from} to {to}")),
            ),
            Error::CoroutineUnresumable => M::CoroutineUnresumable,
            Error::CoroutineInactive => M::CoroutineUnresumable,
            Error::UserDataTypeMismatch => M::UserDataTypeMismatch,
            Error::UserDataDestructed => M::UserDataDestructed,
            Error::UserDataBorrowError => M::UserDataBorrowError,
            Error::UserDataBorrowMutError => M::UserDataBorrowMutError,
            Error::MismatchedRegistryKey => M::MismatchedRegistryKey,
            Error::PreviouslyResumedPanic => M::PreviouslyResumedPanic,
            Error::WithContext { context, cause } => M::WithContext {
                context,
                cause: Arc::new(mlua_c::Error::from((*cause).clone())),
            },
            Error::CallbackError { traceback, cause } => M::CallbackError {
                traceback,
                cause: Arc::new(mlua_c::Error::from((*cause).clone())),
            },
            Error::ExternalError(err) => M::ExternalError(err),
        }
    }
}

impl From<luaur_rt::Error> for Error {
    fn from(e: luaur_rt::Error) -> Self {
        use luaur_rt::Error as L;
        match e {
            L::SyntaxError { message, incomplete_input } => Error::SyntaxError { message, incomplete_input },
            L::RuntimeError(s) => Error::RuntimeError(s),
            L::MemoryError(s) => Error::MemoryError(s),
            L::FromLuaConversionError { from, to, message } => Error::FromLuaConversionError { from, to, message },
            L::ToLuaConversionError { from, to, message } => Error::ToLuaConversionError { from, to, message },
            L::BadArgument { to, pos, name, cause } => Error::BadArgument {
                to,
                pos,
                name,
                cause: Arc::new(Error::from((*cause).clone())),
            },
            L::UserDataTypeMismatch => Error::UserDataTypeMismatch,
            L::UserDataDestructed => Error::UserDataDestructed,
            L::CallbackDestructed => Error::CallbackDestructed,
            L::UserDataBorrowError => Error::UserDataBorrowError,
            L::UserDataBorrowMutError => Error::UserDataBorrowMutError,
            L::CoroutineUnresumable => Error::CoroutineUnresumable,
            L::MismatchedRegistryKey => Error::MismatchedRegistryKey,
            L::RecursiveMutCallback => Error::RecursiveMutCallback,
            L::PreviouslyResumedPanic => Error::PreviouslyResumedPanic,
            L::WithContext { context, cause } => Error::WithContext {
                context,
                cause: Arc::new(Error::from((*cause).clone())),
            },
            L::CallbackError { traceback, cause } => Error::CallbackError {
                traceback,
                cause: Arc::new(Error::from((*cause).clone())),
            },
            L::ExternalError(err) => Error::ExternalError(err),
            other => Error::RuntimeError(other.to_string()),
        }
    }
}

impl From<Error> for luaur_rt::Error {
    fn from(e: Error) -> Self {
        use luaur_rt::Error as L;
        match e {
            Error::SyntaxError { message, incomplete_input } => L::SyntaxError { message, incomplete_input },
            Error::RuntimeError(s) => L::RuntimeError(s),
            Error::MemoryError(s) => L::MemoryError(s),
            Error::RecursiveMutCallback => L::RecursiveMutCallback,
            Error::CallbackDestructed => L::CallbackDestructed,
            Error::FromLuaConversionError { from, to, message } => L::FromLuaConversionError { from, to, message },
            Error::ToLuaConversionError { from, to, message } => L::ToLuaConversionError { from, to, message },
            Error::CoroutineUnresumable | Error::CoroutineInactive => L::CoroutineUnresumable,
            Error::UserDataTypeMismatch => L::UserDataTypeMismatch,
            Error::UserDataDestructed => L::UserDataDestructed,
            Error::UserDataBorrowError => L::UserDataBorrowError,
            Error::UserDataBorrowMutError => L::UserDataBorrowMutError,
            Error::MismatchedRegistryKey => L::MismatchedRegistryKey,
            Error::PreviouslyResumedPanic => L::PreviouslyResumedPanic,
            Error::ExternalError(err) => L::ExternalError(err),
            Error::WithContext { context, cause } => L::WithContext {
                context,
                cause: Arc::new(luaur_rt::Error::from((*cause).clone())),
            },
            Error::CallbackError { traceback, cause } => L::CallbackError {
                traceback,
                cause: Arc::new(luaur_rt::Error::from((*cause).clone())),
            },
            Error::BadArgument { to, pos, name, cause } => L::BadArgument {
                to,
                pos,
                name,
                cause: Arc::new(luaur_rt::Error::from((*cause).clone())),
            },
            other => L::RuntimeError(other.to_string()),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::external(e)
    }
}
impl From<&str> for Error {
    fn from(s: &str) -> Self {
        Error::RuntimeError(s.to_owned())
    }
}
impl From<String> for Error {
    fn from(s: String) -> Self {
        Error::RuntimeError(s)
    }
}

pub trait ExternalError {
    fn into_lua_err(self) -> Error;
}
impl<E: Into<Box<DynStdError>>> ExternalError for E {
    fn into_lua_err(self) -> Error {
        Error::external(self)
    }
}

pub trait ExternalResult<T> {
    fn into_lua_err(self) -> Result<T>;
}
impl<T, E: ExternalError> ExternalResult<T> for std::result::Result<T, E> {
    fn into_lua_err(self) -> Result<T> {
        self.map_err(ExternalError::into_lua_err)
    }
}

pub trait ErrorContext: Sized {
    fn context<C: fmt::Display>(self, context: C) -> Self;
    fn with_context<C: fmt::Display>(self, f: impl FnOnce(&Error) -> C) -> Self;
}

impl ErrorContext for Error {
    fn context<C: fmt::Display>(self, context: C) -> Self {
        let context = context.to_string();
        match self {
            Error::WithContext { cause, .. } => Error::WithContext { context, cause },
            _ => Error::WithContext {
                context,
                cause: Arc::new(self),
            },
        }
    }

    fn with_context<C: fmt::Display>(self, f: impl FnOnce(&Error) -> C) -> Self {
        let context = f(&self).to_string();
        self.context(context)
    }
}

impl<T> ErrorContext for Result<T> {
    fn context<C: fmt::Display>(self, context: C) -> Self {
        self.map_err(|err| err.context(context))
    }

    fn with_context<C: fmt::Display>(self, f: impl FnOnce(&Error) -> C) -> Self {
        self.map_err(|err| err.with_context(f))
    }
}

pub use ErrorContext as ResultContext;

impl From<std::str::Utf8Error> for Error {
    fn from(e: std::str::Utf8Error) -> Self {
        Error::external(e)
    }
}
impl From<std::string::FromUtf8Error> for Error {
    fn from(e: std::string::FromUtf8Error) -> Self {
        Error::external(e)
    }
}
impl From<std::net::AddrParseError> for Error {
    fn from(e: std::net::AddrParseError) -> Self {
        Error::external(e)
    }
}
impl From<std::num::TryFromIntError> for Error {
    fn from(e: std::num::TryFromIntError) -> Self {
        Error::external(e)
    }
}
impl From<std::num::ParseIntError> for Error {
    fn from(e: std::num::ParseIntError) -> Self {
        Error::external(e)
    }
}
impl From<std::num::ParseFloatError> for Error {
    fn from(e: std::num::ParseFloatError) -> Self {
        Error::external(e)
    }
}

//! The [`Compiler`] builder. Mirrors `mlua::Compiler`.
//!
//! Luau compiles *source* to bytecode through a set of compile-time options
//! (optimization level, debug level, the `vector` library/ctor/type names used
//! to enable vector fastcalls, the set of globals treated as mutable, etc.).
//! mlua exposes these as a fluent `Compiler` builder; this is the luaur-rt
//! equivalent, built directly on `luaur_compiler`'s [`CompileOptions`].
//!
//! A [`Compiler`] owns the C strings backing the pointer fields of
//! `CompileOptions` (the VM reads raw `*const c_char` pointers), so it must be
//! kept alive while a chunk built with it is compiled. [`Chunk::set_compiler`]
//! / [`Lua::set_compiler`] store it for exactly that scope.

use std::ffi::CString;

use luaur_compiler::records::compile_options::CompileOptions;

/// Luau bytecode compiler options, mirroring `mlua::Compiler`.
///
/// Construct with [`Compiler::new`], tune with the `set_*` builder methods, and
/// attach to a chunk with [`Chunk::set_compiler`](crate::Chunk::set_compiler)
/// (or to the whole VM with [`Lua::set_compiler`](crate::Lua::set_compiler)).
///
/// ```
/// use luaur_rt::Compiler;
/// let _c = Compiler::new()
///     .set_optimization_level(2)
///     .set_debug_level(1)
///     .set_vector_ctor("vector");
/// ```
#[derive(Debug, Clone)]
pub struct Compiler {
    optimization_level: u8,
    debug_level: u8,
    type_info_level: u8,
    coverage_level: u8,
    vector_lib: Option<CString>,
    vector_ctor: Option<CString>,
    vector_type: Option<CString>,
    mutable_globals: Vec<CString>,
}

impl Default for Compiler {
    fn default() -> Self {
        Self::new()
    }
}

impl Compiler {
    /// Create a `Compiler` with Luau's default options (optimization level 1,
    /// debug level 1). Mirrors `mlua::Compiler::new`.
    pub fn new() -> Self {
        let defaults = CompileOptions::default();
        Compiler {
            optimization_level: defaults.optimization_level as u8,
            debug_level: defaults.debug_level as u8,
            type_info_level: defaults.type_info_level as u8,
            coverage_level: defaults.coverage_level as u8,
            vector_lib: None,
            vector_ctor: None,
            vector_type: None,
            mutable_globals: Vec::new(),
        }
    }

    /// Set the optimization level (0..=2). Mirrors
    /// `mlua::Compiler::set_optimization_level`.
    pub fn set_optimization_level(mut self, level: u8) -> Self {
        self.optimization_level = level;
        self
    }

    /// Set the debug level (0..=2). Mirrors `mlua::Compiler::set_debug_level`.
    pub fn set_debug_level(mut self, level: u8) -> Self {
        self.debug_level = level;
        self
    }

    /// Set the type-info level. Mirrors `mlua::Compiler::set_type_info_level`.
    pub fn set_type_info_level(mut self, level: u8) -> Self {
        self.type_info_level = level;
        self
    }

    /// Set the coverage level (0..=2). Mirrors
    /// `mlua::Compiler::set_coverage_level`.
    pub fn set_coverage_level(mut self, level: u8) -> Self {
        self.coverage_level = level;
        self
    }

    /// Set the library name whose members are recognized as vector operations
    /// (enables vector fastcalls). Mirrors `mlua::Compiler::set_vector_lib`.
    pub fn set_vector_lib(mut self, lib: impl AsRef<[u8]>) -> Self {
        self.vector_lib = CString::new(lib.as_ref()).ok();
        self
    }

    /// Set the constructor name used to build vectors (enables compiling
    /// `vector(...)` calls to the `vector` type). Mirrors
    /// `mlua::Compiler::set_vector_ctor`.
    pub fn set_vector_ctor(mut self, ctor: impl AsRef<[u8]>) -> Self {
        let ctor = ctor.as_ref();
        // Like mlua: "Vector3.new" names library "Vector3" and ctor "new".
        let split = ctor.iter().position(|&b| b == b'.');
        if let Some(dot) = split {
            self.vector_lib = CString::new(&ctor[..dot]).ok();
            self.vector_ctor = CString::new(&ctor[dot + 1..]).ok();
        } else {
            self.vector_lib = None;
            self.vector_ctor = CString::new(ctor).ok();
        }
        self
    }

    /// Set the user vector *type* name used for field/method fastcalls.
    /// Mirrors `mlua::Compiler::set_vector_type`.
    pub fn set_vector_type(mut self, ty: impl AsRef<[u8]>) -> Self {
        self.vector_type = CString::new(ty.as_ref()).ok();
        self
    }

    /// Set the list of globals the compiler is allowed to treat as mutable
    /// (so it won't constant-fold reads of them). Mirrors
    /// `mlua::Compiler::set_mutable_globals`.
    pub fn set_mutable_globals<I, S>(mut self, globals: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<[u8]>,
    {
        self.mutable_globals = globals
            .into_iter()
            .filter_map(|g| CString::new(g.as_ref()).ok())
            .collect();
        self
    }

    /// Build a [`CompileOptions`] view over `self`. The returned options borrow
    /// the C strings owned by `self`, so `self` must outlive the compile call.
    ///
    /// The `null`-terminated pointer array for `mutable_globals` is built into
    /// `scratch`, which must also outlive the returned options.
    pub(crate) fn to_options<'a>(
        &'a self,
        scratch: &'a mut Vec<*const core::ffi::c_char>,
    ) -> CompileOptions {
        let mut options = CompileOptions::default();
        options.optimization_level = self.optimization_level as core::ffi::c_int;
        options.debug_level = self.debug_level as core::ffi::c_int;
        options.type_info_level = self.type_info_level as core::ffi::c_int;
        options.coverage_level = self.coverage_level as core::ffi::c_int;
        if let Some(s) = &self.vector_lib {
            options.vector_lib = s.as_ptr();
        }
        if let Some(s) = &self.vector_ctor {
            options.vector_ctor = s.as_ptr();
        }
        if let Some(s) = &self.vector_type {
            options.vector_type = s.as_ptr();
        }
        if !self.mutable_globals.is_empty() {
            scratch.clear();
            for g in &self.mutable_globals {
                scratch.push(g.as_ptr());
            }
            scratch.push(core::ptr::null());
            options.mutable_globals = scratch.as_ptr();
        }
        options
    }
}

impl Compiler {
    /// Compile Luau `source` to binary bytecode using these options.
    /// Mirrors `mlua::chunk::Compiler::compile`.
    pub fn compile(&self, source: impl AsRef<[u8]>) -> crate::Result<Vec<u8>> {
        use luaur_ast::records::parse_options::ParseOptions;
        use luaur_bytecode::records::bytecode_encoder::BytecodeEncoder;
        use luaur_compiler::functions::compile::compile as compiler_compile;

        struct NoopEncoder;
        impl BytecodeEncoder for NoopEncoder {
            fn encode(&mut self, _data: &mut [u32]) {}
        }

        let mut scratch: Vec<*const core::ffi::c_char> = Vec::new();
        let options = self.to_options(&mut scratch);
        let owned = String::from_utf8_lossy(source.as_ref()).into_owned();
        let mut enc = NoopEncoder;
        let blob = compiler_compile(
            &owned,
            &options,
            &ParseOptions::default(),
            &mut enc as *mut dyn BytecodeEncoder,
        );
        let bytes = blob.into_bytes();
        if bytes.first() == Some(&0u8) {
            let message = String::from_utf8_lossy(&bytes[1..]).into_owned();
            let incomplete_input = message.contains("<eof>");
            return Err(crate::Error::SyntaxError {
                message,
                incomplete_input,
            });
        }
        Ok(bytes)
    }
}

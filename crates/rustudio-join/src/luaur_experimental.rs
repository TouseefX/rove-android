//! Opt-in groundwork for a luaur backend. Not used by the game or join path.
//!
//! This isolated loader exists to test the actual client bytecode normalizer
//! and luaur together. It deliberately cannot select the production VM, and
//! its caller must authenticate its inputs: normalization is not a verifier.
use luaur_rt::{Function, Lua, Table};
use luaur_vm::functions::{
    lua_error::lua_error, lua_setsafeenv::lua_setsafeenv, luau_load::luau_load,
};

/// Build a fresh luaur VM and load an authenticated, normalized binary chunk.
///
/// # Safety
/// `bytes` must be trusted bytecode authenticated for this purpose. The
/// normalizer and the extra compatibility checks are NOT a complete Luau
/// verifier, and the raw luaur loader assumes valid compiler-produced input.
/// Callers must separately ensure sandbox and watchdog semantics are suitable
/// for their use. This function is currently only used by synthetic tests.
#[allow(dead_code)]
pub(crate) unsafe fn load_authenticated(
    bytes: &[u8],
    environment: impl FnOnce(&Lua) -> luaur_rt::Result<Table>,
) -> Result<Function, String> {
    let normalized = crate::bytecode_format::normalize_for_luaur(bytes)
        .map_err(|e| e.reason().to_owned())?;
    let lua = Lua::new();
    let env = environment(&lua).map_err(|e| e.to_string())?;

    // The pinned luaur loader currently resolves imports via state globals
    // rather than the supplied environment when safeenv is enabled. Disable
    // import caching on *both* tables in this dedicated VM, so lookups use the
    // closure's environment at execution time. This is a narrow workaround,
    // not proof that the overall game sandbox or callbacks are compatible.
    lua.set_safeenv(false);
    unsafe {
        lua.exec_raw(env, |state| {
            lua_setsafeenv(state, 1, 0);
            let status = luau_load(
                state,
                b"=experimental-luaur\0".as_ptr().cast(),
                normalized.bytes.as_ptr().cast(),
                normalized.bytes.len(),
                1,
            );
            if status != 0 {
                lua_error(state);
            }
        })
    }
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALCULATION: &[u8] = include_bytes!("../tests/fixtures/luau-v9/calculation.luac");
    const PCALL_V13: &[u8] = include_bytes!("../tests/fixtures/luaur-v13-v14/c1_pcall.v13.bc");
    const PCALL_V14: &[u8] = include_bytes!("../tests/fixtures/luaur-v13-v14/c1_pcall.v14.bc");

    #[test]
    fn client_fixture_runs_in_a_fresh_environment() {
        let function = unsafe {
            load_authenticated(CALCULATION, |lua| {
                let env = lua.create_table();
                env.set("bit32", lua.globals().get::<Table>("bit32")?)?;
                Ok(env)
            })
        }
        .unwrap();
        let answer: f64 = function.call((4.0, 5.0)).unwrap();
        assert_eq!(answer, 4670.0);
    }

    #[test]
    fn safeenv_imports_cannot_use_the_host_globals() {
        let function = unsafe {
            load_authenticated(CALCULATION, |lua| {
                let actual: Table = lua.globals().get("bit32")?;
                let host = lua.create_table();
                host.set("bxor", lua.create_function(|_, (_a, _b): (f64, f64)| Ok(123.0))?)?;
                lua.globals().set("bit32", host)?;
                let env = lua.create_table();
                env.set("bit32", actual)?;
                // Simulate both tables having been marked safe by a caller.
                lua.exec_raw::<(), _>(env.clone(), |state| lua_setsafeenv(state, 1, 1))?;
                lua.set_safeenv(true);
                Ok(env)
            })
        }
        .unwrap();
        let answer: f64 = function.call((4.0, 5.0)).unwrap();
        assert_eq!(answer, 4670.0);
    }

    #[test]
    fn rejects_malformed_and_unsupported_constants_before_loading() {
        assert!(crate::bytecode_format::normalize_for_luaur(&CALCULATION[..2]).is_err());

        // One v13 proto, a RETURN instruction and one double-vector constant.
        // This is structurally parseable, but luaur's loader lacks tag 11.
        let mut proto = vec![1, 0, 0, 0, 0, 0, 1, 22, 0, 1, 0, 1, 11];
        proto.extend_from_slice(&[0; 32]);
        proto.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let mut module = vec![13, 3, 0, 0, 1, proto.len() as u8];
        module.extend_from_slice(&proto);
        module.push(0); // main proto
        let error = match crate::bytecode_format::normalize_for_luaur(&module) {
            Ok(_) => panic!("double-vector constant must be rejected"),
            Err(error) => error.reason(),
        };
        assert_eq!(error, "unsupported-luaur-vector-constant");
    }

    #[test]
    fn game_style_binary_executes_ported_vector3_host() {
        // Compile with the game's optimization-1 mlua compiler configuration,
        // then run those binary bytes in the luaur adapter with
        // its Vector3 host installed. This is a fixture, not a live script.
        let source = r#"
            local a, b = Vector3.new(3, 4, 0), Vector3.new(0, 0, 2)
            local c = a:Cross(b)
            return typeof(a), a.Magnitude, a:Dot(b), c.X, c.Y, (a + b).Z
        "#;
        let bytes = mlua::chunk::Compiler::new()
            .set_optimization_level(1)
            .set_debug_level(1)
            .set_vector_ctor("Vector3.new")
            .set_vector_type("Vector3")
            .set_mutable_globals(["Game", "Workspace", "_G", "game", "plugin", "script", "shared", "workspace"])
            .compile(source).unwrap();
        let function = unsafe {
            load_authenticated(&bytes, |lua| {
                super::vector3_tests::install(lua)?;
                Ok(lua.globals())
            })
        }.unwrap();
        let value: (String, f64, f64, f64, f64, f64) = function.call(()).unwrap();
        assert_eq!(value, ("Vector3".to_string(), 5., 0., 8., -6., 2.));
    }

    #[test]
    fn accepts_v13_and_rejects_the_actual_unsupported_instruction() {
        crate::bytecode_format::normalize_for_luaur(PCALL_V13).expect("v13 fixture");
        // v13 and v14 share the framing used by this fixture; the header
        // change tests that v14 alone is not treated as an unsupported opcode.
        let mut v14_without_fastpcall = PCALL_V13.to_vec();
        v14_without_fastpcall[0] = 14;
        crate::bytecode_format::normalize_for_luaur(&v14_without_fastpcall)
            .expect("v14 with supported instructions");
        let function = unsafe {
            load_authenticated(&v14_without_fastpcall, |lua| Ok(lua.globals()))
        }.unwrap();
        function.call::<()>(()).expect("v14 fixture executes");
        let reason = match crate::bytecode_format::normalize_for_luaur(PCALL_V14) {
            Ok(_) => panic!("v14 fixture contains FASTPCALL"),
            Err(error) => error.reason(),
        };
        assert_eq!(reason, "unsupported-luaur-opcode");
    }
}

// Compile and exercise the exact experimental engine host adapters on a host
// without the engine's graphics/audio build dependencies.
#[cfg(test)]
#[path = "../../rustudio-engine/src/luaur_host.rs"]
mod host_tests;

#[cfg(test)]
#[path = "../../rustudio-engine/src/luaur_vector3.rs"]
mod vector3_tests;

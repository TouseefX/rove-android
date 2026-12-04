//! Non-production probes against the pinned luaur revision.
//! Never execute untrusted bytecode here: luaur's raw loader assumes trusted input.
mod binary_adapter;

use luaur_vm::functions::{
    lua_close::lua_close, lua_l_newstate::lua_l_newstate, lua_l_openlibs::lua_l_openlibs,
    lua_pcall::lua_pcall, lua_pushnumber::lua_pushnumber, lua_tonumberx::lua_tonumberx,
    lua_tolstring::lua_tolstring, luau_load::luau_load,
};
use std::{ffi::CString, path::Path};

unsafe fn check_status(l: *mut luaur_vm::type_aliases::lua_state::lua_State, rc: i32, stage: &str) {
    if rc != 0 {
        let mut len = 0;
        let p = unsafe { lua_tolstring(l, -1, &mut len) };
        let error = if p.is_null() { "<non-string error>".into() } else {
            String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(p.cast(), len) }).into_owned()
        };
        panic!("{stage}: status {rc}: {error}");
    }
}

fn main() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(repo.join("crates/rustudio-join/tests/fixtures/luau-v9/calculation.luac")).unwrap();
    assert_eq!(bytes[0], 9);
    // This exercises the actual client's pinned binary fixture and expected result,
    // but with standard globals, NOT its restricted challenge environment.
    unsafe {
        let l = lua_l_newstate();
        assert!(!l.is_null());
        lua_l_openlibs(l);
        let name = CString::new("=rove-calculation-fixture").unwrap();
        let status = luau_load(l, name.as_ptr(), bytes.as_ptr().cast(), bytes.len(), 0);
        check_status(l, status, "binary load");
        lua_pushnumber(l, 4.0);
        lua_pushnumber(l, 5.0);
        let status = lua_pcall(l, 2, 1, 0);
        check_status(l, status, "binary execution");
        let mut is_number = 0;
        let result = lua_tonumberx(l, -1, &mut is_number);
        assert_ne!(is_number, 0);
        assert_eq!(result, 4670.0);
        lua_close(l);
    }
    println!("PASS: raw v9 client fixture executes with standard globals (4670)");

    // The upstream fixture sources are built with FASTPCALL disabled (v13).
    // Their bytecode is pinned with the source archive; we do not execute the
    // v14 fixture variants, which contain an unsupported instruction.
    for name in ["c1_pcall.v13.bc", "c3_mix.v13.bc"] {
        let path = repo.join(".cache/luaur-current/crates/luaur-vm/tests/fixtures").join(name);
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(bytes[0], 13);
        unsafe {
            let l = lua_l_newstate();
            assert!(!l.is_null());
            lua_l_openlibs(l);
            let chunk = CString::new(name).unwrap();
            let status = luau_load(l, chunk.as_ptr(), bytes.as_ptr().cast(), bytes.len(), 0);
            check_status(l, status, "v13 load");
            let status = lua_pcall(l, 0, 0, 0);
            check_status(l, status, "v13 execution");
            lua_close(l);
        }
        println!("PASS: {name} loads and executes");
    }

    // A minimal host callback, not the engine's patched callbacks or ABI.
    let lua = luaur_rt::Lua::new();
    let double = lua.create_function(|_, value: i64| Ok(value * 2)).unwrap();
    lua.globals().set("host_double", double).unwrap();
    let result: i64 = lua.load("return host_double(21)").eval().unwrap();
    assert_eq!(result, 42);
    println!("PASS: high-level source chunk calls a simple Rust callback (42)");

    // Real client fixture, loaded as a Function and bound to a deliberately
    // minimal environment (only the bit32 library it needs). This is still
    // not the production challenge environment or an authenticated network VM.
    let environment = lua.create_table();
    let bit32: luaur_rt::Table = lua.globals().get("bit32").unwrap();
    environment.set("bit32", bit32).unwrap();
    assert!(matches!(environment.get::<luaur_rt::Value>("print").unwrap(), luaur_rt::Value::Nil));
    let function = binary_adapter::load_fixture(&lua, &bytes, environment).unwrap();
    let value: f64 = function.call((4.0, 5.0)).unwrap();
    assert_eq!(value, 4670.0);
    println!("PASS: binary Function adapter executes v9 fixture in minimal environment (4670)");
    if std::env::args().any(|arg| arg == "--check-sandbox") {
        binary_adapter::check_sandbox(&bytes);
    }
}

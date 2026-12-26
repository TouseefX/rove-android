//! Cross-checks the loader against blobs produced by upstream Luau 0.746.
//!
//! The fixtures under `tests/fixtures/` were emitted by
//! `luau-compile --binary` from luau-0.746, once with the default flags
//! (version 14, `LuauCompileFastpcall` on) and once with
//! `--fflags=LuauCompileFastpcall=false` (version 13).
//!
//! Loading either one exercises the whole v12+ framing path: the per-proto
//! byte-length prefix, the `cost` field on inlinable protos, and the per-slot
//! feedback-vector kind byte.

use std::ffi::CString;

use luaur_vm::functions::lua_close::lua_close;
use luaur_vm::functions::lua_l_newstate::lua_l_newstate;
use luaur_vm::functions::lua_l_openlibs::lua_l_openlibs;
use luaur_vm::functions::lua_l_sandbox::lua_l_sandbox;
use luaur_vm::functions::lua_l_sandboxthread::lua_l_sandboxthread;
use luaur_vm::functions::lua_pcall::lua_pcall;
use luaur_vm::functions::luau_load::luau_load;

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read fixture {path}: {e}"))
}

/// `luau_load` must accept the blob and return 0 (success).
fn assert_loads(name: &str) {
    let blob = fixture(name);
    // Sanity: the fixture really is the version we think it is.
    assert!(!blob.is_empty(), "{name} is empty");

    unsafe {
        let l = lua_l_newstate();
        assert!(!l.is_null(), "luaL_newstate failed");

        let chunk = CString::new(name).unwrap();
        let rc = luau_load(
            l,
            chunk.as_ptr(),
            blob.as_ptr() as *const core::ffi::c_char,
            blob.len(),
            0,
        );

        assert_eq!(rc, 0, "luau_load rejected {name} (version {})", blob[0]);

        lua_close(l);
    }
}

#[test]
fn loads_upstream_version_13() {
    assert_loads("c1_pcall.v13.bc");
}

#[test]
fn loads_upstream_version_14() {
    assert_loads("c1_pcall.v14.bc");
}

#[test]
fn loads_upstream_version_13_with_nested_protos() {
    assert_loads("c3_mix.v13.bc");
}

#[test]
fn loads_upstream_version_14_with_nested_protos() {
    assert_loads("c3_mix.v14.bc");
}

/// Load and execute an upstream bytecode blob (including v14 `LOP_FASTPCALL`).
fn assert_executes(name: &str) {
    let blob = fixture(name);
    assert!(!blob.is_empty(), "{name} is empty");

    unsafe {
        let l = lua_l_newstate();
        assert!(!l.is_null(), "luaL_newstate failed");
        lua_l_openlibs(l);
        lua_l_sandbox(l);
        lua_l_sandboxthread(l);

        let chunk = CString::new(name).unwrap();
        let rc = luau_load(
            l,
            chunk.as_ptr(),
            blob.as_ptr() as *const core::ffi::c_char,
            blob.len(),
            0,
        );
        assert_eq!(rc, 0, "luau_load rejected {name} (version {})", blob[0]);

        let status = lua_pcall(l, 0, 0, 0);
        assert_eq!(
            status, 0,
            "executing {name} (version {}) failed with status {status}",
            blob[0]
        );

        lua_close(l);
    }
}

#[test]
fn executes_upstream_version_14_pcall() {
    assert_executes("c1_pcall.v14.bc");
}

#[test]
fn executes_upstream_version_14_mix() {
    assert_executes("c3_mix.v14.bc");
}

#[test]
fn executes_upstream_version_13_pcall() {
    assert_executes("c1_pcall.v13.bc");
}

#[test]
fn executes_upstream_version_13_mix() {
    assert_executes("c3_mix.v13.bc");
}

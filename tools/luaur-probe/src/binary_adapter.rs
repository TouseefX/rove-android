//! Experimental adapter for **trusted, validated fixtures only**.
//!
//! It demonstrates retaining a Lua function handle, setting its environment,
//! and calling it. The raw loader is not a verifier: don't feed it server data.
use luaur_rt::{Function, Lua, Table};
use luaur_vm::functions::{lua_error::lua_error, luau_load::luau_load};

pub fn load_fixture(lua: &Lua, bytes: &[u8], environment: Table) -> luaur_rt::Result<Function> {
    // Put the intended environment on the stack before deserialization; using
    // env=0 would load against the VM's global table. This does not by itself
    // prove sandbox isolation or that luaur resolves every import correctly.
    unsafe {
        lua.exec_raw(environment, |state| {
            let result = luau_load(
                state,
                c"=experimental-fixture".as_ptr(),
                bytes.as_ptr().cast(),
                bytes.len(),
                1,
            );
            if result != 0 {
                lua_error(state);
            }
        })
    }
}

/// An isolation regression using only a locally supplied fixture; opt in via
/// `--check-sandbox`. It must fail if cached imports use the host globals.
pub fn check_sandbox(bytes: &[u8]) {
    use luaur_vm::functions::lua_setsafeenv::lua_setsafeenv;
    let lua = Lua::new();
    let actual_bit32: Table = lua.globals().get("bit32").unwrap();
    let fake_bit32 = lua.create_table();
    fake_bit32.set("bxor", lua.create_function(|_, (_a, _b): (f64, f64)| Ok(123.0)).unwrap()).unwrap();
    lua.globals().set("bit32", fake_bit32).unwrap();
    let environment = lua.create_table();
    environment.set("bit32", actual_bit32).unwrap();
    unsafe {
        lua.exec_raw::<(), _>(environment.clone(), |state| lua_setsafeenv(state, 1, 1)).unwrap();
    }
    lua.set_safeenv(true);
    let function = load_fixture(&lua, bytes, environment).unwrap();
    let value: f64 = function.call((4.0, 5.0)).unwrap();
    assert_eq!(value, 4670.0, "binary chunk resolved an import from outside its environment");
    println!("PASS: binary imports use the supplied environment");
}

//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;
use std::sync::Mutex;

use crate::type_aliases::lua_c_function::lua_CFunction;

// lstate.h LUAE_ENGINECFUNCTION / LUAE_SERVEDCFUNCTION; lapi.cpp kEngineFunctions
// (patch 20-engine-functions). The C++ keeps lock-free-readable blocks plus an
// atomic count; registration happens at startup before any script runs, so a
// mutex-guarded Vec is equivalent for writers (readers land with the profiler
// tranche that consumes luaE_cfunctionkind).
pub const LUAE_ENGINECFUNCTION: u8 = 3;
pub const LUAE_SERVEDCFUNCTION: u8 = 4;
pub const K_ENGINE_FUNCTIONS: usize = 8;

pub struct HostFunctionRegistry {
    pub functions: Vec<lua_CFunction>,
    pub enginefunctions: Vec<(lua_CFunction, u8)>,
}

pub static HOST_FUNCTION_REGISTRY: Mutex<HostFunctionRegistry> = Mutex::new(HostFunctionRegistry {
    functions: Vec::new(),
    enginefunctions: Vec::new(),
});

fn append_host_function(registry: &mut HostFunctionRegistry, function: lua_CFunction) {
    // C++ appendhostfunction: appends unless already among the registered entries
    if !registry.functions.contains(&function) {
        registry.functions.push(function);
    }
}

/// VM/src/lapi.cpp lua_sethostcfunction (patch 20-engine-functions)
pub fn register_host_function(function: lua_CFunction) {
    let mut registry = HOST_FUNCTION_REGISTRY.lock().unwrap();
    append_host_function(&mut registry, function);
}

// VM/src/lapi.cpp lua_sethostcfunction
#[allow(non_snake_case)]
pub unsafe fn lua_sethostcfunction(f: lua_CFunction) {
    register_host_function(f);
}

// VM/src/lapi.cpp lua_sethostcfunctions (patch 20-engine-functions)
#[allow(non_snake_case)]
pub unsafe fn lua_sethostcfunctions(
    functions: *const lua_CFunction,
    count: c_int,
    trampoline: lua_CFunction,
) {
    let mut registry = HOST_FUNCTION_REGISTRY.lock().unwrap();
    for i in 0..count.max(0) as usize {
        append_host_function(&mut registry, *functions.add(i));
    }
    append_host_function(&mut registry, trampoline);
}

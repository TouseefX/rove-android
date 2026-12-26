//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;

use crate::functions::lua_sethostcfunctions::{
    register_host_function, HOST_FUNCTION_REGISTRY, K_ENGINE_FUNCTIONS, LUAE_ENGINECFUNCTION,
    LUAE_SERVEDCFUNCTION,
};
use crate::type_aliases::lua_c_function::lua_CFunction;

// VM/src/lapi.cpp (patch 20-engine-functions). The C++ asserts
// count < kEngineFunctions before the full-list return; the assert is a
// debug-only check there, so only the return is ported.
#[allow(non_snake_case)]
pub unsafe fn lua_setenginecfunction(f: lua_CFunction, served: c_int) {
    {
        let mut registry = HOST_FUNCTION_REGISTRY.lock().unwrap();
        if registry.enginefunctions.iter().any(|(ef, _)| *ef == f) {
            return;
        }
        if registry.enginefunctions.len() >= K_ENGINE_FUNCTIONS {
            return;
        }
        registry.enginefunctions.push((
            f,
            if served != 0 {
                LUAE_SERVEDCFUNCTION
            } else {
                LUAE_ENGINECFUNCTION
            },
        ));
    }
    register_host_function(f);
}

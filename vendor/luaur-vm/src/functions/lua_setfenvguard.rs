//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::type_aliases::lua_state::lua_State;

// lua.h: typedef void (*lua_FenvGuard)(lua_State* L, int change);
#[allow(non_camel_case_types)]
pub type lua_FenvGuard = Option<unsafe extern "C" fn(L: *mut lua_State, change: c_int)>;

// VM/src/lbaselib.cpp: static std::atomic<lua_FenvGuard> fenvguard (patch 34-fenv-guard).
// Stored as an address so the static stays a plain atomic.
static FENVGUARD: AtomicUsize = AtomicUsize::new(0);

// VM/src/lbaselib.cpp (patch 34-fenv-guard)
#[allow(non_snake_case)]
pub unsafe fn lua_setfenvguard(guard: lua_FenvGuard) {
    FENVGUARD.store(
        guard.map_or(0, |f| f as *const () as usize),
        Ordering::Release,
    );
}

/// The guard installed by `lua_setfenvguard` (read by the baselib setfenv port,
/// which lands separately; the C++ reads it in luaB_setfenv).
pub fn fenvguard() -> lua_FenvGuard {
    let p = FENVGUARD.load(Ordering::Acquire);
    if p == 0 {
        None
    } else {
        Some(unsafe {
            core::mem::transmute::<
                usize,
                unsafe extern "C" fn(*mut lua_State, c_int),
            >(p)
        })
    }
}

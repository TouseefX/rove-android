//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

// lua.h: typedef void (*lua_LightudFallbackHook)(const void* key) (patch 40)
#[allow(non_camel_case_types)]
pub type lua_LightudFallbackHook = Option<unsafe extern "C" fn(key: *const c_void)>;

// VM/src/ltable.cpp statics (patches 40-light-userdata-index / 41-own-hash-ids).
// The keys table itself is VM-internal interning and lands with its consumer;
// the hook and counters are the API-visible storage.
pub static LIGHTUD_FALLBACK_HOOK: AtomicUsize = AtomicUsize::new(0);
pub static LIGHTUD_FALLBACKS: AtomicU32 = AtomicU32::new(0);
pub static LIGHTUD_KEYS_CLOSED: AtomicBool = AtomicBool::new(false);

// VM/src/ltable.cpp (patch 40-light-userdata-index)
#[allow(non_snake_case)]
pub unsafe fn lua_setlightudfallbackhook(hook: lua_LightudFallbackHook) {
    LIGHTUD_FALLBACK_HOOK.store(
        hook.map_or(0, |f| f as *const () as usize),
        Ordering::Release,
    );
}

/// The hook installed by `lua_setlightudfallbackhook` (read by the ltable
/// light-userdata interning port, which lands separately).
pub fn lightudfallbackhook() -> lua_LightudFallbackHook {
    let p = LIGHTUD_FALLBACK_HOOK.load(Ordering::Acquire);
    if p == 0 {
        None
    } else {
        Some(unsafe {
            core::mem::transmute::<usize, unsafe extern "C" fn(*const c_void)>(p)
        })
    }
}

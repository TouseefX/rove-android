//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::sync::atomic::Ordering;

use crate::functions::lua_setlightudfallbackhook::LIGHTUD_KEYS_CLOSED;

// VM/src/ltable.cpp (patch 40-light-userdata-index)
#[allow(non_snake_case)]
pub unsafe fn lua_closelightudkeys() {
    LIGHTUD_KEYS_CLOSED.store(true, Ordering::Release);
}

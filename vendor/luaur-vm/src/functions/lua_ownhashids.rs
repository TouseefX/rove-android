//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;
use core::sync::atomic::{AtomicBool, Ordering};

// VM/src/ltable.cpp: static bool ownids (patch 41-own-hash-ids). Atomic here;
// the C++ plain bool is written before any VM steps.
pub static OWN_HASH_IDS: AtomicBool = AtomicBool::new(false);

// VM/src/ltable.cpp (patch 41-own-hash-ids)
#[allow(non_snake_case)]
pub unsafe fn lua_ownhashids(on: c_int) {
    OWN_HASH_IDS.store(on != 0, Ordering::Relaxed);
}

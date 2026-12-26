//! Hand-ported from the r-engine-patched Luau C++ (`vendor/luau0-src`,
//! patches/r-engine/luau/*) for the D5 stage-2 swap: storage semantics
//! match the C++ accessor; interpreter consumption sites land separately.

use core::ffi::c_int;

use crate::functions::index_2_addr::index_2_addr;
use crate::macros::api_check::api_check;
use crate::macros::clvalue::clvalue;
use crate::macros::ttisfunction::ttisfunction;
use crate::records::proto::Proto;
use crate::type_aliases::lua_state::lua_State;

// lobject.h: LUAU_PROTO_SAFE_SANDBOX (patch 22-native-sandbox-safeenv)
const LUAU_PROTO_SAFE_SANDBOX: u8 = 1 << 5;

unsafe fn setsafesandbox(p: *mut Proto) {
    (*p).flags |= LUAU_PROTO_SAFE_SANDBOX;
    for i in 0..(*p).sizep.max(0) as usize {
        setsafesandbox(*(*p).p.add(i));
    }
}

// VM/src/lapi.cpp (patch 22-native-sandbox-safeenv)
#[allow(non_snake_case)]
pub unsafe fn lua_setsafesandbox(L: *mut lua_State, idx: c_int) {
    let o = index_2_addr(L, idx);
    api_check!(L, ttisfunction!(o) && (*clvalue!(o)).isC == 0);
    setsafesandbox(core::ptr::read(core::ptr::addr_of!((*clvalue!(o)).inner.l.p)));
}

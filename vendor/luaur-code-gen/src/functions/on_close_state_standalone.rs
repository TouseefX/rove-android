//! Ownership bookkeeping for standalone code-gen contexts.
//!
//! C++ distinguishes the two `onCloseState` implementations by dynamic type
//! (`delete this` for `StandaloneCodeGenContext`, a no-op for
//! `SharedCodeGenContext`). The port stores the context in
//! `global->ecb.context` as a `void*`, so the identity has to be recorded when
//! the context is handed to the VM. Without this a standalone context would leak
//! its `CodeAllocator` (mmap'd executable pages) on every `lua_close`, and a
//! shared context would be wrongly freed while other VMs still reference it.

use crate::records::standalone_code_gen_context::StandaloneCodeGenContext;
use core::ffi::c_void;

/// Contexts handed out by `create_code_gen_context_alt_c`, i.e. the ones the VM
/// owns and `onCloseState` must destroy. Kept as a small list because C++ builds
/// give every state its own context and a process rarely has more than a
/// handful alive; `create` runs before any compilation, never on a hot path.
static mut OWNED_STANDALONE_CONTEXTS: [*mut c_void; 64] = [core::ptr::null_mut(); 64];

/// Record that `context` is a standalone context the VM owns.
///
/// # Safety
/// Must not be called concurrently from multiple threads for the same slot;
/// `create` is a setup-time call, matching the C++ contract.
pub unsafe fn register_owned_standalone_context(context: *mut c_void) {
    let table = core::ptr::addr_of_mut!(OWNED_STANDALONE_CONTEXTS);
    for slot in unsafe { (*table).iter_mut() } {
        if slot.is_null() {
            *slot = context;
            return;
        }
    }
    // More than 64 live standalone contexts: leak rather than free someone
    // else's context. Reachable only by creating 64+ states without closing.
    luaur_common::LUAU_ASSERT!(false);
}

/// If `context` was registered as standalone-owned, destroy it.
///
/// # Safety
/// `context` must be whatever was last stored in `global->ecb.context`.
pub unsafe fn close_standalone_context_if_owned(context: *mut c_void) {
    if context.is_null() {
        return;
    }

    let table = core::ptr::addr_of_mut!(OWNED_STANDALONE_CONTEXTS);
    for slot in unsafe { (*table).iter_mut() } {
        if *slot == context {
            *slot = core::ptr::null_mut();

            let ptr = context as *mut StandaloneCodeGenContext;
            unsafe {
                core::ptr::drop_in_place(ptr);
                alloc::alloc::dealloc(
                    ptr as *mut u8,
                    core::alloc::Layout::new::<StandaloneCodeGenContext>(),
                );
            }
            return;
        }
    }
}

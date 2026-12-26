use crate::functions::initialize_execution_callbacks::initialize_execution_callbacks;
use crate::records::standalone_code_gen_context::StandaloneCodeGenContext;
use crate::type_aliases::allocation_callback::AllocationCallback;
use crate::type_aliases::lua_state::lua_State;
use core::ffi::c_void;

/// Create a standalone native-codegen context and wire its execution callbacks.
///
/// Mirrors `create(lua_State*, size_t, size_t, AllocationCallback*, void*)`
/// (CodeGen/src/CodeGenContext.cpp). Upstream keeps the context in a
/// `std::unique_ptr` and releases it only after the callbacks are installed, so
/// the VM owns it from then on; do the same with `alloc`, and hand `onCloseState`
/// the job of freeing it.
///
/// Everything that makes this useful is already ported and exercised elsewhere:
/// `StandaloneCodeGenContext`, `BaseCodeGenContext::base_code_gen_context_..`,
/// `initHeaderFunctions`, `initializeExecutionCallbacks`, and the whole A64/X64
/// lowering + assembler pipeline (the conformance `ir_lowering_*` tests build
/// machine code through it). What was missing was this entry point, so
/// `luau_codegen_create` was a no-op and `global->ecb.context` stayed null —
/// which made every codegen-adjacent path silently bail at its null check.
pub fn create_lua_state_usize_usize_allocation_callback_void(
    l: *mut lua_State,
    block_size: usize,
    max_total_size: usize,
    allocation_callback: *mut AllocationCallback,
    allocation_callback_context: *mut c_void,
) {
    unsafe {
        if l.is_null() {
            return;
        }

        let layout = core::alloc::Layout::new::<StandaloneCodeGenContext>();
        let ptr = alloc::alloc::alloc(layout) as *mut StandaloneCodeGenContext;
        if ptr.is_null() {
            alloc::alloc::handle_alloc_error(layout);
        }

        (*ptr).standalone_code_gen_context_standalone_code_gen_context(
            block_size,
            max_total_size,
            allocation_callback,
            allocation_callback_context,
        );

        // C++: `if (!codeGenContext->initHeaderFunctions()) return;`
        // The unique_ptr then destroys the context on the early return.
        if !(*ptr).base.init_header_functions() {
            core::ptr::drop_in_place(ptr);
            alloc::alloc::dealloc(ptr as *mut u8, layout);
            return;
        }

        // Everything below reaches the fully-initialised context, so it must live
        // as long as the VM: `initializeExecutionCallbacks` stores it in
        // `global->ecb.context` and `onCloseState` releases it.
        crate::functions::on_close_state_standalone::register_owned_standalone_context(
            ptr as *mut c_void,
        );
        initialize_execution_callbacks(l, &mut (*ptr).base);
    }
}

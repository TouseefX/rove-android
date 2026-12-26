use crate::records::base_code_gen_context::BaseCodeGenContext;
use crate::records::module_bind_result::ModuleBindResult;
use crate::records::shared_code_allocator::SharedCodeAllocator;
use crate::records::shared_code_gen_context::SharedCodeGenContext;
use crate::type_aliases::allocation_callback::AllocationCallback;
use crate::type_aliases::module_id::ModuleId;
use crate::type_aliases::native_proto_exec_data_ptr::NativeProtoExecDataPtr;
use alloc::vec::Vec;
use core::ffi::c_void;
use luaur_vm::records::proto::Proto;

unsafe fn shared_try_bind_existing_module_shim(
    ctx: *mut BaseCodeGenContext,
    module_id: &ModuleId,
    module_protos: &Vec<*mut Proto>,
) -> Option<ModuleBindResult> {
    (*(ctx as *mut SharedCodeGenContext)).try_bind_existing_module(module_id, module_protos)
}

unsafe fn shared_bind_module_shim(
    ctx: *mut BaseCodeGenContext,
    module_id: &Option<ModuleId>,
    module_protos: &Vec<*mut Proto>,
    native_protos: Vec<NativeProtoExecDataPtr>,
    data: *const u8,
    data_size: usize,
    code: *const u8,
    code_size: usize,
) -> ModuleBindResult {
    (*(ctx as *mut SharedCodeGenContext)).bind_module(
        module_id,
        module_protos,
        native_protos,
        data,
        data_size,
        code,
        code_size,
    )
}

impl crate::records::shared_code_gen_context::SharedCodeGenContext {
    pub fn shared_code_gen_context_shared_code_gen_context(
        &mut self,
        block_size: usize,
        max_total_size: usize,
        allocation_callback: *mut AllocationCallback,
        allocation_callback_context: *mut c_void,
    ) {
        // `sharedAllocator` keeps a raw `CodeAllocator*`, so the base context must
        // be in its final location before that pointer is taken. Building it as a
        // local and moving it into `self` afterwards leaves the allocator pointing
        // at a dead stack frame: the first compilation works and every later one
        // reads a garbage `block_size`. Upstream constructs the base subobject in
        // place and binds `sharedAllocator{&codeAllocator}` to the real member, so
        // do the same by writing each field where it lives. `addr_of_mut!` keeps
        // this from forming a temporary (a plain `&mut` would, because the
        // initialiser takes `*mut CodeAllocator`).
        unsafe {
            let base = core::ptr::addr_of_mut!((*self).base);
            core::ptr::write(
                base,
                BaseCodeGenContext::base_code_gen_context_base_code_gen_context(
                    block_size,
                    max_total_size,
                    allocation_callback,
                    allocation_callback_context,
                ),
            );
            (*base).try_bind_existing_module_fn = Some(shared_try_bind_existing_module_shim);
            (*base).bind_module_fn = Some(shared_bind_module_shim);

            let mut shared_allocator = SharedCodeAllocator::default();
            shared_allocator.shared_code_allocator_code_allocator(core::ptr::addr_of_mut!(
                (*base).code_allocator
            ));

            core::ptr::addr_of_mut!((*self).shared_allocator).write(shared_allocator);
        }
    }
}

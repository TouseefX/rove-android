use crate::records::native_module_ref::NativeModuleRef;
use crate::records::shared_code_allocator::SharedCodeAllocator;
use crate::type_aliases::native_proto_exec_data_ptr::NativeProtoExecDataPtr;
use alloc::vec::Vec;
use core::sync::atomic::Ordering;

impl SharedCodeAllocator {
    pub fn shared_code_allocator_insert_anonymous_native_module(
        &mut self,
        native_protos: Vec<NativeProtoExecDataPtr>,
        data: *const u8,
        data_size: usize,
        code: *const u8,
        code_size: usize,
    ) -> NativeModuleRef {
        unsafe {
            // SharedCodeAllocator.cpp: insertAnonymousNativeModule always goes
            // through allocate(). The port used to fork on a port-invented
            // `LuauCodegenFreeBlocks` flag, with an `allocate_deprecated`
            // branch that produced no CodeAllocationData and therefore no
            // deallocation on teardown. See docs/OPEN_BUGS.md 1b-i.
            let result = (*self.code_allocator).allocate(data, data_size, code, code_size);

            if result.start.is_null() {
                return NativeModuleRef::default();
            }

            let native_module_ptr = crate::records::native_module::boxed_with_code_allocation_data(
                self as *mut SharedCodeAllocator,
                &None,
                result,
                native_protos,
            );

            self.anonymous_module_count.fetch_add(1, Ordering::Relaxed);

            NativeModuleRef::native_module_ref_native_module(native_module_ptr)
        }
    }
}

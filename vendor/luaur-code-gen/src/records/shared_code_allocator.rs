use crate::records::code_allocator::CodeAllocator;
use crate::records::native_module::NativeModule;
use crate::records::native_module_ref::NativeModuleRef;
use crate::type_aliases::module_id::ModuleId;
use crate::type_aliases::native_proto_exec_data_ptr::NativeProtoExecDataPtr;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug)]
pub struct SharedCodeAllocator {
    pub(crate) identified_modules: BTreeMap<ModuleId, Box<NativeModule>>,
    pub(crate) anonymous_module_count: AtomicUsize,
    pub(crate) code_allocator: *mut CodeAllocator,
}

impl SharedCodeAllocator {
    pub fn erase_native_module_if_unreferenced(&mut self, native_module: &NativeModule) {
        self.shared_code_allocator_erase_native_module_if_unreferenced(native_module);
    }

    pub fn get_or_insert_native_module(
        &mut self,
        module_id: &ModuleId,
        native_protos: Vec<NativeProtoExecDataPtr>,
        data: *const u8,
        data_size: usize,
        code: *const u8,
        code_size: usize,
    ) -> (NativeModuleRef, bool) {
        let existing_module = self.try_get_native_module_with_lock_held(module_id);
        if !existing_module.native_module.is_null() {
            return (existing_module, false);
        }

        unsafe {
            let result = (*self.code_allocator).allocate(data, data_size, code, code_size);

            if result.start.is_null() {
                return (NativeModuleRef::default(), false);
            }

            let native_module_ptr = crate::records::native_module::boxed_with_code_allocation_data(
                self as *mut SharedCodeAllocator,
                &Some(*module_id),
                result,
                native_protos,
            );
            self.identified_modules.insert(*module_id, unsafe {
                Box::from_raw(native_module_ptr as *mut NativeModule)
            });

            (
                NativeModuleRef::native_module_ref_native_module(native_module_ptr),
                true,
            )
        }
    }

    pub fn insert_anonymous_native_module(
        &mut self,
        native_protos: Vec<NativeProtoExecDataPtr>,
        data: *const u8,
        data_size: usize,
        code: *const u8,
        code_size: usize,
    ) -> NativeModuleRef {
        self.shared_code_allocator_insert_anonymous_native_module(
            native_protos,
            data,
            data_size,
            code,
            code_size,
        )
    }

    pub fn operator_assign_copy(
        &mut self,
        _other: &SharedCodeAllocator,
    ) -> &mut SharedCodeAllocator {
        unreachable!("Deleted operator=");
    }

    pub fn operator_assign_move(
        &mut self,
        _other: &mut SharedCodeAllocator,
    ) -> &mut SharedCodeAllocator {
        unreachable!("Deleted operator=");
    }

    pub fn shared_code_allocator_move(&mut self) {
        unreachable!("Deleted constructor");
    }

    pub fn shared_code_allocator_code_allocator(&mut self, code_allocator: *mut CodeAllocator) {
        self.identified_modules.clear();
        self.anonymous_module_count = AtomicUsize::new(0);
        self.code_allocator = code_allocator;
    }

    pub fn shared_code_allocator_copy(&mut self) {
        unreachable!("Deleted constructor");
    }

    pub fn try_get_native_module(&self, module_id: &ModuleId) -> NativeModuleRef {
        self.try_get_native_module_with_lock_held(module_id)
    }

    pub fn try_get_native_module_with_lock_held(&self, module_id: &ModuleId) -> NativeModuleRef {
        match self.identified_modules.get(module_id) {
            Some(native_module) => unsafe {
                NativeModuleRef::native_module_ref_native_module(&**native_module)
            },
            None => NativeModuleRef::default(),
        }
    }
}

impl Default for SharedCodeAllocator {
    fn default() -> Self {
        Self {
            identified_modules: BTreeMap::new(),
            anonymous_module_count: AtomicUsize::new(0),
            code_allocator: core::ptr::null_mut(),
        }
    }
}

impl Drop for SharedCodeAllocator {
    fn drop(&mut self) {
        crate::macros::codegen_assert::CODEGEN_ASSERT!(self.identified_modules.is_empty());
        crate::macros::codegen_assert::CODEGEN_ASSERT!(
            self.anonymous_module_count.load(Ordering::Relaxed) == 0
        );
    }
}

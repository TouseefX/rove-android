//! Source: `CodeGen/include/Luau/SharedCodeAllocator.h:34-90`

use crate::functions::get_native_proto_exec_data_header_native_proto_exec_data::get_native_proto_exec_data_header_mut;
use crate::macros::codegen_assert::CODEGEN_ASSERT;
use crate::records::code_allocation_data::CodeAllocationData;
use crate::records::shared_code_allocator::SharedCodeAllocator;
use crate::type_aliases::module_id::ModuleId;
use crate::type_aliases::native_proto_exec_data_ptr::NativeProtoExecDataPtr;
use alloc::vec::Vec;
use core::sync::atomic::AtomicUsize;

#[derive(Debug)]
pub struct NativeModule {
    pub(crate) refcount: AtomicUsize,
    pub(crate) allocator: *mut SharedCodeAllocator,
    pub(crate) module_id: Option<ModuleId>,
    pub(crate) code_allocation_data: CodeAllocationData,
    pub(crate) native_protos: Vec<NativeProtoExecDataPtr>,
}

impl NativeModule {
    pub fn native_module_shared_code_allocator_optional_module_id_code_allocation_data_vector_native_proto_exec_data_ptr(
        allocator: *mut SharedCodeAllocator,
        module_id: &Option<ModuleId>,
        code_allocation_data: CodeAllocationData,
        native_protos: Vec<NativeProtoExecDataPtr>,
    ) -> Self {
        // SharedCodeAllocator.cpp:44-... has no flag guard; the port's
        // `LuauCodegenFreeBlocks` assert here was port-invented. See
        // docs/OPEN_BUGS.md 1b-i.
        CODEGEN_ASSERT!(!allocator.is_null());
        CODEGEN_ASSERT!(!code_allocation_data.start.is_null());

        Self {
            refcount: AtomicUsize::new(0),
            allocator,
            module_id: *module_id,
            code_allocation_data,
            native_protos,
        }
    }

    /// Point every `NativeProtoExecDataHeader` at this module and rebase its
    /// entry offsets onto `code_base`.
    ///
    /// Must be called on the module *after* it has been placed in its final
    /// location: it stores `self` into the headers. The constructors therefore
    /// only fill in fields, and the allocator calls this once the box is
    /// written (a constructor cannot do it — `Self` is returned by value, so
    /// `self` inside the constructor is a temporary that is about to move).
    pub fn bind_native_protos(&mut self, code_base: *const u8) {
        let native_module = self as *mut NativeModule;

        for native_proto in &self.native_protos {
            unsafe {
                let header = get_native_proto_exec_data_header_mut(native_proto.as_ptr());
                (*header).native_module = native_module;
                (*header).entry_offset_or_address =
                    code_base.add((*header).entry_offset_or_address as usize);
            }
        }

        self.native_protos.sort_by_key(|native_proto| unsafe {
            (*get_native_proto_exec_data_header_mut(native_proto.as_ptr())).bytecode_id
        });

        for pair in self.native_protos.windows(2) {
            unsafe {
                let left = (*get_native_proto_exec_data_header_mut(pair[0].as_ptr())).bytecode_id;
                let right = (*get_native_proto_exec_data_header_mut(pair[1].as_ptr())).bytecode_id;
                CODEGEN_ASSERT!(left != right);
            }
        }
    }
}

impl Drop for NativeModule {
    fn drop(&mut self) {
        crate::macros::codegen_assert::CODEGEN_ASSERT!(
            self.refcount.load(core::sync::atomic::Ordering::Relaxed) == 0
        );
    }
}

/// Build a `NativeModule` directly in its final heap location.
///
/// The constructor records `self as *mut NativeModule` into every
/// `NativeProtoExecDataHeader`, so the address it sees must be the address the
/// module keeps forever. `Box::new(NativeModule::new(..))` does not satisfy
/// that: the constructor runs on a stack temporary, then the finished value is
/// memcpy'd into the box, so every header ends up pointing at dead stack. The
/// first symptom is `onDestroyFunction` calling `release()` through a garbage
/// pointer (the refcount ends up reading huge values) instead of through the
/// live module.
///
/// Upstream has the same requirement and gets it for free: `new NativeModule{..}`
/// is a single allocation, so `this` is already the final address.
pub unsafe fn boxed_with_code_allocation_data(
    allocator: *mut SharedCodeAllocator,
    module_id: &Option<ModuleId>,
    code_allocation_data: CodeAllocationData,
    native_protos: Vec<NativeProtoExecDataPtr>,
) -> *mut NativeModule {
    let code_base = code_allocation_data.code_start;
    let mut boxed = alloc::boxed::Box::<NativeModule>::new_uninit();
    let ptr = boxed.as_mut_ptr();
    core::ptr::write(
        ptr,
        NativeModule::native_module_shared_code_allocator_optional_module_id_code_allocation_data_vector_native_proto_exec_data_ptr(
            allocator,
            module_id,
            code_allocation_data,
            native_protos,
        ),
    );
    // `ptr` is the final address, so this is the first point at which the
    // headers can be pointed at the module.
    (*ptr).bind_native_protos(code_base);
    alloc::boxed::Box::into_raw(boxed.assume_init())
}

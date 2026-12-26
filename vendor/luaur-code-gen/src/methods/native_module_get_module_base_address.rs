use crate::records::native_module::NativeModule;

impl NativeModule {
    pub fn native_module_get_module_base_address(&self) -> *const u8 {
        // SharedCodeAllocator.cpp:116-119 returns codeAllocationData.codeStart
        // with no flag. The port's deprecated branch is gone; see
        // docs/OPEN_BUGS.md 1b-i.
        self.code_allocation_data.code_start
    }
}

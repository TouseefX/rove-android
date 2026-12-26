use crate::records::code_allocation_data::CodeAllocationData;
use crate::records::native_module::NativeModule;

impl NativeModule {
    pub fn native_module_get_code_allocation_data(&self) -> CodeAllocationData {
        // SharedCodeAllocator.cpp:121-124 is a plain accessor: no flag, no assert.
        self.code_allocation_data
    }
}

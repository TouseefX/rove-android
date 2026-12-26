use crate::functions::get_native_proto_exec_data_header_native_proto_exec_data_alt_b::get_native_proto_exec_data_header;
use crate::records::standalone_code_gen_context::StandaloneCodeGenContext;
use core::ffi::c_void;

impl StandaloneCodeGenContext {
    pub fn standalone_code_gen_context_on_destroy_function(execdata: *mut c_void) {
        unsafe {
            // CodeGenContext.cpp:276-278 releases the module reference, and
            // that is now the only allocation model (docs/OPEN_BUGS.md 1b-i).
            let header = get_native_proto_exec_data_header(execdata as *const u32);
            (*header).native_module.as_ref().unwrap().release();
        }
    }
}

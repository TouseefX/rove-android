use crate::functions::get_native_proto_exec_data_header_native_proto_exec_data_alt_b::get_native_proto_exec_data_header;
use crate::records::shared_code_gen_context::SharedCodeGenContext;

impl SharedCodeGenContext {
    /// `SharedCodeGenContext::onDestroyFunction` (`CodeGen/src/CodeGenContext.cpp`),
    /// which is declared `noexcept`: releasing the owning module reference of a
    /// proto's native data must never fail.
    ///
    /// A header whose module was never bound is tolerated rather than treated as
    /// a hard error — the C++ port would have already dereferenced a null
    /// `nativeModule` there, and aborting the process while freeing a proto is a
    /// far worse outcome than skipping the release.
    pub unsafe extern "C" fn on_destroy_function(execdata: *mut core::ffi::c_void) {
        let native_proto_exec_data_header =
            get_native_proto_exec_data_header(execdata as *const u32);
        unsafe {
            if let Some(native_module) = (*native_proto_exec_data_header).native_module.as_ref() {
                native_module.release();
            } else {
                debug_assert!(
                    false,
                    "native proto exec data has no owning module; \
                     the module was not registered through bind_module"
                );
            }
        }
    }
}

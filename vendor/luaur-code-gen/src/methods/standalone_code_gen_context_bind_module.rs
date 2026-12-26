use crate::enums::code_gen_compilation_result::CodeGenCompilationResult;
use crate::functions::bind_native_protos::bind_native_protos;
use crate::records::module_bind_result::ModuleBindResult;
use crate::records::standalone_code_gen_context::StandaloneCodeGenContext;
use crate::type_aliases::module_id::ModuleId;
use crate::type_aliases::native_proto_exec_data_ptr::NativeProtoExecDataPtr;
use alloc::vec::Vec;
use luaur_vm::records::proto::Proto;

impl StandaloneCodeGenContext {
    /// `StandaloneCodeGenContext::bindModule` (`CodeGen/src/CodeGenContext.cpp`).
    ///
    /// The module is always registered with the shared allocator as an anonymous
    /// native module, whichever allocation strategy the allocator picks.  That
    /// step is what points each native proto header at its owning module
    /// (`NativeModule::bind_native_protos`) and rebases the entry offsets onto
    /// the final code address; it must therefore not be bypassed.
    ///
    /// Bypassing it left `native_module` null in every header, so
    /// `on_destroy_function` — which releases the module reference when a proto
    /// with native data is freed — dereferenced a null pointer as soon as a
    /// JIT-enabled state was closed.
    pub fn bind_module(
        &mut self,
        _module_id: &Option<ModuleId>,
        module_protos: &Vec<*mut Proto>,
        native_protos: Vec<NativeProtoExecDataPtr>,
        data: *const u8,
        data_size: usize,
        code: *const u8,
        code_size: usize,
    ) -> ModuleBindResult {
        let module_ref = self.shared_allocator.insert_anonymous_native_module(
            native_protos,
            data,
            data_size,
            code,
            code_size,
        );

        // If we did not get a NativeModule back, allocation failed.
        if module_ref.native_module_ref_empty() {
            return ModuleBindResult {
                compilation_result: CodeGenCompilationResult::AllocationFailed,
                functions_bound: 0,
            };
        }

        let native_module = unsafe { &*module_ref.native_module_ref_get() };
        let mut native_protos = native_module.native_module_get_native_protos().clone();
        let protos_bound = bind_native_protos(module_protos, &mut native_protos, false);
        native_module.native_module_add_refs(protos_bound as usize);

        ModuleBindResult {
            compilation_result: CodeGenCompilationResult::Success,
            functions_bound: protos_bound,
        }
    }
}

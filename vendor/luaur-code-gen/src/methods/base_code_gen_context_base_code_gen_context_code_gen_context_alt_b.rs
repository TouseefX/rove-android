use crate::records::base_code_gen_context::BaseCodeGenContext;

impl Drop for BaseCodeGenContext {
    fn drop(&mut self) {
        // CodeGenContext.cpp:200-203: `~BaseCodeGenContext` deallocates the gate
        // allocation unconditionally. This has to be a `Drop` impl rather than an
        // inherent `drop` method: teardown is driven by `drop_in_place` on the
        // owning StandaloneCodeGenContext, which only runs Drop impls. As an
        // inherent method this body was dead code and every state leaked one
        // live allocation, which the allocator's dtor assert caught.
        self.code_allocator.deallocate(self.gate_allocation_data);
    }
}

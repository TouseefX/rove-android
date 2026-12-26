use crate::records::ir_lowering_a_64::IrLoweringA64;
use crate::records::ir_op::IrOp;

impl IrLoweringA64 {
    pub fn ir_lowering_a_64_int_op(&self, op: IrOp) -> i32 {
        // C++ `IrLoweringA64::intOp` is `function.intOp(op)`.
        //
        // This used to call `self.ir_lowering_a_64_int_op(op)` — an
        // unconditional self-call, so every use of an integer constant during
        // A64 lowering recursed until the stack blew. It only surfaced once
        // `isSupported()` started returning true on x86_64: the whole native
        // lowering path, and the harness's "lower on both platforms" pass,
        // had been dead code before that, so nothing ever executed it.
        unsafe { (*self.function).int_op(op) }
    }
}

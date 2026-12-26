use crate::records::ir_lowering_a_64::IrLoweringA64;
use crate::records::ir_op::IrOp;

impl IrLoweringA64 {
    pub fn ir_lowering_a_64_uint_op(&self, op: IrOp) -> u32 {
        // C++ `IrLoweringA64::uintOp` is `function.uintOp(op)`; see the note in
        // `ir_lowering_a_64_int_op.rs` — this was an unconditional self-call.
        unsafe { (*self.function).uint_op(op) }
    }
}

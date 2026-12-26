use crate::records::assembly_builder_x_64::AssemblyBuilderX64;
use crate::records::ir_lowering_x_64::IrLoweringX64;
use crate::records::operand_x_64::OperandX64;
use crate::records::register_x_64::RegisterX64;

impl IrLoweringX64 {
    #[inline]
    pub fn vector_and_mask_op(&mut self) -> OperandX64 {
        // C++: `if (vectorAndMask.base == noreg)`. Compare against the sentinel
        // itself, not its packed bit pattern: `noreg` is `{none, 16}`, which packs
        // to 0x80, so a `== 0xFF` test never matches and the mask stayed `noreg`.
        // The all-ones/zero `.w` mask then reached `vandps` as a register operand
        // with index 16, which indexed past the 16-entry register-name table while
        // logging the instruction.
        if self.vector_and_mask.base == RegisterX64::noreg {
            self.vector_and_mask =
                AssemblyBuilderX64::u32x4(unsafe { &mut *self.build }, !0u32, !0u32, !0u32, 0u32);
        }

        self.vector_and_mask
    }
}

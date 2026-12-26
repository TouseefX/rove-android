use crate::enums::size_x_64::SizeX64;
use crate::functions::get_full_stack_size::kStackOffsetToLocals;
use crate::records::operand_x_64::OperandX64;
use crate::records::register_x_64::RegisterX64;

// C++ EmitCommonX64.h: `sTemporarySlot = addr[rsp + kStackOffsetToLocals + 16]`
//
// The size is deliberately `SizeX64::none`: this operand denotes an *address*
// expression, not a load. `IrCallWrapperX64::move_to_target` branches on
// `source.memSize == SizeX64::none` to pick `lea` over `mov`, so stamping a
// `qword` size here would pass the *contents* of the slot (garbage) as the
// argument instead of a pointer to it.
pub fn s_temporary_slot() -> OperandX64 {
    OperandX64::mem(
        SizeX64::none,
        RegisterX64::noreg,
        1,
        RegisterX64::rsp,
        kStackOffsetToLocals as i32 + 16,
    )
}

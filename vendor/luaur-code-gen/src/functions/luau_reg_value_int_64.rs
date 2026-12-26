use crate::enums::size_x_64::SizeX64;
use crate::records::operand_x_64::OperandX64;
use crate::records::register_x_64::RegisterX64;

/// Returns an operand for the 64-bit integer part of a TValue in a Luau register.
///
/// C++: qword[rBase + ri * sizeof(TValue) + offsetof(TValue, value.l)]
///
#[inline]
pub fn luau_reg_value_int_64(ri: i32) -> OperandX64 {
    // TValue is 16 bytes: Value value @0, int extra[1] @8, int tt @12.
    // `Value` is a union whose `.l` member is the first 8 bytes, so
    // offsetof(TValue, value.l) == offsetof(TValue, value) == 0.
    // C++: EmitCommonX64.h:126 `offsetof(TValue, value.l)`.
    let tvalue_size = core::mem::size_of::<luaur_vm::type_aliases::t_value::TValue>() as i32;
    let value_l_offset =
        core::mem::offset_of!(luaur_vm::type_aliases::t_value::TValue, value) as i32;

    OperandX64::operand_x_64_size_x_64_register_x_64_u8_register_x_64_i32(
        SizeX64::qword,
        RegisterX64::noreg,
        1,
        RegisterX64::r14,
        ri * tvalue_size + value_l_offset,
    )
}

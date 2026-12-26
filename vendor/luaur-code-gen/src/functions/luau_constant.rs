use crate::enums::size_x_64::SizeX64;
use crate::records::operand_x_64::OperandX64;
use crate::records::register_x_64::RegisterX64;
use luaur_vm::type_aliases::t_value::TValue;

/// xmmword[rConstants + ki * sizeof(TValue)] — see C++ `EmitCommonX64.h`.
#[inline]
pub fn luau_constant(ki: i32) -> OperandX64 {
    let tvalue_size = core::mem::size_of::<TValue>() as i32;

    OperandX64::operand_x_64_size_x_64_register_x_64_u8_register_x_64_i32(
        SizeX64::xmmword,
        RegisterX64::noreg,
        1,
        RegisterX64::r12,
        ki * tvalue_size,
    )
}

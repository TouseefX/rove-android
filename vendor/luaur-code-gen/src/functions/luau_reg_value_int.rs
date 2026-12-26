use crate::enums::size_x_64::SizeX64;
use crate::records::operand_x_64::OperandX64;
use crate::records::register_x_64::RegisterX64;

/// Returns an operand for the integer part of a TValue in a Luau register.
///
/// C++: dword[rBase + ri * sizeof(TValue) + offsetof(TValue, value)]
///
#[inline]
pub fn luau_reg_value_int(ri: i32) -> OperandX64 {
    // C++: EmitCommonX64.h:120 `dword[rBase + ri * sizeof(TValue) + offsetof(TValue, value)]`.
    // The stride used to be a hardcoded 16; it happens to agree with
    // `sizeof(TValue)` today, but hardcoding it is what produced the
    // `luau_reg_value_int_64` bug (§30a), so derive it instead.
    let tvalue_size = core::mem::size_of::<luaur_vm::type_aliases::t_value::TValue>() as i32;
    let value_offset = core::mem::offset_of!(luaur_vm::type_aliases::t_value::TValue, value) as i32;

    OperandX64::mem(
        SizeX64::dword,
        RegisterX64::noreg,
        1,
        RegisterX64::r14,
        ri * tvalue_size + value_offset,
    )
}

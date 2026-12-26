use crate::enums::size_x_64::SizeX64;
use crate::records::assembly_builder_x_64::AssemblyBuilderX64;
use crate::records::operand_x_64::OperandX64;
use crate::records::register_x_64::RegisterX64;
use luaur_vm::records::lua_state::lua_State;

// C++ EmitCommonX64.h: `constexpr RegisterX64 rState = r15;`
const fn r_state() -> RegisterX64 {
    RegisterX64 {
        bits: (15u8 << RegisterX64::INDEX_SHIFT) | SizeX64::qword as u8,
    }
}

pub fn emit_update_base(build: &mut AssemblyBuilderX64) {
    // rBase = L->base. C++ EmitCommonX64.h: `constexpr RegisterX64 rBase = r14;`
    build.mov(
        OperandX64::reg(r_base()),
        OperandX64::mem(
            SizeX64::qword,
            RegisterX64::noreg,
            1,
            r_state(),
            core::mem::offset_of!(lua_State, base) as i32,
        ),
    );
}

// C++ EmitCommonX64.h: `inline constexpr RegisterX64 rBase = r14;`
const fn r_base() -> RegisterX64 {
    RegisterX64 {
        bits: (14u8 << RegisterX64::INDEX_SHIFT) | SizeX64::qword as u8,
    }
}

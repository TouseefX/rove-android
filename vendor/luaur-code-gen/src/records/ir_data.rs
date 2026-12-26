//! Header-level constants from `CodeGen/include/Luau/IrData.h`.

/// `inline constexpr uint32_t kInvalidInstIdx = ~0u;` (IrData.h:1234)
#[allow(non_upper_case_globals)]
pub const k_invalid_inst_idx: u32 = !0u32;

/// `enum { LBF_IR_MATH_LOG2 = 256 };` (IrData.h:41)
///
/// IR extensions to `LuauBuiltinFunction`: these only exist inside IR and start
/// from 256 to avoid collisions with the real builtin ids.
#[allow(non_upper_case_globals)]
pub const LBF_IR_MATH_LOG2: i32 = 256;

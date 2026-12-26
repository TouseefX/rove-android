use core::mem::offset_of;

use luaur_common::enums::luau_builtin_function::LuauBuiltinFunction;

use crate::records::ir_data::LBF_IR_MATH_LOG2;
use crate::records::native_context::NativeContext;

pub fn get_native_context_offset(bfid: i32) -> u32 {
    match bfid {
        x if x == LuauBuiltinFunction::LBF_MATH_ACOS as i32 => {
            offset_of!(NativeContext, libm_acos) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_ASIN as i32 => {
            offset_of!(NativeContext, libm_asin) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_ATAN2 as i32 => {
            offset_of!(NativeContext, libm_atan2) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_ATAN as i32 => {
            offset_of!(NativeContext, libm_atan) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_COSH as i32 => {
            offset_of!(NativeContext, libm_cosh) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_COS as i32 => {
            offset_of!(NativeContext, libm_cos) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_EXP as i32 => {
            offset_of!(NativeContext, libm_exp) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_LOG10 as i32 => {
            offset_of!(NativeContext, libm_log10) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_LOG as i32 => {
            offset_of!(NativeContext, libm_log) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_SINH as i32 => {
            offset_of!(NativeContext, libm_sinh) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_SIN as i32 => {
            offset_of!(NativeContext, libm_sin) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_TANH as i32 => {
            offset_of!(NativeContext, libm_tanh) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_TAN as i32 => {
            offset_of!(NativeContext, libm_tan) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_FMOD as i32 => {
            offset_of!(NativeContext, libm_fmod) as u32
        }
        x if x == LuauBuiltinFunction::LBF_MATH_POW as i32 => {
            offset_of!(NativeContext, libm_pow) as u32
        }
        x if x == LBF_IR_MATH_LOG2 => offset_of!(NativeContext, libm_log2) as u32,
        x if x == LuauBuiltinFunction::LBF_MATH_LDEXP as i32 => {
            offset_of!(NativeContext, libm_ldexp) as u32
        }
        _ => {
            debug_assert!(false, "Unsupported bfid");
            0
        }
    }
}

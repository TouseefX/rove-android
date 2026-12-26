use crate::enums::ir_cmd::IrCmd;
use crate::macros::codegen_assert::CODEGEN_ASSERT;
use crate::records::ir_builder::IrBuilder;
use crate::records::ir_op::IrOp;
use crate::type_aliases::instruction_ir_builder::Instruction;
use luaur_common::enums::luau_opcode::LuauOpcode;
use luaur_common::macros::luau_insn_a::LUAU_INSN_A;
use luaur_common::macros::luau_insn_b::LUAU_INSN_B;
use luaur_common::macros::luau_insn_c::LUAU_INSN_C;
use luaur_common::macros::luau_insn_op::LUAU_INSN_OP;
use luaur_vm::enums::lua_type::lua_Type;

/// Translates `LOP_FASTPCALL` into IR guards (`CHECK_SAFE_ENV`,
/// `CHECK_YIELDABLE`, `CHECK_TAG` on the target/handler function) followed by
/// `SET_SAVEDPC` and `INVOKE_FASTPCALL`.
///
/// Returns `Some(fallback)` when the fast path was emitted, or `None` when
/// compilation should fall through directly to the regular `GETGLOBAL` + `CALL`
/// sequence.
pub fn translate_inst_fast_pcall(
    build: &mut IrBuilder,
    pc: *const Instruction,
    pcpos: i32,
) -> Option<IrOp> {
    let pfid = LUAU_INSN_A(unsafe { *pc }) as i32;
    let explicit_args = LUAU_INSN_B(unsafe { *pc }) as i32;
    let skip = LUAU_INSN_C(unsafe { *pc }) as i32;

    let call = unsafe { *pc.add(skip as usize + 1) };
    CODEGEN_ASSERT!(unsafe { LuauOpcode::from(LUAU_INSN_OP(call) as u8) } == LuauOpcode::LOP_CALL);

    let ra = LUAU_INSN_A(call) as i32;
    let nparams = (LUAU_INSN_B(call) as i32) - 1;
    let nresults = (LUAU_INSN_C(call) as i32) - 1;
    let known_args = if nparams == luaur_vm::macros::lua_multret::LUA_MULTRET {
        explicit_args
    } else {
        nparams
    };

    if (pfid == 0 && !build.function.has_pcall) || (pfid == 1 && !build.function.has_xpcall) {
        return None;
    }

    if pfid == 0 && known_args < 1 {
        return None;
    }
    if pfid == 1 && known_args < 2 {
        return None;
    }

    let interrupt_pc = build.const_uint(pcpos as u32);
    build.inst_ir_cmd_ir_op(IrCmd::INTERRUPT, interrupt_pc);

    let fallback = build.fallback_block(pcpos as u32);

    build.check_safe_env(pcpos + 1);
    build.inst_ir_cmd_ir_op(IrCmd::CHECK_YIELDABLE, fallback);

    let f_reg = build.vm_reg((ra + 1) as u8);
    let f_tag = build.inst_ir_cmd_ir_op(IrCmd::LOAD_TAG, f_reg);
    let tfun = build.const_tag(lua_Type::LUA_TFUNCTION as u8);
    build.inst_ir_cmd_ir_op_ir_op_ir_op(IrCmd::CHECK_TAG, f_tag, tfun, fallback);

    if pfid == 1 {
        let errf_reg = build.vm_reg((ra + 2) as u8);
        let errf_tag = build.inst_ir_cmd_ir_op(IrCmd::LOAD_TAG, errf_reg);
        build.inst_ir_cmd_ir_op_ir_op_ir_op(IrCmd::CHECK_TAG, errf_tag, tfun, fallback);
    }

    let savedpc = build.const_uint((pcpos + skip + 2) as u32);
    build.inst_ir_cmd_ir_op(IrCmd::SET_SAVEDPC, savedpc);

    let ra_op = build.vm_reg(ra as u8);
    let pfid_op = build.const_uint(pfid as u32);
    let nparams_op = build.const_int(nparams);
    let nresults_op = build.const_int(nresults);
    build.inst_ir_cmd_ir_op_ir_op_ir_op_ir_op(
        IrCmd::INVOKE_FASTPCALL,
        ra_op,
        pfid_op,
        nparams_op,
        nresults_op,
    );

    Some(fallback)
}

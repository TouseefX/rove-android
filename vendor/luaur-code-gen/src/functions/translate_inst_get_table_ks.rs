use crate::enums::ir_cmd::IrCmd;
use crate::functions::is_userdata_bytecode_type::is_userdata_bytecode_type;
use crate::records::bytecode_types::BytecodeTypes;
use crate::records::fallback_stream_scope::FallbackStreamScope;
use crate::records::ir_builder::IrBuilder;
use crate::type_aliases::instruction_ir_translation::Instruction;
use core::ffi::{c_char, c_uint};
use luaur_common::enums::luau_bytecode_type::LuauBytecodeType;
use luaur_common::enums::luau_opcode::LuauOpcode;
use luaur_common::macros::luau_insn_a::LUAU_INSN_A;
use luaur_common::macros::luau_insn_aux_kv_16::LUAU_INSN_AUX_KV16;
use luaur_common::macros::luau_insn_b::LUAU_INSN_B;
use luaur_common::macros::luau_insn_op::LUAU_INSN_OP;
use luaur_vm::enums::lua_type::lua_Type;
use luaur_vm::macros::gco_2_ts::gco2ts;
use luaur_vm::macros::getstr::getstr;
use luaur_vm::records::g_cheader::GCheader;
use luaur_vm::records::t_string::TString;

#[repr(C)]
struct TStringHeader {
    hdr: GCheader,
    _padding1: [c_char; 1],
    atom: i16,
    _padding2: [c_char; 2],
    next: *mut TString,
    hash: c_uint,
    len: c_uint,
    data: [c_char; 1],
}

pub fn translate_inst_get_table_ks(build: &mut IrBuilder, pc: *const Instruction, pcpos: i32) {
    let insn = unsafe { *pc };
    let ra = LUAU_INSN_A(insn) as u8;
    let rb = LUAU_INSN_B(insn) as u8;

    let op = LUAU_INSN_OP(insn);
    let aux = if LuauOpcode::from(op as u8) == LuauOpcode::LOP_GETUDATAKS {
        LUAU_INSN_AUX_KV16(unsafe { *pc.add(1) })
    } else {
        unsafe { *pc.add(1) }
    } as u32;

    let bc_types = build.function.get_bytecode_types_at(pcpos);

    let reg_rb = build.vm_reg(rb);
    let tb = build.inst_ir_cmd_ir_op(IrCmd::LOAD_TAG, reg_rb);

    if bc_types.a == LuauBytecodeType::LBC_TYPE_VECTOR.0 as u8 {
        let vector_tag = build.const_tag(lua_Type::LUA_TVECTOR as u8);
        let exit = build.vm_exit(pcpos as u32);
        build.inst_ir_cmd_ir_op_ir_op_ir_op(IrCmd::CHECK_TAG, tb, vector_tag, exit);

        let proto = build.function.proto;
        let k = unsafe { (*proto).k };
        let aux_idx = aux as usize;
        let val = unsafe { (*k.add(aux_idx)).value };
        let gc = unsafe { val.gc };
        let ts = unsafe { gco2ts!(gc) as *const _ as *const TString };
        let field = unsafe { getstr(ts) };
        let len = unsafe { (*(ts as *const TStringHeader)).len };

        if len == 1 {
            let field_first = unsafe { *field } as u8;
            if field_first == b'X' || field_first == b'x' {
                let reg_rb = build.vm_reg(rb);
                let offset = build.const_int(0);
                let value = build.inst_ir_cmd_ir_op_ir_op(IrCmd::LOAD_FLOAT, reg_rb, offset);
                let value = build.inst_ir_cmd_ir_op(IrCmd::FLOAT_TO_NUM, value);
                let reg_ra = build.vm_reg(ra);
                build.inst_ir_cmd_ir_op_ir_op(IrCmd::STORE_DOUBLE, reg_ra, value);
                let reg_ra = build.vm_reg(ra);
                let number_tag = build.const_tag(lua_Type::LUA_TNUMBER as u8);
                build.inst_ir_cmd_ir_op_ir_op(IrCmd::STORE_TAG, reg_ra, number_tag);
                return;
            } else if field_first == b'Y' || field_first == b'y' {
                let reg_rb = build.vm_reg(rb);
                let offset = build.const_int(4);
                let value = build.inst_ir_cmd_ir_op_ir_op(IrCmd::LOAD_FLOAT, reg_rb, offset);
                let value = build.inst_ir_cmd_ir_op(IrCmd::FLOAT_TO_NUM, value);
                let reg_ra = build.vm_reg(ra);
                build.inst_ir_cmd_ir_op_ir_op(IrCmd::STORE_DOUBLE, reg_ra, value);
                let reg_ra = build.vm_reg(ra);
                let number_tag = build.const_tag(lua_Type::LUA_TNUMBER as u8);
                build.inst_ir_cmd_ir_op_ir_op(IrCmd::STORE_TAG, reg_ra, number_tag);
                return;
            } else if field_first == b'Z' || field_first == b'z' {
                let reg_rb = build.vm_reg(rb);
                let offset = build.const_int(8);
                let value = build.inst_ir_cmd_ir_op_ir_op(IrCmd::LOAD_FLOAT, reg_rb, offset);
                let value = build.inst_ir_cmd_ir_op(IrCmd::FLOAT_TO_NUM, value);
                let reg_ra = build.vm_reg(ra);
                build.inst_ir_cmd_ir_op_ir_op(IrCmd::STORE_DOUBLE, reg_ra, value);
                let reg_ra = build.vm_reg(ra);
                let number_tag = build.const_tag(lua_Type::LUA_TNUMBER as u8);
                build.inst_ir_cmd_ir_op_ir_op(IrCmd::STORE_TAG, reg_ra, number_tag);
                return;
            }
        }

        let host_hooks = unsafe { &*build.host_hooks };
        if let Some(vector_access) = host_hooks.vector_access {
            let handled = unsafe {
                vector_access(
                    build as *mut IrBuilder,
                    field,
                    len as usize,
                    ra as i32,
                    rb as i32,
                    pcpos,
                )
            };
            if handled {
                return;
            }
        }

        let pcpos_op = build.const_uint(pcpos as u32);
        let reg_ra = build.vm_reg(ra);
        let reg_rb = build.vm_reg(rb);
        let aux_op = build.vm_const(aux);
        build.inst_ir_cmd_ir_op_ir_op_ir_op_ir_op(
            IrCmd::FALLBACK_GETTABLEKS,
            pcpos_op,
            reg_ra,
            reg_rb,
            aux_op,
        );
        return;
    }

    if is_userdata_bytecode_type(bc_types.a) {
        let userdata_tag = build.const_tag(lua_Type::LUA_TUSERDATA as u8);
        let exit = build.vm_exit(pcpos as u32);
        build.inst_ir_cmd_ir_op_ir_op_ir_op(IrCmd::CHECK_TAG, tb, userdata_tag, exit);

        // Upstream gives the host a chance to lower the access itself before
        // falling back to the VM. Without this the hook only shaped the bytecode
        // type analysis, so every custom-userdata field read (position.X etc.)
        // stayed a FALLBACK_GETTABLEKS call into the interpreter.
        let proto = build.function.proto;
        let k = unsafe { (*proto).k };
        let aux_idx = aux as usize;
        let val = unsafe { (*k.add(aux_idx)).value };
        let gc = unsafe { val.gc };
        let ts = unsafe { gco2ts!(gc) as *const _ as *const TString };
        let field = unsafe { getstr(ts) };
        let len = unsafe { (*(ts as *const TStringHeader)).len };

        let host_hooks = unsafe { &*build.host_hooks };
        if let Some(userdata_access) = host_hooks.userdata_access {
            let handled = unsafe {
                userdata_access(
                    build as *mut IrBuilder,
                    bc_types.a,
                    field,
                    len as usize,
                    ra as i32,
                    rb as i32,
                    pcpos,
                )
            };
            if handled {
                return;
            }
        }

        let pcpos_op = build.const_uint(pcpos as u32);
        let reg_ra = build.vm_reg(ra);
        let reg_rb = build.vm_reg(rb);
        let aux_op = build.vm_const(aux);
        build.inst_ir_cmd_ir_op_ir_op_ir_op_ir_op(
            IrCmd::FALLBACK_GETTABLEKS,
            pcpos_op,
            reg_ra,
            reg_rb,
            aux_op,
        );
        return;
    }

    let fallback = build.fallback_block(pcpos as u32);

    let exit_or_fallback = if bc_types.a == LuauBytecodeType::LBC_TYPE_TABLE.0 as u8 {
        build.vm_exit(pcpos as u32)
    } else {
        fallback
    };
    let table_tag = build.const_tag(lua_Type::LUA_TTABLE as u8);
    build.inst_ir_cmd_ir_op_ir_op_ir_op(IrCmd::CHECK_TAG, tb, table_tag, exit_or_fallback);

    let reg_rb = build.vm_reg(rb);
    let vb = build.inst_ir_cmd_ir_op(IrCmd::LOAD_POINTER, reg_rb);

    let pcpos_op = build.const_uint(pcpos as u32);
    let aux_op = build.vm_const(aux);
    let addr_slot_el =
        build.inst_ir_cmd_ir_op_ir_op_ir_op(IrCmd::GET_SLOT_NODE_ADDR, vb, pcpos_op, aux_op);

    let aux_op = build.vm_const(aux);
    build.inst_ir_cmd_ir_op_ir_op_ir_op(IrCmd::CHECK_SLOT_MATCH, addr_slot_el, aux_op, fallback);

    let offsetof_val = build.const_int(0);
    let tvn = build.inst_ir_cmd_ir_op_ir_op(IrCmd::LOAD_TVALUE, addr_slot_el, offsetof_val);
    let reg_ra = build.vm_reg(ra);
    build.inst_ir_cmd_ir_op_ir_op(IrCmd::STORE_TVALUE, reg_ra, tvn);

    let next = build.block_at_inst((pcpos + 2) as u32);
    let mut scope = FallbackStreamScope::new(build, fallback, next);
    let build = &mut *scope.build;

    let pcpos_op = build.const_uint(pcpos as u32);
    let reg_ra = build.vm_reg(ra);
    let reg_rb = build.vm_reg(rb);
    let aux_op = build.vm_const(aux);
    build.inst_ir_cmd_ir_op_ir_op_ir_op_ir_op(
        IrCmd::FALLBACK_GETTABLEKS,
        pcpos_op,
        reg_ra,
        reg_rb,
        aux_op,
    );
    build.inst_ir_cmd_ir_op(IrCmd::JUMP, next);
}

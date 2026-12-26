use crate::enums::ir_cmd::IrCmd;
use crate::enums::ir_op_kind::IrOpKind;
use crate::macros::codegen_assert::CODEGEN_ASSERT;
use crate::macros::op_b::op_b;
use crate::records::const_prop_state::ConstPropState;
use crate::records::ir_builder::IrBuilder;
use crate::records::ir_function::IrFunction;
use crate::records::ir_inst::IrInst;
use crate::records::ir_op::IrOp;

impl ConstPropState {
    pub fn get_combined_array_load_offset_op(
        &mut self,
        array_addr_inst: &mut IrInst,
        load_offset_op: IrOp,
    ) -> IrOp {
        CODEGEN_ASSERT!(array_addr_inst.cmd == IrCmd::GET_ARR_ADDR);

        let function = unsafe { &mut *self.function };
        let load_offset = function.as_int_op(load_offset_op).unwrap_or(0);

        let op_b_inst = op_b(array_addr_inst.clone());
        if op_b_inst.kind() == IrOpKind::Constant {
            // C++: `function.intOp(OP_B(arrayAddrInst)) * sizeof(TValue)` on `int`
            // operands. Signed overflow is UB there and compiles to a wrapping
            // multiply in release; Rust would panic in a debug build. Wrap
            // explicitly so both agree on the (subsequently range-checked) value.
            let array_addr_offset = function
                .int_op(op_b_inst)
                .wrapping_mul(
                    core::mem::size_of::<luaur_vm::records::lua_t_value::TValue>() as i32,
                );

            if array_addr_offset != 0 || load_offset == 0 {
                CODEGEN_ASSERT!(load_offset == 0);
                let build = unsafe { &mut *self.build };
                return build.const_int(array_addr_offset);
            }
        } else {
            CODEGEN_ASSERT!(op_b_inst.kind() == IrOpKind::Inst);
            CODEGEN_ASSERT!(load_offset == 0);
            return op_b_inst;
        }

        CODEGEN_ASSERT!(load_offset_op.kind() == IrOpKind::Constant);
        load_offset_op
    }
}

//! `Compiler::recordLocalDebugInfo` (`Compiler/src/Compiler.cpp:5345`).
//!
//! Flushes the debug and type info for one local. Called from three places: the
//! normal block exit (`pop_locals`), the early release (`pop_stat_locals`), and
//! the moment a recycled register is either claimed (`try_reuse_local_reg`) or
//! retired (`pop_locals`) — because a register that changes hands ends the
//! previous local's range even though the new local's `debugpc` starts there.

use crate::functions::sref_compiler::sref_ast_name;
use crate::records::compiler::Compiler;
use crate::records::local::Local;
use luaur_ast::records::ast_local::AstLocal;
use luaur_common::enums::luau_bytecode_type::LBC_TYPE_ANY;

impl Compiler {
    pub fn record_local_debug_info(
        &mut self,
        ast_local: *mut AstLocal,
        l: &Local,
        is_argument: bool,
        endpc: u32,
    ) {
        if self.options.debug_level >= 2 {
            unsafe {
                (*self.bytecode).push_debug_local(
                    sref_ast_name((*ast_local).name),
                    l.reg,
                    l.debugpc,
                    endpc,
                );
            }
        }

        if self.options.type_info_level >= 1 && !is_argument {
            let ty = self
                .local_types
                .find(&ast_local)
                .copied()
                .unwrap_or(LBC_TYPE_ANY);

            unsafe {
                (*self.bytecode).push_local_type_info(ty, l.reg, l.allocpc, endpc);
            }
        }
    }
}

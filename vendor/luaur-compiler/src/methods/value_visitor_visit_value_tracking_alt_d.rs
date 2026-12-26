//! Node: `cxx:Method:Luau.Compiler:Compiler/src/ValueTracking.cpp:165:visit`
//!
//! `ValueVisitor::visit(AstStatLocalFunction*)` — record the initializer and,
//! under `LuauCompileReuseLocalRegs`, stamp the owning block and flag exported
//! names as having a non-lexical use. Returns true: the walker still has to
//! descend into the function body.

use crate::records::value_visitor::ValueVisitor;
use luaur_ast::records::ast_stat_local_function::AstStatLocalFunction;

impl ValueVisitor {
    pub fn visit_ast_stat_local_function(&mut self, node: *mut AstStatLocalFunction) -> bool {
        unsafe {
            let node_ref = &*node;

            if luaur_common::FFlag::LuauCompileReuseLocalRegs.get() {
                let owner = self
                    .block_owner_stack
                    .last()
                    .copied()
                    .unwrap_or(core::ptr::null_mut());

                let variable = self.variables.get_or_insert(node_ref.name);
                variable.init = node_ref.func as *mut _;
                variable.owner = owner;

                if (*node_ref.name).is_exported {
                    variable.non_lexical_use = true;
                }
            } else {
                self.variables.get_or_insert(node_ref.name).init = node_ref.func as *mut _;
            }
        }

        true
    }
}

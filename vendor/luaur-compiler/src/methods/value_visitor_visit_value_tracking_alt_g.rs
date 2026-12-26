//! Node: `cxx:Method:Luau.Compiler:Compiler/src/ValueTracking.cpp:83:visit`
//!
//! `ValueVisitor::visit(AstExprLocal*)` — record the read so `popStatLocals` can
//! tell when the local is dead, and flag reads that outlive the lexical one
//! (captured by a closure, or exported). Returns false: a read has no children.

use crate::records::value_visitor::ValueVisitor;
use luaur_ast::records::ast_expr_local::AstExprLocal;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

impl ValueVisitor {
    pub fn visit_ast_expr_local(&mut self, node: *mut AstExprLocal) -> bool {
        if !luaur_common::FFlag::LuauCompileReuseLocalRegs.get() {
            return true;
        }

        unsafe {
            let node_ref = &*node;
            let variable = self.variables.get_or_insert(node_ref.local);

            // The walk is source order, so `end` positions are non-decreasing.
            LUAU_ASSERT!(
                variable.last_used.is_null()
                    || node_ref.base.base.location.end
                        >= (*variable.last_used).base.base.location.end
            );
            variable.last_used = node;

            if node_ref.upvalue || (*node_ref.local).is_exported {
                variable.non_lexical_use = true;
            }
        }

        false
    }
}

//! Node: `cxx:Method:Luau.Compiler:Compiler/src/ValueTracking.cpp:211:visit`
//!
//! `ValueVisitor::visit(AstStatBlock*)` — maintains the owner stack that
//! `visit(AstStatLocal*)` / `visit(AstStatLocalFunction*)` read to stamp each
//! local's owning block. Returns false under the flag: the walk is driven here
//! so the stack is popped deterministically after the block's last statement.

use crate::records::value_visitor::ValueVisitor;
use luaur_ast::records::ast_stat_block::AstStatBlock;

impl ValueVisitor {
    pub fn visit_ast_stat_block(&mut self, node: *mut AstStatBlock) -> bool {
        if !luaur_common::FFlag::LuauCompileReuseLocalRegs.get() {
            return true;
        }

        self.block_owner_stack.push(node);

        unsafe {
            let body = &(*node).body;
            for i in 0..body.size {
                luaur_ast::visit::ast_stat_visit(*body.data.add(i), &mut *self);
            }
        }

        self.block_owner_stack.pop();
        false
    }
}

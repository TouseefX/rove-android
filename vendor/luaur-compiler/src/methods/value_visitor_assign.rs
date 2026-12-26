use crate::enums::global::Global;
use crate::records::value_visitor::ValueVisitor;
use luaur_ast::records::ast_expr::AstExpr;
use luaur_ast::records::ast_expr_global::AstExprGlobal;
use luaur_ast::records::ast_expr_local::AstExprLocal;
use luaur_ast::records::ast_node::AstNode;
use luaur_ast::rtti::ast_node_as;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

impl ValueVisitor {
    pub fn assign(&mut self, var: *mut AstExpr) {
        if var.is_null() {
            return;
        }

        let var_ptr = var as *mut AstNode;

        let local = unsafe { ast_node_as::<AstExprLocal>(var_ptr) };
        if !local.is_null() {
            let local_ptr = unsafe { (*local).local };
            // C++ `variables[lv->local].written = true`: operator[] creates the entry
            // if it doesn't exist, so use get_or_insert (find_mut would miss new keys,
            // e.g. a numeric for-loop variable assigned inside its body).
            let variable = self.variables.get_or_insert(local_ptr);
            variable.written = true;

            if luaur_common::FFlag::LuauCompileReuseLocalRegs.get() {
                // A write is a use. Without this `popStatLocals` judges a local
                // dead at its first assignment and hands its register to the next
                // declaration while the code still reads it later - the reader then
                // has no allocated register, and `compileLValue` trips
                // `LUAU_ASSERT(expr->upvalue)`. Upstream records the write here
                // (`ValueTracking.cpp`, `assign`) exactly as it records a read.
                unsafe {
                    LUAU_ASSERT!(
                        variable.last_used.is_null()
                            || ((*local).base.base.location.end
                                >= (*variable.last_used).base.base.location.end)
                    );
                }
                variable.last_used = local as *mut _;

                if unsafe { (*local).upvalue || (*local_ptr).is_exported } {
                    variable.non_lexical_use = true;
                }
            }

            return;
        }

        let global = unsafe { ast_node_as::<AstExprGlobal>(var_ptr) };
        if !global.is_null() {
            let name = unsafe { (*global).name };
            // C++ `globals[gv->name] = Global::Written`: operator[] overwrites; try_insert
            // would leave an existing Default entry unchanged.
            *self.globals.get_or_insert(name) = Global::Written;
            return;
        }

        // C++ `var->visit(this)`: track assignments inside complex lvalues such as
        // `t[function() t = nil end] = 5` by dispatching through the node walker.
        unsafe { luaur_ast::visit::ast_expr_visit(var, self) };
    }
}

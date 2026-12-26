use luaur_ast::records::ast_expr::AstExpr;
use luaur_ast::records::ast_expr_local::AstExprLocal;
use luaur_ast::records::ast_stat_block::AstStatBlock;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Variable {
    pub(crate) init: *mut AstExpr, // initial value of the variable; filled by trackValues
    // Block statement the variable was defined in (not necessarily directly).
    // Filled by the `ValueVisitor` block-owner stack; used by `popStatLocals` to
    // decide whether a local belongs to the block currently being compiled.
    pub(crate) owner: *mut AstStatBlock,
    // Last lexical expression that read the variable. Any read with a location at
    // or before `beforeStat` proves the variable is still needed there.
    pub(crate) last_used: *mut AstExprLocal,
    pub(crate) written: bool, // is the variable ever assigned to? filled by trackValues
    pub(crate) constant: bool, // is the variable's value a compile-time constant? filled by constantFold
    // The variable may be read by expressions that do not lexically mention it
    // (captured by a closure, or exported), so its last lexical use is not its
    // last use.
    pub(crate) non_lexical_use: bool,
}

impl luaur_common::records::dense_hash_table::DenseDefault for Variable {
    fn dense_default() -> Self {
        Self::default()
    }
}

impl Default for Variable {
    fn default() -> Self {
        Self {
            init: core::ptr::null_mut(),
            owner: core::ptr::null_mut(),
            last_used: core::ptr::null_mut(),
            written: false,
            constant: false,
            non_lexical_use: false,
        }
    }
}

//! Faithful port of Luau `Compiler::FreeLocal`
//! (`Compiler/src/Compiler.cpp:6070`).
//!
//! A register that `popStatLocals` handed back because the local occupying it is
//! dead. It waits in `Compiler::free_local_regs`, sorted by `reg`, until either
//! `tryReuseLocalReg` gives it to a new local or `popLocals` retires it along
//! with the block. The `local`/`ast_local` pair is kept because the register is
//! re-used under a *new* name: the end pc of the old local's debug range can only
//! be recorded when its register is finally claimed or retired.

use crate::records::local::Local;
use luaur_ast::records::ast_local::AstLocal;

#[derive(Debug, Clone, Copy)]
pub struct FreeLocal {
    pub(crate) reg: u8,
    pub(crate) local: Local,
    pub(crate) ast_local: *mut AstLocal,
    pub(crate) is_argument: bool,
}

impl Default for FreeLocal {
    fn default() -> Self {
        Self {
            reg: 0,
            local: Local::default(),
            ast_local: core::ptr::null_mut(),
            is_argument: false,
        }
    }
}

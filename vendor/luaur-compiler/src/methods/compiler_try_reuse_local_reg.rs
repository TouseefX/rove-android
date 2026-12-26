//! `Compiler::tryReuseLocalReg` (`Compiler/src/Compiler.cpp:5572`).
//!
//! Claims the highest free register for a local that is about to be declared.
//! Returns `false` when there is nothing to claim, when the local is exported
//! (its register must be stable), when it is not tracked, or when the register
//! still holds a captured value that a closure may look at.

use crate::records::compiler::Compiler;
use luaur_ast::records::ast_local::AstLocal;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

impl Compiler {
    pub fn try_reuse_local_reg(&mut self, local: *mut AstLocal, reg: &mut u8) -> bool {
        LUAU_ASSERT!(luaur_common::FFlag::LuauCompileReuseLocalRegs.get());

        if unsafe { (*local).is_exported } || self.free_local_regs.is_empty() {
            return false;
        }

        if self.variables.find(&local).is_none() {
            return false;
        }

        if let Some(l) = self.locals.find(&local) {
            if l.captured {
                return false;
            }
        }

        let free = self.free_local_regs.pop().unwrap();
        let debugpc = unsafe { (*self.bytecode).get_debug_pc() };
        self.record_local_debug_info(free.ast_local, &free.local, free.is_argument, debugpc);

        *reg = free.reg;
        LUAU_ASSERT!(*reg < self.reg_top as u8);
        true
    }
}

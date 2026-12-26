//! `Compiler::releaseLocal` (`Compiler/src/Compiler.cpp:5364`).
//!
//! Marks a local dead and gives its register back. Returns whether this dropped
//! the register's live-local count to zero, i.e. whether the register itself is
//! now free to be handed to somebody else.
//!
//! Takes the register directly rather than a `&mut Local` borrowed out of
//! `self.locals`, because the decrements also touch other `self` fields.

use crate::records::compiler::Compiler;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

impl Compiler {
    pub fn release_local(&mut self, reg: u8, allocated: &mut bool) -> bool {
        LUAU_ASSERT!(luaur_common::FFlag::LuauCompileReuseLocalRegs.get());

        *allocated = false;

        if luaur_common::FFlag::LuauCompileReuseLowersLimit.get() {
            LUAU_ASSERT!(self.active_locals != 0);
            self.active_locals -= 1;
        }

        // Upstream clears the capture flag here under `LuauCompileMoveElision`.
        // The port has no move-elision pass, but the flag is what stops a
        // captured register from being recycled, so it has to be cleared or a
        // register would stay un-reusable for the rest of the function.
        self.reg_captured[reg as usize] = false;

        LUAU_ASSERT!(self.local_uses[reg as usize] != 0);
        self.local_uses[reg as usize] -= 1;
        self.local_uses[reg as usize] == 0
    }
}

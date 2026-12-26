//! `Compiler::popStatLocals` (`Compiler/src/Compiler.cpp:5459`).
//!
//! Called before each statement of a block (`compileStat` / `compileFunction` /
//! `compileStatRepeat`). Any local that belongs to this block and whose last
//! lexical use is behind the upcoming statement is dead: it is released and its
//! register goes on `free_local_regs` to be handed to the next local, instead of
//! staying occupied until the enclosing block pops.
//!
//! This is what makes the 200-local limit apply to *live* locals rather than to
//! everything ever declared in the function. Without it a chunk of 200 `local
//! function` statements fails to compile (docs/OPEN_BUGS.md #4).

use crate::records::compiler::Compiler;
use crate::records::free_local::FreeLocal;
use luaur_ast::records::ast_stat::AstStat;
use luaur_ast::records::ast_stat_block::AstStatBlock;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

impl Compiler {
    pub fn pop_stat_locals(
        &mut self,
        owner: *mut AstStatBlock,
        before_stat: *mut AstStat,
        start: usize,
    ) {
        if self.options.optimization_level == 0 {
            return;
        }

        LUAU_ASSERT!(luaur_common::FFlag::LuauCompileReuseLocalRegs.get());
        LUAU_ASSERT!(start <= self.local_stack.len());

        let stat_start = unsafe { (*before_stat).base.location.begin };
        let debugpc = unsafe { (*self.bytecode).get_debug_pc() };

        // Copies are taken out of the maps before anything mutates `self`: the
        // release path needs `&mut self` and cannot run while a map borrow is live.
        for i in start..self.local_stack.len() {
            let local_ptr = self.local_stack[i];

            let Some(&l) = self.locals.find(&local_ptr) else {
                continue;
            };

            if !l.allocated || l.reused || l.captured {
                continue;
            }

            let Some(&var) = self.variables.find(&local_ptr) else {
                continue;
            };

            if var.owner != owner || var.non_lexical_use {
                continue;
            }

            // Dead if the local has no use at all, or its last use ends strictly
            // before this statement begins (`Compiler.cpp:5490`). Equal positions
            // mean the use *is* the statement about to be compiled, so it is still
            // live there.
            let still_live = if var.last_used.is_null() {
                false
            } else {
                let end = unsafe { (*var.last_used).base.base.location.end };
                !(stat_start.line > end.line
                    || (stat_start.line == end.line && stat_start.column > end.column))
            };

            if still_live {
                continue;
            }

            let is_argument = i < self.arg_count;
            let mut allocated = l.allocated;
            let reg_freed = self.release_local(l.reg, &mut allocated);

            if reg_freed {
                if let Some(l) = self.locals.find_mut(&local_ptr) {
                    l.allocated = allocated;
                    l.reused = true;
                }

                // Keep `free_local_regs` sorted by register: reuse takes from the
                // back, so the highest free register (closest to `reg_top`) is
                // handed out first, and retirement can binary-search.
                let pos = self.free_local_regs.partition_point(|f| f.reg < l.reg);
                self.free_local_regs.insert(
                    pos,
                    FreeLocal {
                        reg: l.reg,
                        local: l,
                        ast_local: local_ptr,
                        is_argument,
                    },
                );
            } else {
                // Another live local still occupies this register, so it cannot be
                // recycled; close this local's debug/type range right here.
                if let Some(l) = self.locals.find_mut(&local_ptr) {
                    l.allocated = allocated;
                }
                self.record_local_debug_info(local_ptr, &l, is_argument, debugpc);
            }
        }
    }
}

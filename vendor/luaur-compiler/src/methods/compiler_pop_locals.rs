use crate::functions::sref_compiler::sref_ast_name;
use crate::records::compiler::Compiler;
use luaur_common::enums::luau_bytecode_type::LBC_TYPE_ANY;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

impl Compiler {
    pub fn pop_locals(&mut self, start: usize) {
        LUAU_ASSERT!(start <= self.local_stack.len());

        let reuse = luaur_common::FFlag::LuauCompileReuseLocalRegs.get();
        let debugpc = unsafe { (*self.bytecode).get_debug_pc() };

        for i in start..self.local_stack.len() {
            let local = self.local_stack[i];
            let Some(&l) = self.locals.find(&local) else {
                continue;
            };

            if reuse {
                if l.reused {
                    // The local went out of scope completely, so its register can
                    // no longer be recycled. Retire it: flush the debug range it
                    // was holding open, then drop it from the free list.
                    if let Some(pos) = self.free_local_regs.iter().position(|f| f.reg == l.reg) {
                        let free = self.free_local_regs[pos];
                        self.record_local_debug_info(
                            free.ast_local,
                            &free.local,
                            free.is_argument,
                            debugpc,
                        );
                        self.free_local_regs.remove(pos);
                    }

                    // `release_local` already dropped this local's own use of the
                    // register and decremented `active_locals`; only the flag is
                    // left to clear here.
                    if let Some(l) = self.locals.find_mut(&local) {
                        l.reused = false;
                    }
                    continue;
                }

                if l.allocated {
                    let mut allocated = true;
                    self.release_local(l.reg, &mut allocated);
                    if let Some(l) = self.locals.find_mut(&local) {
                        l.allocated = allocated;
                    }
                    self.record_local_debug_info(local, &l, i < self.arg_count, debugpc);
                    continue;
                }

                // Neither reused nor allocated. Upstream treats this as a no-op
                // (`popLocals` is a flat `if (l->reused) ... else if (l->allocated)`):
                // a local can be released and retired by an inner `popLocals`
                // before the enclosing block pops it.
                continue;
            }

            // Pre-`LuauCompileReuseLocalRegs` behaviour.
            LUAU_ASSERT!(l.allocated);

            if let Some(l) = self.locals.find_mut(&local) {
                l.allocated = false;
            }

            if self.options.debug_level >= 2 {
                unsafe {
                    (*self.bytecode).push_debug_local(
                        sref_ast_name((*local).name),
                        l.reg,
                        l.debugpc,
                        debugpc,
                    );
                }
            }

            if self.options.type_info_level >= 1 && i >= self.arg_count {
                let ty = self
                    .local_types
                    .find(&local)
                    .copied()
                    .unwrap_or(LBC_TYPE_ANY);

                unsafe {
                    (*self.bytecode).push_local_type_info(ty, l.reg, l.allocpc, debugpc);
                }
            }
        }

        self.local_stack.resize(start, core::ptr::null_mut());
    }
}

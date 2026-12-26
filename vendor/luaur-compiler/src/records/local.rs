#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    pub(crate) reg: u8,
    pub(crate) allocated: bool,
    pub(crate) captured: bool,
    pub(crate) debugpc: u32,
    pub(crate) allocpc: u32,
    // The local went out of scope early (`popStatLocals`) and its register is
    // sitting in `free_local_regs` waiting to be handed to the next local.
    pub(crate) reused: bool,
}

impl Default for Local {
    fn default() -> Self {
        Self {
            reg: 0,
            allocated: false,
            captured: false,
            debugpc: 0,
            allocpc: 0,
            reused: false,
        }
    }
}

impl luaur_common::records::dense_hash_table::DenseDefault for Local {
    fn dense_default() -> Self {
        Self::default()
    }
}

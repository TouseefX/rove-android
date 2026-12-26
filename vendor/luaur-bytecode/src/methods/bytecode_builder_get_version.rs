use crate::records::bytecode_builder::BytecodeBuilder;
use luaur_common::enums::luau_bytecode_tag::{LBC_VERSION_CLASSES, LBC_VERSION_TARGET};
use luaur_common::FFlag;

impl BytecodeBuilder {
    /// Mirrors upstream `BytecodeBuilder::getVersion`.
    ///
    /// Upstream returns, in order:
    /// 1. `LBC_VERSION_CLASSES` (100) when `DebugLuauUserDefinedClasses` is on,
    /// 2. `14` when `LuauCompileFastpcall` is on,
    /// 3. `LBC_VERSION_TARGET` (13) otherwise.
    ///
    /// A plain build of the upstream CLI ends up at 14 because
    /// `setLuauFlagsDefault()` turns on every `Luau*`-prefixed flag that is not
    /// an analysis flag, and `LuauCompileFastpcall` is one of them.
    ///
    /// There are deliberately no other branches here. Older layouts are still
    /// readable by the loader (it accepts `[LBC_VERSION_MIN..LBC_VERSION_MAX]`),
    /// but the compiler must never *emit* them: the type encoding version is a
    /// separate field written independently of this one, so downgrading the
    /// header while still writing a v3 typeinfo payload produces a blob whose
    /// proto length prefix and typeinfo extent disagree, and the loader desyncs.
    pub fn get_version(&self) -> u8 {
        // Class bytecode is an out-of-band experimental version.
        if FFlag::DebugLuauUserDefinedClasses.get() {
            return LBC_VERSION_CLASSES.0 as u8;
        }

        if FFlag::LuauCompileFastpcall.get() {
            return 14;
        }

        LBC_VERSION_TARGET.0 as u8
    }
}

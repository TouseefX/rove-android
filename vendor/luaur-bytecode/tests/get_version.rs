//! Pins `BytecodeBuilder::get_version` to upstream `BytecodeBuilder::getVersion`.
//!
//! Upstream has exactly three branches:
//!
//! ```cpp
//! uint8_t BytecodeBuilder::getVersion()
//! {
//!     if (FFlag::DebugLuauUserDefinedClasses) return LBC_VERSION_CLASSES;
//!     if (FFlag::LuauCompileFastpcall)          return 14;
//!     return LBC_VERSION_TARGET;
//! }
//! ```
//!
//! The port used to carry extra branches that downgraded the emitted version to
//! 7/8/9/11 when the corresponding feature flags were on. Because the *type
//! encoding version* is written from a separate function, a downgraded header
//! still carries a v3 typeinfo payload, and the loader then disagrees with the
//! proto length prefix while remapping userdata types
//! (`LUAU_ASSERT!(offset == size)` in `remap_userdata_types`). This test exists
//! so that regression cannot come back silently.

use luaur_bytecode::records::bytecode_builder::BytecodeBuilder;
use luaur_common::enums::luau_bytecode_tag::{LBC_VERSION_CLASSES, LBC_VERSION_TARGET};
use luaur_common::records::f_value::FValue;
use luaur_common::FFlag;

/// Restores a flag to whatever it was when the test started, even on panic.
///
/// FastFlags are process-global statics, so every test that touches one has to
/// put it back — otherwise a restarted or re-ordered run starts from a state the
/// previous test left behind.
struct Restore {
    flag: &'static FValue<bool>,
    old: bool,
}

impl Restore {
    fn set(flag: &'static FValue<bool>, value: bool) -> Self {
        let old = flag.get();
        flag.set(value);
        Self { flag, old }
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        self.flag.set(self.old);
    }
}

/// Flags that must never influence the emitted version on their own.
fn version_flags() -> [&'static FValue<bool>; 4] {
    [
        &FFlag::LuauEmitCallFeedback,
        &FFlag::LuauCompileUdataDirect,
        &FFlag::LuauIntegerType2,
        &FFlag::LuauCompileDuptableConstantPack2,
    ]
}

/// `get_version` is a single-threaded knob in practice, and the flags it reads
/// are process-global; take a lock so a parallel test run cannot observe a
/// half-applied state.
fn lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn version_is_target_when_no_version_flag_is_set() {
    let _guard = lock();
    let _restores: Vec<Restore> = version_flags()
        .iter()
        .map(|f| Restore::set(f, false))
        .collect();

    let v = BytecodeBuilder::new(None).get_version();

    assert_eq!(v, LBC_VERSION_TARGET.0 as u8);
}

#[test]
fn unrelated_compile_flags_never_downgrade_the_version() {
    let _guard = lock();
    let _restores: Vec<Restore> = version_flags()
        .iter()
        .map(|f| Restore::set(f, true))
        .collect();

    let v = BytecodeBuilder::new(None).get_version();

    assert!(
        v == LBC_VERSION_TARGET.0 as u8 || v == 14 || v == LBC_VERSION_CLASSES.0 as u8,
        "got version {v}, which is not one upstream can emit"
    );
}

#[test]
fn fastpcall_selects_version_14() {
    let _guard = lock();
    let _classes = Restore::set(&FFlag::DebugLuauUserDefinedClasses, false);
    let _fastpcall = Restore::set(&FFlag::LuauCompileFastpcall, true);

    let v = BytecodeBuilder::new(None).get_version();

    assert_eq!(v, 14);
}

#[test]
fn classes_take_precedence_over_fastpcall() {
    let _guard = lock();
    let _fastpcall = Restore::set(&FFlag::LuauCompileFastpcall, true);
    let _classes = Restore::set(&FFlag::DebugLuauUserDefinedClasses, true);

    let v = BytecodeBuilder::new(None).get_version();

    assert_eq!(v, LBC_VERSION_CLASSES.0 as u8);
}

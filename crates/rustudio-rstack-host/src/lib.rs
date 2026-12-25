//! Spike B (design §7 step 2): a bare r-engine client boot, behind the
//! `rstack` contract in `rustudio-engine`.
//!
//! [`boot_client_engine`] constructs the real engine the way design D1
//! describes a live client: `RunContext::Client` (the default) in a live
//! (non-Studio) session, r-interface's GUI layer installed (D6 — through
//! r-interface's own `new_engine`, which layers `GuiLayer` onto the engine
//! for every non-server run), and the `phone` [`ClientProfile`] preset
//! applied as "the only source of what scripts read about who plays
//! today" (D1) — in production populated from rove auth, here the preset
//! Spike B specifies.
//!
//! [`missing_census`] is the read side of r-engine's unemulated-member
//! census (`Engine::missing` records, `output::Output::unemulated`
//! reports): feeding the engine real content (UniversalApp's scripts)
//! enumerates the hidden services it touches, by member and count — the
//! worklist the design's risk table promises. A bare boot touches none.
//!
//! Known debt, stated plainly: this workspace's `[patch.crates-io]` pins
//! `luau0-src`/`mlua-sys`/`mlua` to our vendored Luau 745 stack, so the
//! r-engine instance runs on it too instead of r-engine's own vendored
//! Luau 751 pair. r-engine compiles against mlua's safe API alone (it
//! never names `mlua_sys`), so the boot is unaffected; the stacks must be
//! unified before r-engine executes game bytecode at version boundaries
//! (docs/PORT.md).

use std::rc::Rc;

use r_engine::client_profile::{self, ClientProfile};
use r_engine::{Engine, Options, RunContext};

/// Boot a bare client engine: `RunContext::Client`, live (non-Studio)
/// session, r-interface's `GuiLayer` installed, `phone` client profile
/// applied.
pub fn boot_client_engine() -> Result<Rc<Engine>, String> {
    let mut options = Options::default();
    options.run_context = RunContext::Client;
    options.studio = false;
    let engine = r_interface::engine::new_engine(options)?;
    let preset = client_profile::preset("phone")
        .ok_or_else(|| "r-engine has no \"phone\" client profile preset".to_owned())?;
    let profile = ClientProfile::parse(&preset.to_string())?;
    engine.set_profile(profile);
    Ok(engine)
}

/// The unemulated members scripts have touched so far, as `(member,
/// count)` pairs in r-engine's report order (most used first). Empty
/// until a script reaches for something the engine does not emulate.
pub fn missing_census(engine: &Engine) -> Vec<(String, u64)> {
    engine
        .output
        .unemulated()
        .iter()
        .map(|entry| (entry.member.clone(), entry.count))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use r_engine::client_profile::DeviceKind;

    /// Spike B's boot proof: the real engine constructs with a client
    /// run context and a live session, takes the phone profile, has a
    /// laid-out GUI tree (the core installs layout before layers, and
    /// r-interface's GuiLayer completes it), and has touched no
    /// unemulated member yet.
    #[test]
    fn bare_client_engine_boots_with_phone_profile_and_gui_layer() {
        let engine = boot_client_engine().expect("bare client engine boots");
        assert_eq!(engine.options.run_context, RunContext::Client);
        assert!(!engine.options.studio, "a live game's client, not Studio");
        assert_eq!(
            engine.profile().device.kind,
            Some(DeviceKind::Phone),
            "the phone preset is applied"
        );
        assert!(
            engine.layout().borrow().is_some(),
            "GUI layout is installed with the GuiLayer"
        );
        assert!(
            missing_census(&engine).is_empty(),
            "a bare boot has touched no unemulated member: {:?}",
            missing_census(&engine)
        );
        engine.teardown();
    }
}

//! Prepare the pinned Player InExperience CoreGui away from the render thread.
//! Only the whole-model hash-pinned CDN file is admitted to this privileged
//! path. Each script is also signature checked and structurally normalized;
//! replicated/place scripts never use these larger Player-model limits.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use rustudio_core::core_scripts::{Bytecode, Installed, Patch};
use rustudio_core::doc::Document;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    NotStarted,
    Preparing,
    Ready,
    Failed(String),
}

enum State {
    NotStarted,
    Preparing,
    Ready(Arc<Patch>),
    Failed(String),
}

static STATE: Mutex<State> = Mutex::new(State::NotStarted);

/// Start or retry preparation. Calling repeatedly while preparing is harmless.
pub fn start() {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if matches!(*state, State::Preparing | State::Ready(_)) { return; }
    *state = State::Preparing;
    let spawn = std::thread::Builder::new().name("player-in-experience".into()).spawn(|| {
        let result = std::panic::catch_unwind(|| {
            let path = rustudio_core::studio_content::install_in_experience()?;
            prepare_verified(&path)
        }).unwrap_or_else(|_| Err("Player CoreGui preparation panicked".into()));
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        *state = match result {
            Ok(patch) => { log::info!("Player InExperience CoreGui verified and prepared"); State::Ready(Arc::new(patch)) },
            Err(e) => { log::warn!("Player InExperience CoreGui unavailable: {e}"); State::Failed(e) },
        };
    });
    if let Err(e) = spawn { *state = State::Failed(format!("could not start Player content worker: {e}")); }
}

pub fn status() -> Status {
    match &*STATE.lock().unwrap_or_else(|e| e.into_inner()) {
        State::NotStarted => Status::NotStarted,
        State::Preparing => Status::Preparing,
        State::Ready(_) => Status::Ready,
        State::Failed(e) => Status::Failed(e.clone()),
    }
}

/// Prepare only the model matching the built-in hash, not arbitrary bytecode.
fn prepare_verified(path: &Path) -> Result<Patch, String> {
    let bytes = rustudio_core::studio_content::read_verified_in_experience(path)?;
    let mut patch = rustudio_core::core_scripts::decode(&bytes)?;
    let root = patch.dom.root().children().iter().filter_map(|r| patch.dom.get_by_ref(*r))
        .find(|i| i.name == "PatchRoot").ok_or("Player CoreGui has no PatchRoot")?;
    let scripts = root.children().iter().filter_map(|r| patch.dom.get_by_ref(*r))
        .find(|i| i.name == "CoreScripts").ok_or("Player CoreGui has no CoreScripts")?;
    if !scripts.children().iter().filter_map(|r| patch.dom.get_by_ref(*r))
        .any(|i| i.name == "StarterScript" && patch.bytecode.contains_key(&i.referent())) {
        return Err("Player CoreGui has no StarterScript bytecode".into());
    }
    let trust = rustudio_join::program_check::PublicTrust::embedded().map_err(|e| e.to_string())?;
    let mut prepared: HashMap<Bytecode, Bytecode> = HashMap::new();
    for source in patch.bytecode.values_mut() {
        if let Some(existing) = prepared.get(source) {
            *source = existing.clone();
            continue;
        }
        let body = source.strip_prefix(&[0x52, 0x7a, 0x10, 0x4a, 0x5b, 0x32, 0x09, 0xe0])
            .ok_or("Player CoreGui script has an unexpected wrapper")?;
        trust.verify_player_app_probe(body).map_err(|e| format!("Player CoreGui signature: {e}"))?;
        let normalized = rustudio_join::bytecode_format::normalize_player_app_probe(body)
            .map_err(|e| format!("Player CoreGui bytecode: {e}"))?;
        let m = &normalized.metadata;
        if m["bytecode_version"] != 14 || m["type_version"] != 3
            || m["trailer_bytes"] != 24 || m["prototype_extension_bytes"] != 0 {
            return Err("Player CoreGui has unsupported bytecode metadata".into());
        }
        let normalized: Bytecode = Arc::from(normalized.bytes);
        prepared.insert(source.clone(), normalized.clone());
        *source = normalized;
    }
    log::info!("Player InExperience: prepared {} scripts ({} distinct)", patch.bytecode.len(), prepared.len());
    Ok(patch)
}

/// Clone only a successfully prepared, hash-pinned model into the live world.
pub fn install(doc: &mut Document) -> Result<Installed, String> {
    let patch = match &*STATE.lock().unwrap_or_else(|e| e.into_inner()) {
        State::Ready(patch) => patch.clone(),
        State::Failed(e) => return Err(e.clone()),
        State::Preparing => return Err("Player InExperience is still preparing".into()),
        State::NotStarted => return Err("Player InExperience preparation was not started".into()),
    };
    rustudio_core::core_scripts::install_cloned(doc, &patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_untrusted_file_before_decoding() {
        let path = std::env::temp_dir().join(format!("rs-inexperience-untrusted-{}.rbxm", std::process::id()));
        std::fs::write(&path, b"<roblox! forged").unwrap();
        assert!(prepare_verified(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn optional_pinned_in_experience_prepares_and_installs() {
        let Some(path) = std::env::var_os("RUSTUDIO_IN_EXPERIENCE_TEST_MODEL") else { return };
        let patch = prepare_verified(Path::new(&path)).expect("verified Player CoreGui should prepare");
        let mut doc = Document::new_place();
        let installed = rustudio_core::core_scripts::install_cloned(&mut doc, &patch).unwrap();
        assert!(installed.scripts.contains_key("StarterScript"));
        assert!(!installed.modules.is_empty());
        let root = doc.dom.root_ref();
        let core = doc.find_child(root, "CoreGui").unwrap();
        assert!(rustudio_core::default_scripts::child_named(&doc, core, "RobloxGui").is_some());
        println!("InExperience probe: {} scripts, {} modules installed", installed.scripts.len(), installed.modules.len());
        let players = doc.find_child(root, "Players").unwrap();
        let player = doc.dom.insert(players, rbx_dom_weak::InstanceBuilder::new("Player").with_name("OfflineProbe"));
        doc.dom.get_by_ref_mut(players).unwrap().properties.insert(rbx_dom_weak::ustr("LocalPlayer"), rbx_dom_weak::types::Variant::Ref(player));
        let rt = crate::runtime::Runtime::new().unwrap();
        let mut world = crate::runtime::World::new(doc, crate::runtime::RunMode::Client);
        world.side = crate::runtime::Side::Client;
        rt.enter(world);
        rt.bind_globals().unwrap();
        rt.start_core_scripts(installed).expect("Player StarterScript should load");
        rt.dispatch();
        let world = rt.leave();
        for (level, text) in world.output.iter().take(20) {
            println!("InExperience startup: {level:?}: {text}");
        }
        // The offline fixture cannot prove that asynchronous GUI mounted or
        // that a reset reaches a real server; its output is diagnostic.
    }
}

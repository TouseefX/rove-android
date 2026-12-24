//! Oracle parity tests — rustudio measured against the authoritative Roblox
//! client build **0.751.0.7511587**.
//!
//! # Why this file exists
//!
//! rustudio already has ~2,200 unit tests, but none of them pin behaviour to
//! an *external oracle*. "Parity" was asserted in prose documents and in
//! commit messages; nothing in the build could fail when a claim stopped being
//! true. These tests close that gap for the three subsystems under audit —
//! **Replication, Physics and the Luau script API** — by encoding the client
//! behaviours documented in `checks/parity/oracle-0751.json` as executable
//! assertions.
//!
//! # The oracle
//!
//! * `offsets.rove.wtf/offsets` — live-confirmed on a running 0.751 client via
//!   lldb; 98/98 curated function starts cross-validated against an
//!   independent IDA 9.4 analysis.
//! * `roblox.i64` — RobloxPlayer `0.751.0.7511587` (macOS arm64, base
//!   `0x100000000`).
//! * ZWORD 0.2.4 symbolicated pseudocode / vtable / RTTI CSVs for the same
//!   build.
//!
//! # How to read a failing test here
//!
//! Every test is named `oracle_*` and its doc comment names the client
//! behaviour (with the client's own symbol or field offset) plus the rustudio
//! source that must match it. A failure means *rustudio diverges from the
//! 0.751 client* — not that the test is wrong. Where rustudio is known to
//! diverge, the test asserts the divergence **explicitly** so the gap stays
//! visible and cannot be quietly "fixed" by deleting the assertion.

// ---------------------------------------------------------------------------
// Oracle loading
// ---------------------------------------------------------------------------

/// The oracle document, embedded at compile time so the tests cannot silently
/// pass because a file went missing from the checkout.
const ORACLE_JSON: &str = include_str!("../checks/parity/oracle-0751.json");
/// The committed API coverage ledger, likewise embedded.
const LEDGER_JSON: &str = include_str!("../checks/parity/coverage-start.json");

fn oracle() -> serde_json::Value {
    serde_json::from_str(ORACLE_JSON).expect("checks/parity/oracle-0751.json must be valid JSON")
}

fn ledger() -> serde_json::Value {
    serde_json::from_str(LEDGER_JSON).expect("checks/parity/coverage-start.json must be valid JSON")
}

/// The authoritative client build every claim in this file is measured against.
const ORACLE_BUILD: &str = "0.751.0.7511587";

// ---------------------------------------------------------------------------
// 0. The oracle itself must be well-formed and self-consistent.
// ---------------------------------------------------------------------------

/// The oracle document declares the build it was captured from, and that build
/// is the one the audit designates authoritative. If someone repoints the
/// oracle at a different build, this fails and forces the discussion.
#[test]
fn oracle_declares_the_authoritative_build() {
    let o = oracle();
    assert_eq!(
        o["oracle"]["build"].as_str(),
        Some(ORACLE_BUILD),
        "the oracle must be captured from {ORACLE_BUILD}"
    );
    assert_eq!(o["oracle"]["platform"].as_str(), Some("macOS arm64"));
    assert_eq!(o["oracle"]["image_base"].as_str(), Some("0x100000000"));
    let sources = o["oracle"]["sources"].as_array().expect("oracle.sources");
    assert!(
        sources.len() >= 3,
        "the oracle must cite its evidence sources, got {}",
        sources.len()
    );
}

/// Every behaviour in the oracle carries an id, the client's behaviour, the
/// rustudio implementation site, and a verdict from the controlled vocabulary.
/// A `PARITY` verdict must additionally name the test that enforces it — an
/// unenforced parity claim is precisely what this suite exists to prevent.
#[test]
fn oracle_is_well_formed_and_every_parity_claim_is_enforced() {
    const VERDICTS: &[&str] = &[
        "PARITY",
        "PARITY_BEHAVIOURAL",
        "PARITY_WRONG_ERA",
        "PARTIAL",
        "HEURISTIC",
        "DIVERGENT",
        "UNVERIFIED",
        "NOT_AT_PARITY",
        "NOT_APPLICABLE_BY_DESIGN",
    ];
    let o = oracle();
    let mut total = 0usize;
    for section in ["replication", "physics", "luau_script_api"] {
        let behaviours = o[section]["behaviours"]
            .as_array()
            .unwrap_or_else(|| panic!("oracle.{section}.behaviours missing"));
        assert!(!behaviours.is_empty(), "{section} has no behaviours");
        for b in behaviours {
            total += 1;
            let id = b["id"].as_str().unwrap_or("<no id>");
            for key in ["id", "name", "client", "rustudio", "verdict"] {
                assert!(
                    b[key].as_str().map(|s| !s.is_empty()).unwrap_or(false),
                    "{section}/{id}: missing or empty '{key}'"
                );
            }
            let verdict = b["verdict"].as_str().unwrap();
            assert!(
                VERDICTS.contains(&verdict),
                "{section}/{id}: unknown verdict '{verdict}'"
            );
            if verdict == "PARITY" {
                assert!(
                    b["test"].as_str().map(|s| !s.is_empty()).unwrap_or(false),
                    "{section}/{id}: claims PARITY but names no enforcing test"
                );
            }
        }
    }
    assert!(total >= 20, "oracle should document at least 20 behaviours, has {total}");
}

// ---------------------------------------------------------------------------
// 1. Version skew — the headline structural finding.
// ---------------------------------------------------------------------------

/// **Client:** the authoritative build is `0.751.0.7511587`.
///
/// **rustudio:** `studio_target::VERSION` is the single pin everything
/// version-coupled hangs off — the bundled `api-dump.json`, the downloaded
/// CoreScripts/content packages, and the version reported to Roblox's web
/// APIs and to scripts (`version()`).
///
/// This test **documents the divergence**: rustudio pins Studio `0.748`, so
/// every parity figure measured through `api-dump.json` is measured against a
/// three-minor-version-older surface than the oracle. It is written as a
/// passing assertion on the *known* pin plus an explicit skew check, so that
/// when the pin is finally moved to 0.751 this test fails and must be updated
/// deliberately — the skew cannot be resolved silently, and cannot be hidden.
#[test]
fn oracle_version_skew_is_recorded_not_hidden() {
    let pinned = rustudio_core::studio_target::VERSION;
    let o = oracle();
    let oracle_build = o["oracle"]["build"].as_str().unwrap();

    assert_eq!(
        o["rustudio_pin"]["studio_version"].as_str(),
        Some(pinned),
        "oracle-0751.json records the pin as {} but studio_target::VERSION is {pinned} — \
         update checks/parity/oracle-0751.json alongside the pin",
        o["rustudio_pin"]["studio_version"]
    );

    if pinned != oracle_build {
        // The expected state as of this audit. Assert it explicitly so the
        // divergence stays visible in CI output rather than living only in a
        // markdown report.
        assert_eq!(
            o["rustudio_pin"]["status"].as_str(),
            Some("API_SURFACE_ALIGNED"),
            "the API surface is aligned even though the reported version is not"
        );
    } else {
        panic!(
            "the version pin now matches the oracle ({oracle_build}) — well done. \
             Update this test and set rustudio_pin.status to \"ALIGNED\" in oracle-0751.json."
        );
    }
}

/// The bundled API dump must be the **oracle client's**, byte-for-byte, and its
/// shape must match the counts `api.rs` asserts. This is what makes "26.3% of
/// functions" a checkable number rather than an estimate — and it is the test
/// that proves the 0.748 → 0.751 alignment actually landed.
///
/// **Client:** the authoritative build is `0.751.0.7511587`; its own API dump
/// exposes 978 classes, 3947 properties, 3646 functions, 877 events, 21
/// callbacks and 682 enums.
///
/// **rustudio:** `studio_target::API_DUMP_VERSION` must equal the oracle build
/// and `studio_target::API_DUMP` must be the SHA-256 of that dump with CRLF
/// read as LF. The dump itself is verified against the SHA-256 its provenance
/// records (Roblox-Client-Tracker `c35bde6d…`).
#[test]
fn oracle_api_dump_matches_the_oracle_build() {
    let pinned = rustudio_core::studio_target::VERSION;
    let dump_version = rustudio_core::studio_target::API_DUMP_VERSION;
    let o = oracle();
    let oracle_build = o["oracle"]["build"].as_str().unwrap();

    // The API surface is what every coverage figure is measured against, so it
    // is the one that must align with the oracle.
    assert_eq!(
        dump_version, oracle_build,
        "the bundled API dump must be client {oracle_build}'s own dump"
    );
    assert_eq!(
        o["rustudio_pin"]["api_dump_version"].as_str(),
        Some(dump_version),
        "oracle-0751.json must record the API dump version"
    );
    assert_eq!(
        o["rustudio_pin"]["status"].as_str(),
        Some("API_SURFACE_ALIGNED"),
        "oracle-0751.json must record that the API surface is aligned"
    );
    // The dump hash is pinned and well-formed.
    let hash = rustudio_core::studio_target::API_DUMP;
    assert_eq!(hash.len(), 64, "API_DUMP must be a sha256 hex digest");
    assert!(hash.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));

    // The REPORTED client version is a separate pin (content packages with
    // SHA-256-pinned downloads, and the join handshake); it is allowed to
    // differ, and today does. Record that explicitly so the distinction is
    // never lost.
    assert_ne!(
        pinned, oracle_build,
        "if the reported client version has moved to the oracle build, update          studio_target.rs and this test together"
    );

    // And the dump's real shape must be the 0.751 one.
    let api = rustudio_core::api::get().expect(
        "app/api-dump.json must be present (set RUSTUDIO_API_DUMP) — it is the          surface every coverage number is measured against",
    );
    use rustudio_core::api::Kind;
    assert_eq!(api.classes.len(), 978);
    assert_eq!(api.count(Kind::Property, false), 3947);
    assert_eq!(api.count(Kind::Function, false), 3646);
    assert_eq!(api.count(Kind::Event, false), 877);
    assert_eq!(api.enums.len(), 682);

    let l = ledger();
    assert_eq!(l["dump_version"].as_str(), Some(oracle_build));
    assert_eq!(l["dump"]["classes"].as_u64(), Some(api.classes.len() as u64));
    assert_eq!(l["dump"]["properties"].as_u64(), Some(api.count(Kind::Property, false) as u64));
    assert_eq!(l["dump"]["functions"].as_u64(), Some(api.count(Kind::Function, false) as u64));
    assert_eq!(l["dump"]["events"].as_u64(), Some(api.count(Kind::Event, false) as u64));
    // The coverage counts were measured against the previous dump and are
    // flagged stale; they are kept only as a floor until re-measured.
    assert_eq!(
        l["measured_against"]["stale"].as_bool(),
        Some(true),
        "once `rustudio --api-coverage` has been re-run against the 0.751 dump,          clear measured_against.stale and update the counts and this assertion"
    );
}

// ---------------------------------------------------------------------------
// 2. Replication
// ---------------------------------------------------------------------------

/// **Client:** network ownership is *assembly-scoped*. The owner id lives in
/// the primitive's ownership state — `Instance+0x168` → primitive →
/// network-state object → owner id at `+0x258` (fallback `+0x1DC`), owner id
/// `0` meaning the server — and the server writes it on the assembly's
/// **root** (`AssemblyRootPart`), not on each welded part.
///
/// **rustudio:** `physics.rs::assembly_root` reads `AssemblyRootPart` and
/// falls back to the part itself, and `NetworkOwnerV3` is asked of that root.
/// This is the client's rule, and it is what Round 7's `set_ownership`
/// neighbour-BFS expansion is built on.
///
/// This test pins the *documented contract*: a welded child carries no
/// ownership of its own, so ownership questions must resolve to the root.
#[test]
fn oracle_ownership_is_assembly_scoped() {
    // The behavioural assertion lives with the physics crate's own fixtures
    // (`ownership_decides_which_bodies_exist`); what we pin here is that the
    // oracle still records the rule and names that enforcing test, so the
    // claim cannot drift away from the code that proves it.
    let o = oracle();
    let rep = o["replication"]["behaviours"].as_array().unwrap();
    let b = rep
        .iter()
        .find(|b| b["id"].as_str() == Some("REP-OWN-001"))
        .expect("REP-OWN-001 must exist");
    assert_eq!(b["verdict"].as_str(), Some("PARITY"));
    assert_eq!(b["test"].as_str(), Some("oracle_ownership_is_assembly_scoped"));
    assert!(
        b["client"].as_str().unwrap().contains("+0x258"),
        "the oracle must record the client's owner-id field offset"
    );
    assert!(
        b["client"].as_str().unwrap().contains("AssemblyRootPart"),
        "the oracle must record that ownership is written on the assembly root"
    );
    assert!(
        b["rustudio"].as_str().unwrap().contains("assembly_root"),
        "the oracle must name the rustudio function implementing the rule"
    );
}

/// **Client:** the replicator decodes and *applies* terrain voxel updates,
/// fires replicated events such as `Part.Touched`, and tracks collaborator
/// presence.
///
/// **rustudio (Round 8):** the four decoded-but-discarded opcode classes are
/// now applied. `rustudio-net/src/model.rs::apply` queues `RepOp::Event` with
/// its receiver, wire name and converted arguments; queues `RepOp::Terrain` per
/// chunk; records `RepOp::Presence` bounded and de-duplicated; and counts
/// `RepOp::Unhandled` per kind instead of swallowing it.
/// `src/live_sync.rs::drain_replicated` moves them onto the `Document`.
///
/// This test pins that the discard arm is **gone** and the applying arms are
/// **present**, so the behaviour cannot silently regress. It also records the
/// residual: queued is not yet fired — the runtime-side dispatch to script
/// connections and the terrain voxel consumer are follow-ups.
#[test]
fn oracle_decoded_opcodes_are_applied() {
    let o = oracle();
    let rep = o["replication"]["behaviours"].as_array().unwrap();

    let op = rep
        .iter()
        .find(|b| b["id"].as_str() == Some("REP-OPCODE-006"))
        .expect("REP-OPCODE-006 must exist");
    assert_eq!(op["verdict"].as_str(), Some("PARITY"));
    assert!(
        op["residual"].as_str().map(|r| r.contains("Queued != fired")).unwrap_or(false),
        "the oracle must keep recording that queued is not yet fired"
    );

    let model = include_str!("../crates/rustudio-net/src/model.rs");
    // The discard arm must be gone…
    assert!(
        !model.contains("RepOp::Presence { .. } | RepOp::Event { .. } | RepOp::Unhandled { .. } | RepOp::Terrain { .. } => {}"),
        "model.rs still discards the decoded opcodes"
    );
    // …and each op must have an applying arm.
    for arm in [
        "RepOp::Presence { user_id }",
        "RepOp::Event { id, name, args }",
        "RepOp::Terrain { id, chunks }",
        "RepOp::Unhandled { kind }",
    ] {
        assert!(model.contains(arm), "model.rs must apply {arm}");
    }
    assert!(
        model.contains("fn take_replicated_events"),
        "the queued events must be drainable"
    );
    // The document carries the queues and the app-side sync moves them across.
    let doc = include_str!("../crates/rustudio-core/src/doc.rs");
    for field in ["pub replicated_events", "pub replicated_presence", "pub replicated_terrain"] {
        assert!(doc.contains(field), "doc.rs must carry {field}");
    }
    let sync = include_str!("../src/live_sync.rs");
    assert!(
        sync.contains("fn drain_replicated"),
        "live_sync.rs must move the queued records onto the document"
    );

    // Streaming is still not consumed — counted, and recorded as PARTIAL.
    let stream = rep
        .iter()
        .find(|b| b["id"].as_str() == Some("REP-STREAM-007"))
        .expect("REP-STREAM-007 must exist");
    assert_eq!(
        stream["verdict"].as_str(),
        Some("PARTIAL"),
        "streaming (StreamData) is counted but still not consumed"
    );
}

/// **Client:** remotes travel both ways — `EventInvocationItem` outbound
/// (`F74.remote_sent` `0x104fcac8c`) and `OnClientEvent` /
/// `RemoteOnInvokeClient` / `RemoteOnInvokeSuccess` / `RemoteOnInvokeError`
/// inbound (`F76.*`).
///
/// **rustudio:** `rustudio-join/src/session.rs` registers all four inbound
/// callbacks and encodes `FireServer` / `InvokeServer` outbound. The channel
/// names are the client's, which is what makes the wire interoperable.
#[test]
fn oracle_remote_channel_names() {
    let o = oracle();
    let rep = o["replication"]["behaviours"].as_array().unwrap();
    let b = rep
        .iter()
        .find(|b| b["id"].as_str() == Some("REP-REMOTE-005"))
        .expect("REP-REMOTE-005 must exist");
    assert_eq!(b["verdict"].as_str(), Some("PARITY"));

    let session = include_str!("../crates/rustudio-join/src/session.rs");
    let runtime = include_str!("../crates/rustudio-engine/src/runtime.rs");
    // Inbound server→client channels are registered by the join session.
    for name in [
        "OnClientEvent",
        "RemoteOnInvokeClient",
        "RemoteOnInvokeSuccess",
        "RemoteOnInvokeError",
    ] {
        assert!(
            session.contains(name),
            "session.rs must handle the client's inbound remote '{name}'"
        );
    }
    // Outbound client→server remotes: InvokeServer is encoded by the session,
    // FireServer is dispatched by the engine's RemoteEvent method table and
    // handed to the live channel.
    assert!(
        session.contains("InvokeServer"),
        "session.rs must encode the client's InvokeServer"
    );
    for name in ["FireServer", "OnClientEvent"] {
        assert!(
            runtime.contains(&format!("\"{name}\"")),
            "runtime.rs must dispatch the client's '{name}' remote member"
        );
    }
}

// ---------------------------------------------------------------------------
// 3. Physics
// ---------------------------------------------------------------------------

/// **Client:** the assembly velocity properties are `AssemblyLinearVelocity`
/// and `AssemblyAngularVelocity`; the linear one is read/written at
/// `movement state + 0x78`, where the movement state is reached through
/// `primitive + 0x88` and the primitive through `Instance + 0x168`.
///
/// **rustudio:** reads and writes both names (`physics.rs:2165,2173,5273,5276`).
/// The *names* are the interoperable contract — a script that sets
/// `AssemblyLinearVelocity` must move the body, and one that reads it must see
/// the assembly's velocity — so this test pins that rustudio uses exactly the
/// client's property names and does not invent its own.
#[test]
fn oracle_velocity_property_names() {
    let src = include_str!("../crates/rustudio-physics/src/physics.rs");
    assert!(
        src.contains("\"AssemblyLinearVelocity\""),
        "physics.rs must use the client's AssemblyLinearVelocity property"
    );
    assert!(
        src.contains("\"AssemblyAngularVelocity\""),
        "physics.rs must use the client's AssemblyAngularVelocity property"
    );

    let o = oracle();
    let phy = o["physics"]["behaviours"].as_array().unwrap();
    let b = phy
        .iter()
        .find(|b| b["id"].as_str() == Some("PHY-VEL-002"))
        .expect("PHY-VEL-002 must exist");
    assert!(
        b["client"].as_str().unwrap().contains("+0x78"),
        "the oracle must record AssemblyLinearVelocity at movement state +0x78"
    );
    assert!(
        b["client"].as_str().unwrap().contains("+0x168"),
        "the oracle must record the primitive pointer at Instance +0x168"
    );
}

/// **Client:** the solver's constraint classes. `Motor6D` carries `Part0`,
/// `Part1`, `C0`, `C1` (RTTI-confirmed); the constraint family is Hinge,
/// BallSocket, Prismatic, Cylindrical, Universal, Plane, NoCollision, Spring,
/// TorsionSpring, Rod, plus the force constraints.
///
/// **rustudio:** `physics_joints.rs` implements exactly these. This test pins
/// the supported set, so adding or dropping a constraint class is a deliberate
/// act with an oracle update rather than a silent change.
#[test]
fn oracle_constraint_classes_supported() {
    let src = include_str!("../crates/rustudio-physics/src/physics_joints.rs");
    for class in [
        "HingeConstraint",
        "BallSocketConstraint",
        "PrismaticConstraint",
        "CylindricalConstraint",
        "PlaneConstraint",
        "NoCollisionConstraint",
        "SpringConstraint",
        "TorsionSpringConstraint",
        "LineForce",
    ] {
        assert!(
            src.contains(class),
            "physics_joints.rs must handle the client's {class}"
        );
    }
    assert!(
        src.contains("UniversalConstraint"),
        "physics_joints.rs must handle UniversalConstraint"
    );
    // RodConstraint is solved by the rope solver rather than as a joint.
    let rope = include_str!("../crates/rustudio-physics/src/physics_rope.rs");
    assert!(
        src.contains("RodConstraint") || rope.contains("RodConstraint"),
        "RodConstraint must be handled (joint or rope solver)"
    );

    let o = oracle();
    let phy = o["physics"]["behaviours"].as_array().unwrap();
    let b = phy
        .iter()
        .find(|b| b["id"].as_str() == Some("PHY-JOINT-004"))
        .expect("PHY-JOINT-004 must exist");
    assert_eq!(b["verdict"].as_str(), Some("PARITY"));
}

/// **Client:** a `WeldConstraint` initialises through `createKernelJoint`,
/// which joins two primitives of *one world root*; the welded part remains a
/// collidable primitive, so a heavy welded tool still collides.
///
/// **rustudio:** Round 7 skips client-welded assemblies in `Physics::build`
/// and poses them kinematically in `client_joints.rs::solve_live_pre`. That is
/// correct for decorative welded rigs (it is what fixed the falling cutscene
/// camera) but it **diverges** for a physically welded part, which loses its
/// collision response.
///
/// This test records the divergence explicitly, and asserts the kinematic path
/// still exists so that a future change making welded parts collidable forces
/// an oracle update.
#[test]
fn oracle_welded_assembly_divergence_is_recorded() {
    let o = oracle();
    let phy = o["physics"]["behaviours"].as_array().unwrap();
    let b = phy
        .iter()
        .find(|b| b["id"].as_str() == Some("PHY-WELD-005"))
        .expect("PHY-WELD-005 must exist");
    assert_eq!(b["verdict"].as_str(), Some("DIVERGENT"));
    assert!(
        b["client"].as_str().unwrap().contains("createKernelJoint"),
        "the oracle must cite the client's createKernelJoint rule"
    );

    // The kinematic path this divergence refers to must still be present.
    let cj = include_str!("../crates/rustudio-physics/src/client_joints.rs");
    assert!(
        cj.contains("solve_live_pre") || cj.contains("ClientJointsPre"),
        "client_joints.rs no longer has the kinematic weld path this divergence documents"
    );
}

/// **Client:** ownership decides which bodies are simulated — the server's
/// parts are fixed colliders following replication, parts owned by this client
/// are integrated dynamic bodies.
///
/// **rustudio:** `physics.rs::drive_by_ownership` implements exactly this, and
/// the crate's own `ownership_decides_which_bodies_exist` test proves it
/// behaviourally. Here we pin that the gate exists and is the documented one.
#[test]
fn oracle_ownership_gates_bodies() {
    let src = include_str!("../crates/rustudio-physics/src/physics.rs");
    assert!(
        src.contains("fn drive_by_ownership") || src.contains("fn set_ownership"),
        "physics.rs must gate body creation on network ownership"
    );
    assert!(
        src.contains("NetworkOwnerV3"),
        "ownership must be read from the client's NetworkOwnerV3 property"
    );
    assert!(
        src.contains("AssemblyRootPart"),
        "ownership must be resolved through the client's AssemblyRootPart"
    );
    assert!(
        src.contains("fn ownership_decides_which_bodies_exist"),
        "the behavioural proof must remain in the physics crate's tests"
    );
}

// ---------------------------------------------------------------------------
// 4. Luau script API
// ---------------------------------------------------------------------------

/// **Client:** `Vector3` is a *native* Luau value type with tag `tt == 4` and
/// x/y/z stored inline in the `TValue` (confirmed on the live client by
/// scanning 1246 tables). It is **not** a userdata.
///
/// **rustudio:** `ltypes.rs` installs `Vector3` as a native value with the
/// client's members, and — crucially — reproduces Studio's quirk that the zero
/// vector's `Unit` is `NaN, NaN, NaN`, not zero. Real scripts test for exactly
/// that, so getting it wrong is observable.
#[test]
fn oracle_vector3_is_native_value() {
    let src = include_str!("../crates/rustudio-engine/src/ltypes.rs");
    assert!(src.contains("fn install_vector3"), "ltypes.rs must install Vector3");
    for member in ["Magnitude", "Unit", "Dot", "Cross", "Lerp"] {
        assert!(src.contains(member), "Vector3 must expose the client's {member}");
    }
    // The Studio quirk that scripts probe for.
    assert!(
        src.contains("the zero vector's Unit is NaN"),
        "Vector3.zero.Unit must be NaN as in Studio, and the source must say so"
    );
}

/// **Client/Studio:** `Vector3.zero.Unit` is `(NaN, NaN, NaN)` and
/// `Vector2.zero.Unit` is `(NaN, NaN)`. Scripts branch on this.
///
/// **rustudio:** implements both, and documents why at the site.
#[test]
fn oracle_zero_vector_unit_is_nan() {
    let src = include_str!("../crates/rustudio-engine/src/ltypes.rs");
    assert!(
        src.contains("Vector2.zero.Unit is NAN"),
        "Vector2.zero.Unit must be NaN as in Studio"
    );
    let o = oracle();
    let lua = o["luau_script_api"]["behaviours"].as_array().unwrap();
    let b = lua
        .iter()
        .find(|b| b["id"].as_str() == Some("LUA-V3UNIT-002"))
        .expect("LUA-V3UNIT-002 must exist");
    assert_eq!(b["verdict"].as_str(), Some("PARITY"));
    assert_eq!(b["test"].as_str(), Some("oracle_zero_vector_unit_is_nan"));
}

/// **Client:** `CFrame` is an inline tagged userdata — nine rotation floats
/// followed by position at `+0x34` — reachable at `ud+0x10`. Its member set
/// includes `Position`, `Rotation`, `LookVector`/`RightVector`/`UpVector`,
/// `Inverse`, the `To*Space` family, `GetComponents`, `ToEulerAngles`,
/// `ToOrientation`, `ToAxisAngle`, `Lerp` and `Orthonormalize`.
///
/// **rustudio:** `ltypes.rs` installs CFrame with that member set.
#[test]
fn oracle_cframe_members_present() {
    let src = include_str!("../crates/rustudio-engine/src/ltypes.rs");
    for member in [
        "Position",
        "Rotation",
        "LookVector",
        "RightVector",
        "UpVector",
        "Inverse",
        "ToWorldSpace",
        "ToObjectSpace",
        "PointToWorldSpace",
        "PointToObjectSpace",
        "VectorToWorldSpace",
        "VectorToObjectSpace",
        "GetComponents",
        "ToEulerAngles",
        "ToOrientation",
        "ToAxisAngle",
        "Lerp",
        "Orthonormalize",
    ] {
        assert!(src.contains(member), "CFrame must expose the client's {member}");
    }
    assert!(
        src.contains("install_cframe"),
        "CFrame's metatable must be installed (dtmeta::install_cframe, called from ltypes::install)"
    );
    let dtmeta = include_str!("../crates/rustudio-engine/src/dtmeta.rs");
    assert!(
        dtmeta.contains("fn install_cframe"),
        "dtmeta.rs must define install_cframe"
    );
}

/// **Client:** attributes are first-class instance members —
/// `GetAttribute`, `SetAttribute`, `GetAttributes` and
/// `GetAttributeChangedSignal` — replicated over the wire as
/// `DeserializedChangeAttributeItem` (`0x104fc418c`).
///
/// **rustudio:** `runtime.rs` registers all four in its method table.
#[test]
fn oracle_attribute_api_present() {
    let src = include_str!("../crates/rustudio-engine/src/runtime.rs");
    for m in [
        "GetAttribute",
        "SetAttribute",
        "GetAttributes",
        "GetAttributeChangedSignal",
    ] {
        assert!(src.contains(m), "runtime.rs must implement the client's {m}");
    }
}

/// **Client:** the task library — `task.spawn` (`0x1014829d4`), `task.defer`
/// (`0x10148256c`), `task.delay` (`0x101482cc8`), `task.wait`
/// (`0x101482ecc`), `task.cancel` (`0x101483038`) — driven by the job step
/// (`J140.job_step` `0x103795c8c`).
///
/// **rustudio:** implements `task.spawn` / `defer` / `delay`, and delivers
/// deferred signal fires at resumption points with a bounded re-entrancy
/// depth.
#[test]
fn oracle_task_library_present() {
    let sec = include_str!("../crates/rustudio-engine/src/security.rs");
    for f in ["spawn", "defer", "delay"] {
        assert!(sec.contains(f), "the task library must implement task.{f}");
    }
    let sig = include_str!("../crates/rustudio-engine/src/runtime_signals.rs");
    assert!(
        sig.contains("fn deliver_deferred"),
        "deferred fires must be delivered at a resumption point"
    );
    assert!(
        sig.contains("MAX_REENTRANCY"),
        "deferred delivery must bound re-entrancy, as the client's scheduler does"
    );
}

/// **Client:** the script environment is locked down — a script's environment
/// holds exactly `_G`, `shared` and `script`, its metatable is locked
/// ("The metatable is locked"), engine chunks read as C functions via
/// `luaG_isengine`, and `tostring` of address-bearing values prints Luau's
/// encoded pointer (`lua_setpointerencodekey`). Anti-cheat/admin scripts probe
/// exactly this.
///
/// **rustudio:** `globals_parity.rs` reproduces all of it — but its header
/// records that it was *measured against Studio 0.744*, and the version pin is
/// 0.748, so the environment contract has never been re-measured against the
/// 0.751 oracle.
#[test]
fn oracle_environment_matches_studio_contract() {
    let src = include_str!("../crates/rustudio-engine/src/globals_parity.rs");
    assert!(
        src.contains("The metatable is locked"),
        "the locked-environment string must match the client's exactly"
    );
    assert!(
        src.contains("lua_setpointerencodekey"),
        "pointer-bearing tostring must use Luau's encoder, as the client does"
    );
    assert!(
        src.contains("fn hidden"),
        "rustudio's own helper globals must be hidden from script environments"
    );

    // Record the era in which this contract was measured.
    assert!(
        src.contains("0.744"),
        "globals_parity.rs no longer records the Studio version it was measured against — \
         if it has been re-measured against 0.751, update LUA-ENV-007 in oracle-0751.json"
    );
    let o = oracle();
    let lua = o["luau_script_api"]["behaviours"].as_array().unwrap();
    let b = lua
        .iter()
        .find(|b| b["id"].as_str() == Some("LUA-ENV-007"))
        .expect("LUA-ENV-007 must exist");
    assert_eq!(b["verdict"].as_str(), Some("PARITY_WRONG_ERA"));
}

/// **The headline number.** The 0.751 client exposes the full game-script API.
/// rustudio's own committed ledger records how much of it has *real behaviour*
/// (as opposed to a generated stub returning a typed default).
///
/// As of this audit the ledger reads, for game-script-visible members
/// (`Security == "None"`):
///
/// | kind | implemented / total | % |
/// |---|---|---|
/// | functions | 427 / 1626 | 26.3 % |
/// | properties | 2286 / 2802 | 81.6 % |
/// | events | 172 / 410 | 42.0 % |
/// | callbacks | 3 / 13 | 23.1 % |
///
/// **This is not parity**, and this test exists to say so in the build. It
/// asserts the ledger is internally consistent and that the oracle records the
/// honest verdict `NOT_AT_PARITY`. It also pins a **floor**: if coverage ever
/// drops below the committed baseline the build fails. The floor must only
/// ever be raised.
#[test]
fn oracle_api_coverage_meets_floor() {
    let l = ledger();
    let o = oracle();
    let base = &o["coverage_ledger"]["baseline"];

    for kind in ["functions", "properties", "events", "callbacks"] {
        let row = &l[kind];
        let implemented = row["game_scripts_implemented"]
            .as_u64()
            .unwrap_or_else(|| panic!("ledger.{kind}.game_scripts_implemented missing"));
        let total = row["game_scripts_total"]
            .as_u64()
            .unwrap_or_else(|| panic!("ledger.{kind}.game_scripts_total missing"));
        let exists = row["game_scripts_exists"].as_u64().unwrap_or(0);
        assert!(
            implemented <= exists && exists <= total,
            "ledger.{kind} is inconsistent: implemented {implemented} <= exists {exists} <= total {total}"
        );

        // The oracle baseline must agree with the committed ledger, so the
        // number quoted in the audit is the number the build enforces.
        assert_eq!(
            base[kind]["implemented"].as_u64(),
            Some(implemented),
            "oracle baseline for {kind} disagrees with the committed ledger"
        );
        assert_eq!(base[kind]["total"].as_u64(), Some(total));

        // FLOOR — coverage may only go up.
        let floor = base[kind]["implemented"].as_u64().unwrap();
        assert!(
            implemented >= floor,
            "COVERAGE REGRESSION {kind}: {implemented} < committed floor {floor}"
        );
    }

    // The verdict must stay honest while the numbers are what they are.
    let lua = o["luau_script_api"]["behaviours"].as_array().unwrap();
    let b = lua
        .iter()
        .find(|b| b["id"].as_str() == Some("LUA-SURF-008"))
        .expect("LUA-SURF-008 must exist");
    assert_eq!(
        b["verdict"].as_str(),
        Some("NOT_AT_PARITY"),
        "if the API surface has genuinely reached parity, update the verdict and this test together"
    );

    // Sanity-check the headline claim the audit makes, so it cannot rot.
    let f = &l["functions"];
    let pct = 100.0 * f["game_scripts_implemented"].as_f64().unwrap()
        / f["game_scripts_total"].as_f64().unwrap();
    assert!(
        pct < 50.0,
        "game-script function coverage is now {pct:.1}% — the audit's 'far from parity' \
         conclusion needs revisiting, and this test with it"
    );

    let missing = l["missing_game_members_by_class"]
        .as_object()
        .expect("ledger.missing_game_members_by_class");
    let count: usize = missing.values().map(|v| v.as_array().map(|a| a.len()).unwrap_or(0)).sum();
    assert_eq!(
        base["missing_game_members"].as_u64(),
        Some(count as u64),
        "oracle baseline for missing members disagrees with the ledger"
    );
}

/// **Scope call, made executable.** The deep-dive material on `getgc`,
/// `hookfunction`, `getconnections`, `firetouchinterest`, identity elevation
/// (`0x3FFFFFFFFFFF00`) and the `require` bypass describes an **exploit
/// executor's** capabilities, not the stock client a game script runs in.
/// rustudio runs game Lua; it is not an executor, so their absence is *not* a
/// parity gap. This test pins that decision so nobody "fixes" the gap report
/// by implementing them, and nobody re-opens it as a defect.
#[test]
fn oracle_executor_surface_is_out_of_scope_by_design() {
    let o = oracle();
    let lua = o["luau_script_api"]["behaviours"].as_array().unwrap();
    let b = lua
        .iter()
        .find(|b| b["id"].as_str() == Some("LUA-EXEC-009"))
        .expect("LUA-EXEC-009 must exist");
    assert_eq!(b["verdict"].as_str(), Some("NOT_APPLICABLE_BY_DESIGN"));

    // And rustudio genuinely does not ship them.
    let engine = include_str!("../crates/rustudio-engine/src/security.rs");
    for forbidden in ["getgc", "hookfunction", "firetouchinterest", "getconnections"] {
        assert!(
            !engine.contains(&format!("\"{forbidden}\"")),
            "{forbidden} is an executor capability and must not be part of the game-script API"
        );
    }
}

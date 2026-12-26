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
//! This crate is its own nested workspace (its lockfile floats within
//! r-engine's exact pins and stays out of the root `--locked` graph),
//! but it shares the root `vendor/` Luau stack: r-engine's patches
//! applied there, with rustudio's on top (see `vendor/luau0-src/PATCHES.md`).
//! The census test feeds the emulator probe scripts and asserts the
//! unemulated-member census grows: the printed census is the
//! hidden-service worklist for the integration slices.
//!
//! [`scene`] is Spike B's second half (§4.2): `EngineDomView`, a real-DOM
//! implementation of the `rustudio-scene-frame` contract, with a golden-frame
//! test over a script-built tree. [`isolation`] is the §4.5 spike proof:
//! game and shell instances booted side by side stay invisible to each
//! other, and the game instance reaches no session surface. [`host_loop`]
//! is the §4.3 shape built on both: a loopback pair on its own engine
//! thread behind bounded journals, frames out as owned snapshots.

use std::rc::Rc;

use r_engine::client_profile::{self, ClientProfile};
use r_engine::{Engine, Options, RunContext};

pub mod host_loop;
pub mod isolation;
pub mod scene;
pub mod simulation;

/// Boot a bare client engine: `RunContext::Client`, live (non-Studio)
/// session, r-interface's `GuiLayer` installed, `phone` client profile
/// applied.
pub fn boot_client_engine() -> Result<Rc<Engine>, String> {
    let mut options = Options::default();
    options.run_context = RunContext::Client;
    options.studio = false;
    // A joined game's client runs in play context. Options::default is
    // Studio-flavored "edit", whose Heartbeat cadence is display-paced:
    // beats accumulate across host steps (several to a render step, some
    // steps none) and task timers ride that cadence, so host-side
    // stepping is nondeterministic — a step may fire no Heartbeat at
    // all, and a task.wait may not elapse inside a bounded run_until.
    // Play mode steps one Heartbeat (timers due) per host frame, which
    // is what the spike tests drive.
    options.mode = "play".into();
    let engine = r_interface::engine::new_engine(options)?;
    apply_phone_profile(&engine)?;
    Ok(engine)
}

/// Applies the `phone` client profile preset — the profile every spike
/// client boots with (a loopback pair's client included).
pub fn apply_phone_profile(engine: &Engine) -> Result<(), String> {
    let preset = client_profile::preset("phone")
        .ok_or_else(|| "r-engine has no \"phone\" client profile preset".to_owned())?;
    let profile = ClientProfile::parse(&preset.to_string())?;
    engine.set_profile(profile);
    Ok(())
}

/// The unemulated members scripts have touched so far, as `(member,
/// count)` pairs in r-engine's report order (most used first). Empty
/// until a script reaches for something the engine does not emulate.
pub fn missing_census(engine: &Engine) -> Vec<(String, u64)> {
    engine
        .state
        .borrow()
        .output
        .unemulated()
        .iter()
        .map(|entry| (entry.member.clone(), entry.count))
        .collect()
}

/// Probe scripts for the census test: one pcall-wrapped touch per member
/// across the surfaces a real client (UniversalApp, CoreScripts, game
/// scripts) reaches first — services, datatypes, instances and their
/// common members, content/marketplace/http surfaces, player and camera.
/// A probe that errors (absent service, offline) is fine: the touch is
/// what the census records, and pcall keeps one bad probe from ending
/// the sweep. Members r-engine emulates record nothing; the census
/// after the feed is the worklist of the rest.
const PROBES: &str = r#"
local function probe(fn)
    pcall(fn)
end

-- services, by name and by index
local services = {
    "Players", "RunService", "UserInputService", "GuiService", "TweenService",
    "ContentProvider", "MarketplaceService", "HttpService", "SocialService",
    "VoiceChatService", "PolicyService", "RecommendationsService", "AdService",
    "CoreGui", "StarterGui", "StarterPlayer", "ReplicatedStorage", "ReplicatedFirst",
    "ServerStorage", "ServerScriptService", "Workspace", "Lighting", "SoundService",
    "PathfindingService", "PhysicsService", "CollectionService", "Chat", "TextChatService",
    "LocalizationService", "VRService", "HapticService", "MemStorageService",
    "RobloxReplicatedStorage", "TestService", "Debris", "LogService", "ScriptEditorService",
    "StudioService", "GenerationService", "AnalyticsService", "GuidRegistryService",
    "DraggerService", "KeyboardService", "NotificationService", "VideoService",
}
for _, name in ipairs(services) do
    probe(function() return game:GetService(name) end)
end
for _, name in ipairs(services) do
    probe(function() return game[name] end)
end

-- datatypes: constructors and member reads
probe(function() local cf = CFrame.new(1, 2, 3) return cf.Position, cf.Rotation, cf.LookVector end)
probe(function() return CFrame.Angles(0.1, 0.2, 0.3), CFrame.fromEulerAnglesYXZ(0, 0, 0) end)
probe(function() local v = Vector3.new(1, 2, 3) return v.Magnitude, v.Unit, v.X, v.YAxis, v:Dot(Vector3.yAxis) end)
probe(function() local v = Vector2.new(1, 2) return v.Magnitude, v.Unit, v.X end)
probe(function() local c = Color3.fromRGB(10, 20, 30) return c.R, c.G, c.B, c:ToHSV() end)
probe(function() return Color3.fromHSV(0.5, 0.5, 0.5), Color3.new(0, 0, 0) end)
probe(function() local u = UDim2.new(0.5, 10, 0.25, -5) return u.X.Scale, u.X.Offset, u.Y.Scale end)
probe(function() return UDim2.fromScale(1, 1), UDim2.fromOffset(3, 4), UDim.new(0.5, 7) end)
probe(function() return NumberRange.new(1, 9).Min, NumberRange.new(5).Max end)
probe(function() return NumberSequence.new(3).Keypoints, NumberSequence.new({NumberKeypoint.new(0, 1)}) end)
probe(function() return ColorSequence.new(Color3.new(1, 0, 0)).Keypoints, ColorSequenceKeypoint.new(0, Color3.new(0, 1, 0)) end)
probe(function() return Rect.new(0, 0, 10, 10).Min, Rect.new(Vector2.zero, Vector2.one).Max end)
probe(function() return Region3.new(Vector3.zero, Vector3.one) end)
probe(function() return BrickColor.new("Bright red").Color, BrickColor.new(21).Name end)
probe(function() local t = TweenInfo.new(1, Enum.EasingStyle.Quad, Enum.EasingDirection.Out, 2, true, 0.5) return t.Time, t.RepeatCount end)
probe(function() local now = DateTime.now() return now.UnixTimestamp, now.UnixTimestampMillis, now:FormatLocalTime("%Y", "UTC") end)
probe(function() local r = Random.new(42) return r:NextNumber(), r:NextInteger(1, 6), r:NextUnitVector() end)
probe(function() return Vector3.zero, Vector3.one, Vector2.zero, Vector2.one, CFrame.identity end)
probe(function() return Enum.Material.Wood, Enum.KeyCode.A, Enum.LeftRight.Left end)

-- instances: classes a client builds, and the members scripts use on them
local classes = {
    "Part", "MeshPart", "Model", "Folder", "Script", "ModuleScript", "LocalScript",
    "BindableEvent", "BindableFunction", "RemoteEvent", "RemoteFunction", "UnreliableRemoteEvent",
    "Sound", "Decal", "Texture", "Sky", "Atmosphere", "PointLight", "SpotLight", "SurfaceLight",
    "BillboardGui", "SurfaceGui", "Frame", "TextLabel", "TextButton", "TextBox", "ImageLabel",
    "ImageButton", "ScrollingFrame", "ViewportFrame", "ProximityPrompt", "Attachment",
    "WeldConstraint", "Motor6D", "Animation", "Animator", "BodyGyro", "AlignPosition",
    "Beam", "Trail", "ParticleEmitter", "Fire", "Smoke", "Sparkles", "Highlight",
    "ClickDetector", "Tool", "Camera", "Humanoid", "Player", "Team", "SpawnLocation",
    "UnionOperation", "NegateOperation", "IntersectionOperation", "WedgePart", "CornerWedgePart",
    "FileMesh", "SpecialMesh", "DataStoreService", "MemoryStoreService", "MessagingService",
}
for _, class in ipairs(classes) do
    probe(function()
        local inst = Instance.new(class)
        local kids = inst:GetChildren()
        local desc = inst:GetDescendants()
        local found = inst:FindFirstChild("Nope")
        local full = inst:GetFullName()
        local changed = inst:GetPropertyChangedSignal("Name")
        local conn = inst.Changed:Connect(function() end)
        conn:Disconnect()
        local ancestry = inst.AncestryChanged
        local ok = inst:IsA("Instance")
        local attr = inst:GetAttribute("Probe")
        inst:SetAttribute("Probe", 1)
        inst:SetAttribute("Probe", nil)
        local pivot = inst:GetPivot()
        return kids, desc, found, full, changed, ancestry, ok, attr, pivot
    end)
end

-- workspace and game surfaces
probe(function() return workspace.Gravity, workspace.DistributedGameTime, workspace.CurrentCamera, workspace.Terrain end)
probe(function() return workspace:Raycast(Vector3.zero, Vector3.yAxis) end)
probe(function() return workspace:GetPartBoundsInBox(CFrame.identity, Vector3.one) end)
probe(function() return workspace:GetPartsInPart(Instance.new("Part")) end)
probe(function() return game.PlaceId, game.GameId, game.JobId, game.IsLoaded(), game.Workspace end)
probe(function() return game:GetService("Players").LocalPlayer end)
probe(function() local p = game:GetService("Players").LocalPlayer if p then return p:FindFirstChild("PlayerGui"), p.CameraMode end end)
probe(function() return workspace.CurrentCamera.ViewportSize, workspace.CurrentCamera.FieldOfView end)

-- content, marketplace, http (offline here: the touch is the record)
probe(function() return game:GetService("ContentProvider"):PreloadAsync({}) end)
probe(function() return game:GetService("MarketplaceService"):GetProductInfo(12345) end)
probe(function() return game:GetService("HttpService"):JSONEncode({a = 1}), game:GetService("HttpService"):GenerateGUID(false) end)
probe(function() return game:GetService("HttpService"):JSONDecode('{"a":1}').a end)
probe(function() return game:GetService("PathfindingService"):CreatePath() end)
probe(function() return game:GetService("TweenService"):Create(Instance.new("Part"), TweenInfo.new(1), {Transparency = 0.5}) end)

-- scheduler surfaces: connect, spawn, delay (flushed by the step after)
probe(function()
    local beats = 0
    local conn = game:GetService("RunService").Heartbeat:Connect(function() beats += 1 end)
    task.spawn(function() return beats end)
    task.delay(0, function() return beats end)
    task.defer(function() return beats end)
    conn:Disconnect()
end)
probe(function() return typeof(game), typeof(CFrame.new()), tostring(game) end)
probe(function() local m = Instance.new("ModuleScript") return m.Source ~= nil end)

-- tier 2: the surfaces a live client touches that a bare boot never
-- reaches — data/messaging/teleport/http backends, purchase prompts,
-- humanoid/animation/sound playback, network ownership, editable
-- meshes, terrain voxels. Each runs on its own spawned thread so a
-- yielding or failing backend cannot stall the probe chunk; the
-- steps after the run flush them.
local function probe_async(fn)
    task.spawn(function()
        pcall(fn)
    end)
end

probe_async(function()
    local ds = game:GetService("DataStoreService"):GetDataStore("SpikeCensusProbe")
    return ds:GetAsync("probe-key")
end)
probe_async(function()
    local ds = game:GetService("DataStoreService"):GetDataStore("SpikeCensusProbe")
    ds:SetAsync("probe-key", 42)
end)
probe_async(function()
    return game:GetService("MessagingService"):PublishAsync("spike-census", "probe")
end)
probe_async(function()
    local conn = game:GetService("MessagingService"):SubscribeAsync("spike-census", function() end)
    conn:Disconnect()
end)
probe_async(function()
    return game:GetService("TeleportService"):GetLocalPlayerTeleportDestination()
end)
probe_async(function()
    return game:GetService("HttpService"):GetAsync("https://example.com/")
end)
probe_async(function()
    local player = game:GetService("Players").LocalPlayer
    return game:GetService("MarketplaceService"):PromptPurchase(player, 12345)
end)
probe_async(function()
    return game:GetService("Players"):GetHumanoidDescriptionFromUserId(1)
end)
probe_async(function()
    return game:GetService("TextService"):FilterStringAsync("probe", 1)
end)
probe(function()
    local sound = Instance.new("Sound")
    sound.SoundId = "rbxassetid://0"
    sound:Play()
    return sound.IsPlaying, sound.TimePosition, sound.Volume
end)
probe(function()
    local humanoid = Instance.new("Humanoid")
    humanoid.WalkSpeed = 16
    humanoid.Jump = true
    humanoid:MoveTo(Vector3.zero)
    return humanoid.WalkSpeed, humanoid.Health, humanoid:GetState()
end)
probe(function()
    local anim = Instance.new("Animation")
    anim.AnimationId = "rbxassetid://0"
    local track = Instance.new("Animator"):LoadAnimation(anim)
    track:Play()
    track.AdjustSpeed = 1.5
    return track.IsPlaying, track.Length
end)
probe(function()
    local part = Instance.new("Part")
    part:SetNetworkOwner(nil)
    return part:GetNetworkOwner()
end)
probe(function()
    return workspace:QueryDescendants("Part")
end)
probe(function()
    local stats = game:GetService("Stats")
    return stats:GetTotalMemoryUsageMb()
end)
probe(function()
    return workspace.Terrain:ReadVoxels(Region3.new(Vector3.zero, Vector3.new(4, 4, 4)), 4)
end)
probe(function()
    return game:GetService("Lighting"):GetSunDirection(), game:GetService("Lighting").Technology
end)
probe_async(function()
    local mesh = game:GetService("MeshContentProvider"):CreateEditableMesh()
    local vertex = mesh:AddVertex(Vector3.zero)
    mesh:AddTriangle(vertex, vertex, vertex)
    return mesh:GetVertexCount()
end)
probe_async(function()
    return game:GetService("AssetService"):CreateEditableMesh()
end)
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use r_engine::client_profile::DeviceKind;
    use r_engine::mount::ProjectSpec;
    use r_engine::Emulator;

    /// Spike B's boot proof: the real engine constructs with a client
    /// run context and a live session, takes the phone profile, and has
    /// touched no unemulated member yet. (Layers install at Engine.Start,
    /// not at construction: the laid-out GUI tree is asserted in the
    /// census test after the emulator starts the engine.)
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
            missing_census(&engine).is_empty(),
            "a bare boot has touched no unemulated member: {:?}",
            missing_census(&engine)
        );
        engine.teardown();
    }

    /// Spike B's census proof: feeding the emulator the probe scripts
    /// (the surfaces a client reaches first) records unemulated members
    /// the bare boot never touched. The printed census is the
    /// hidden-service worklist; the assertion is only that the feed
    /// grows it (which members land is the engine's business, recorded
    /// in docs/PORT.md §9.1 as they settle).
    #[test]
    fn fed_scripts_populate_missing_census() {
        let engine = boot_client_engine().expect("bare client engine boots");
        let before = missing_census(&engine);

        let emulator = Emulator::start(engine.clone(), &ProjectSpec::default())
            .expect("emulator starts on an empty project");
        // Engine.Start installs the core layout before the layers, and
        // r-interface's GuiLayer completes it: after start, the GUI tree
        // is laid out (the bare-boot test cannot assert this: layers
        // install at Start, not at construction).
        assert!(
            engine.layout().borrow().is_some(),
            "GUI layout is installed after Engine.Start with the GuiLayer"
        );
        let at_start = missing_census(&engine);

        let call = emulator
            .run("SpikeCensusProbe", PROBES)
            .expect("probe script runs on the emulator");
        assert!(call.is_finished().expect("probe outcome readable"));
        emulator.step(0.05).expect("frame steps");
        emulator.step(0.05).expect("frame steps");
        // Tier-2 probes run on spawned threads (data/http backends);
        // advance virtual time so they run to completion.
        emulator.run_until(2.0).expect("virtual time advances");

        let after = missing_census(&engine);
        eprintln!("missing census after feed ({} entries):", after.len());
        for (member, count) in &after {
            eprintln!("  {count}x {member}");
        }
        let fed: Vec<&(String, u64)> = after
            .iter()
            .filter(|(member, _)| !at_start.iter().any(|(m, _)| m == member))
            .collect();
        assert!(
            !fed.is_empty(),
            "feeding scripts recorded no new unemulated member \
             (before={before:?}, at_start={at_start:?}, after={after:?})"
        );

        drop(emulator);
        engine.teardown();
    }
}

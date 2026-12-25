//! `RunContext`/`ClientProfile` bootstrap (D1, D2) and the rove→r-engine `Msg`
//! vocabulary for the replication bridge (§4.2).

use serde::{Deserialize, Serialize};

use super::InstanceId;

/// r-engine run context. `Client` is the only first-class context the hybrid
/// uses: a phone joining real Roblox servers (D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunContext {
    /// A client joining and playing a live game (the hybrid's only context).
    Client,
    /// A server simulation context.
    Server,
    /// The editor context.
    Edit,
    /// A loopback (single-process) context for tests.
    Loopback,
}

impl Default for RunContext {
    fn default() -> Self {
        // D1: RunContext::Client is the default and the only one the hybrid runs.
        RunContext::Client
    }
}

/// Presets `ClientProfile::set_profile` accepts. `phone` is the one the hybrid
/// selects from rove auth (D1: "the only source of what scripts read about who
/// plays").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientProfilePreset {
    /// A phone client (rove's `phone` preset).
    Phone,
    /// A desktop client.
    Desktop,
    /// A console client.
    Console,
    /// A tablet client.
    Tablet,
}

impl ClientProfilePreset {
    /// Parses a preset name (case-insensitive). Returns `None` for unknown names.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "phone" => Some(Self::Phone),
            "desktop" => Some(Self::Desktop),
            "console" => Some(Self::Console),
            "tablet" => Some(Self::Tablet),
            _ => None,
        }
    }
}

/// The client profile populated from rove auth (D1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientProfile {
    /// The device preset selected from rove auth.
    pub preset: ClientProfilePreset,
    /// The account id scripts may read. Never the session secret — see
    /// [`super::security`].
    pub account_id: Option<u64>,
    /// The player's locale (scripts may read it).
    pub locale: String,
}

impl ClientProfile {
    /// Creates an empty profile for `preset`.
    pub fn new(preset: ClientProfilePreset) -> Self {
        Self {
            preset,
            account_id: None,
            locale: String::new(),
        }
    }

    /// Sets the preset — the only source of what scripts read about the player
    /// (D1, `client_profile.rs`).
    pub fn set_profile(&mut self, preset: ClientProfilePreset) -> &mut Self {
        self.preset = preset;
        self
    }
}

/// Owned, plain-data stand-in for a Roblox value crossing the bridge. The real
/// r-engine `Value` is `!Send`; the bridge only ever carries this serialized
/// form (§4.3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OwnedValue {
    /// The nil value.
    Nil,
    /// A boolean.
    Bool(bool),
    /// A float (Luau numbers are doubles).
    Float(f64),
    /// An integer.
    Int(i64),
    /// A UTF-8 string.
    String(String),
    /// A CFrame as 12 `f32` (3×4 row-major), the wire quantization r-engine uses.
    CFrame([f32; 12]),
    /// A 2D vector as `[x, y]`.
    Vector2([f32; 2]),
    /// A 3D vector as `[x, y, z]`.
    Vector3([f32; 3]),
    /// An RGB colour as `[r, g, b]` in 0–1.
    Color3([f32; 3]),
    /// A reference to another instance, already bound in the bridge id map.
    Instance(InstanceId),
    /// A BrickColor by its palette number.
    BrickColor(u16),
    /// A colour as 0-255 channels.
    Color3uint8([u8; 3]),
    /// Raw bytes (a BinaryString on the wire).
    Bytes(Vec<u8>),
    /// A UDim (scale + pixel offset).
    Udim {
        /// The scale component.
        scale: f32,
        /// The offset component, in pixels.
        offset: i32,
    },
    /// A UDim2 (one UDim per axis).
    Udim2 {
        /// X scale.
        x_scale: f32,
        /// X offset, in pixels.
        x_offset: i32,
        /// Y scale.
        y_scale: f32,
        /// Y offset, in pixels.
        y_offset: i32,
    },
    /// An axis-aligned rectangle.
    Rect {
        /// Minimum X.
        min_x: f32,
        /// Minimum Y.
        min_y: f32,
        /// Maximum X.
        max_x: f32,
        /// Maximum Y.
        max_y: f32,
    },
    /// A ray (origin + direction).
    Ray {
        /// The origin.
        origin: [f32; 3],
        /// The direction.
        direction: [f32; 3],
    },
    /// Roblox Axes flags (X=1, Y=2, Z=4).
    Axes(u8),
    /// A numeric range.
    NumberRange {
        /// The lower bound.
        min: f32,
        /// The upper bound.
        max: f32,
    },
    /// A number sequence: (time, value, easing-raw) keypoints, as the
    /// wire reads them (the easing component is carried raw; the typed
    /// path owns its enum meaning).
    NumberSequence(Vec<(f32, f32, f32)>),
    /// A colour sequence: (time, [r, g, b]) keypoints.
    ColorSequence(Vec<(f32, [f32; 3])>),
    /// Selected faces as a bitfield byte (Right/Top/Back/Left/Bottom/
    /// Front bits, as the wire's numeric `$faces` form carries them).
    Faces(u8),
    /// An enum item by numeric value (its type/name are the typed
    /// path's; the untyped subset carries the number only).
    Enum(u32),
}

/// A replication message on the rove→r-engine bridge (D2, §4.2).
///
/// Mirrors r-engine's `Msg` vocabulary. Every payload is owned, plain data so a
/// `Msg` can be constructed only on the engine thread (§4.3) and serialized
/// across the journal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Msg {
    /// Instance tree insert.
    Tree {
        /// The parent instance.
        parent: InstanceId,
        /// The new child instance.
        child: InstanceId,
        /// The child's name.
        name: String,
    },
    /// Reparent an instance.
    Parent {
        /// The instance being reparented.
        instance: InstanceId,
        /// The new parent.
        new_parent: InstanceId,
    },
    /// Property set. `quiet` suppresses script-visible change signals (the
    /// physics write-back uses `quiet: true`, §4.1).
    Prop {
        /// The target instance.
        instance: InstanceId,
        /// The property name.
        name: String,
        /// The new value.
        value: OwnedValue,
        /// When true, no script-visible `Changed` signal fires.
        quiet: bool,
    },
    /// Attribute set.
    Attr {
        /// The target instance.
        instance: InstanceId,
        /// The attribute key.
        key: String,
        /// The attribute value.
        value: OwnedValue,
    },
    /// Add or remove a collection tag.
    Tag {
        /// The target instance.
        instance: InstanceId,
        /// The tag name.
        tag: String,
    },
    /// Destroy an instance.
    Destroy {
        /// The instance to destroy.
        instance: InstanceId,
    },
    /// A replicated event fired to scripts.
    Event {
        /// The firing instance.
        instance: InstanceId,
        /// The event name.
        name: String,
        /// The event arguments.
        args: Vec<OwnedValue>,
    },
    /// A remote invocation.
    Invoke {
        /// The target instance.
        instance: InstanceId,
        /// The remote name.
        name: String,
        /// The call arguments.
        args: Vec<OwnedValue>,
        /// The call id correlating this invocation with its `Return`
        /// (the outbound encoder keys pending calls by it).
        call_id: u64,
    },
    /// A remote return.
    Return {
        /// The call id this return answers.
        call_id: u64,
        /// Whether the answered call succeeded. A failed call's
        /// `value` is its error payload (if any); the outbound
        /// encoder sends it as the reply's error text, not a value.
        ok: bool,
        /// The returned value (the error payload when `ok` is false).
        value: OwnedValue,
        /// The failure message for a failed call, when the VM gave one.
        error: Option<String>,
    },
    /// Terrain voxel block.
    Terrain {
        /// The encoded region bytes.
        region: Vec<u8>,
    },
    /// Physics ownership pose (§4.1, the network half of the write-back).
    Physics {
        /// The instance whose pose changed.
        instance: InstanceId,
        /// The CFrame as 12 `f32` (3×4 row-major).
        cframe: [f32; 12],
        /// Linear + angular velocity as 6 `f32`.
        velocity: [f32; 6],
    },
    /// Replication tracking id mapping (internal ↔ network id).
    Track {
        /// The internal id.
        internal: u64,
        /// The network id.
        network: u64,
    },
    /// Tool grip update.
    Tool {
        /// The tool instance.
        instance: InstanceId,
        /// The grip mode.
        grip: u8,
    },
}

/// Builds the `RunContext::Client` + `ClientProfile(phone)` bootstrap the hybrid
/// uses at engine start (D1).
pub fn bootstrap_client(preset: ClientProfilePreset) -> (RunContext, ClientProfile) {
    (RunContext::Client, ClientProfile::new(preset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_is_the_only_default_context() {
        assert_eq!(RunContext::default(), RunContext::Client);
    }

    #[test]
    fn phone_preset_parses_case_insensitively() {
        assert_eq!(
            ClientProfilePreset::from_name("PHONE"),
            Some(ClientProfilePreset::Phone)
        );
        assert_eq!(
            ClientProfilePreset::from_name("tablet"),
            Some(ClientProfilePreset::Tablet)
        );
        assert_eq!(ClientProfilePreset::from_name("nope"), None);
    }

    #[test]
    fn bootstrap_selects_client_context() {
        let (ctx, profile) = bootstrap_client(ClientProfilePreset::Phone);
        assert_eq!(ctx, RunContext::Client);
        assert_eq!(profile.preset, ClientProfilePreset::Phone);
    }

    #[test]
    fn msg_is_owned_plain_data() {
        let m = Msg::Prop {
            instance: InstanceId(7),
            name: "CFrame".into(),
            value: OwnedValue::CFrame([0.0; 12]),
            quiet: true,
        };
        let json = serde_json::to_string(&m).expect("Msg serializes as owned data");
        let back: Msg = serde_json::from_str(&json).expect("Msg deserializes");
        assert_eq!(m, back);
    }
}

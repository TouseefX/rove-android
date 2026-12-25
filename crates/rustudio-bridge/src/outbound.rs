//! Outbound encoding: `Msg` → rove-bound records (design §3 step 6, §7
//! step 4's outbound half).
//!
//! After each engine frame the host drains the bridge's outgoing queue
//! (remotes, `Msg::Physics`, `Msg::Tool`) and hands the records to the rove
//! session. This module is that drain's encoder: an [`OutboundEncoder`]
//! turns owned-data [`Msg`]s into plain records whose fields mirror, one
//! for one, the session boundary's existing types
//! (`rove_client_core::rpc::{ServerEvent, ServerCall, ClientReply}`, reached
//! today through `rustudio_join::live_world::LiveWorld::queue_*`) — the
//! wiring adapter converts field-for-field when this path goes live.
//!
//! Value tags mirror `src/live_remote.rs`'s `outbound_value` exactly for
//! the kinds it encodes (`$ref`, `$brickcolor`, `$cframe` object form,
//! `$udim`/`$udim2`, `$ray`, `$vector2`/`$vector3`, `$color3`,
//! `$bytes_hex`); a value with no wire encoding here fails the whole
//! message, never silently changes argument positions — the same rule the
//! live flush keeps. Instance references to instances the map does not
//! know marshal as `{"$ref": null}`, as Roblox marshals client-only
//! instances, rather than failing the call.
//!
//! Physics poses have no queue on the session boundary today (the session
//! worker reads the live Document/publish path directly), so
//! [`OutboundRecord::PhysicsPose`] carries the wire-ready plain data for
//! that publisher to consume when the hybrid replaces it (PORT.md §9).

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{json, Value as J};

use rustudio_engine::rstack::{InstanceId, Msg, OwnedValue};

use crate::Ids;

/// One encoded outbound record, field-for-field the session boundary's
/// record (see module docs).
#[derive(Debug, Clone, PartialEq)]
pub enum OutboundRecord {
    /// A RemoteEvent/UnreliableRemoteEvent fire ([`Msg::Event`]). Whether
    /// the fire is unreliable is decided by the receiver's class at the
    /// handover adapter, as today; `name` rides along for that decision
    /// and for diagnostics.
    RemoteEvent {
        /// The receiver's rove id.
        node: String,
        /// The event name as carried by the `Msg`.
        name: String,
        /// The encoded arguments.
        arguments: Vec<J>,
    },
    /// A RemoteFunction invocation ([`Msg::Invoke`]).
    ServerCall {
        /// The receiver's rove id.
        node: String,
        /// The correlation id (the `Msg`'s `call_id`).
        request_id: u64,
        /// The remote name as carried by the `Msg`.
        name: String,
        /// The encoded arguments.
        arguments: Vec<J>,
    },
    /// A RemoteFunction client reply ([`Msg::Return`]). A failed call
    /// (`ok: false`) carries no values and the error text instead.
    ClientReply {
        /// The invoked node's rove id (remembered from its `Invoke`).
        node: String,
        /// The correlation id, narrowed to the boundary's `i32`.
        request_id: i32,
        /// Whether the call succeeded.
        ok: bool,
        /// The encoded return values (one for a `Return`).
        values: Vec<J>,
        /// The error text for a failed call (`None` while `ok` is true).
        error: Option<String>,
    },
    /// An ownership physics pose ([`Msg::Physics`]): wire-ready `{"$cframe":
    /// …}` JSON plus the 6-float velocity (linear, then angular).
    PhysicsPose {
        /// The moving instance's rove id.
        node: String,
        /// The CFrame in rove's wire JSON object form.
        cframe: J,
        /// Linear + angular velocity as 6 `f32`.
        velocity: [f32; 6],
    },
    /// A tool grip update ([`Msg::Tool`]). The handover adapter maps
    /// `grip` to today's tool-signal/equip calls.
    Tool {
        /// The tool instance's rove id.
        node: String,
        /// The grip mode byte.
        grip: u8,
    },
}

/// Why a `Msg` could not be encoded. The batch encoder counts each variant;
/// one bad message never stalls the drain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodeError {
    /// The `Msg` names an instance the id map does not have.
    UnknownInstance(InstanceId),
    /// A `Return` answers a call id no pending `Invoke` recorded.
    UnknownCall(u64),
    /// A call id does not fit the boundary reply's `i32` request id.
    CallIdOverflow(u64),
    /// A value has no wire encoding here (detail names it).
    UnsupportedValue(String),
    /// This `Msg` variant never travels outbound (detail names it).
    UnsupportedMsg(&'static str),
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodeError::UnknownInstance(id) => write!(f, "unknown instance {id:?}"),
            EncodeError::UnknownCall(call_id) => {
                write!(f, "return for unknown call {call_id}")
            }
            EncodeError::CallIdOverflow(call_id) => {
                write!(f, "call id {call_id} overflows the reply request id")
            }
            EncodeError::UnsupportedValue(detail) => {
                write!(f, "unsupported value: {detail}")
            }
            EncodeError::UnsupportedMsg(kind) => {
                write!(f, "Msg::{kind} does not travel outbound")
            }
        }
    }
}

impl std::error::Error for EncodeError {}

fn unsupported(detail: &str) -> EncodeError {
    EncodeError::UnsupportedValue(detail.to_owned())
}

/// What a batch of encodings did and dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EncodeStats {
    /// Records encoded.
    pub encoded: usize,
    /// RemoteEvent fires encoded.
    pub remote_events: usize,
    /// RemoteFunction invocations encoded.
    pub server_calls: usize,
    /// Client replies encoded.
    pub client_replies: usize,
    /// Physics poses encoded.
    pub physics_poses: usize,
    /// Tool records encoded.
    pub tool_records: usize,
    /// Messages naming an unbound instance.
    pub dropped_unknown_instance: usize,
    /// Returns answering no pending call.
    pub dropped_unknown_call: usize,
    /// Call ids that overflowed the reply's `i32`.
    pub dropped_overflow: usize,
    /// Messages refused over a value with no wire encoding.
    pub dropped_unsupported_value: usize,
    /// Messages whose variant never travels outbound.
    pub dropped_unsupported_msg: usize,
}

/// The outbound drain's encoder. Stateful in exactly one way: it remembers
/// which node each pending `Invoke` call id was sent to, so a `Return`
/// (which carries no instance) can be answered to the right node — the
/// same correlation the live flush keeps in its active-invoke set.
#[derive(Debug, Clone, Default)]
pub struct OutboundEncoder {
    calls: BTreeMap<u64, String>,
}

impl OutboundEncoder {
    /// Creates an encoder with no pending calls.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many invocations are still awaiting their `Return`.
    pub fn pending_calls(&self) -> usize {
        self.calls.len()
    }

    /// Forgets a pending call (the flush's failed-invoke cleanup: a call
    /// that could not be queued will never be answered). Returns whether
    /// the call was pending.
    pub fn forget_call(&mut self, call_id: u64) -> bool {
        self.calls.remove(&call_id).is_some()
    }

    /// Encodes one `Msg` against the current id map.
    ///
    /// # Errors
    ///
    /// See [`EncodeError`]: unknown instance/call, overflowing call id, a
    /// value with no wire encoding, or a `Msg` variant that never travels
    /// outbound.
    pub fn encode(&mut self, msg: &Msg, ids: &Ids) -> Result<OutboundRecord, EncodeError> {
        match msg {
            Msg::Event {
                instance,
                name,
                args,
            } => Ok(OutboundRecord::RemoteEvent {
                node: node_of(ids, *instance)?,
                name: name.clone(),
                arguments: encode_args(args, ids)?,
            }),
            Msg::Invoke {
                instance,
                name,
                args,
                call_id,
            } => {
                let node = node_of(ids, *instance)?;
                let arguments = encode_args(args, ids)?;
                self.calls.insert(*call_id, node.clone());
                Ok(OutboundRecord::ServerCall {
                    node,
                    request_id: *call_id,
                    name: name.clone(),
                    arguments,
                })
            }
            Msg::Return {
                call_id,
                ok,
                value,
                error,
            } => {
                let node = match self.calls.get(call_id) {
                    Some(node) => node.clone(),
                    None => return Err(EncodeError::UnknownCall(*call_id)),
                };
                let request_id = i32::try_from(*call_id)
                    .map_err(|_| EncodeError::CallIdOverflow(*call_id))?;
                self.calls.remove(call_id);
                if *ok {
                    Ok(OutboundRecord::ClientReply {
                        node,
                        request_id,
                        ok: true,
                        values: vec![owned_to_wire_json(value, ids)?],
                        error: None,
                    })
                } else {
                    // A failed call carries the error text, no values;
                    // the payload value is not wire-encoded (it may not
                    // even be encodable, and the text is what the server
                    // surfaces).
                    Ok(OutboundRecord::ClientReply {
                        node,
                        request_id,
                        ok: false,
                        values: Vec::new(),
                        error: Some(
                            error
                                .clone()
                                .unwrap_or_else(|| "remote function errored".to_owned()),
                        ),
                    })
                }
            }
            Msg::Physics {
                instance,
                cframe,
                velocity,
            } => Ok(OutboundRecord::PhysicsPose {
                node: node_of(ids, *instance)?,
                cframe: cframe_wire(cframe)?,
                velocity: *velocity,
            }),
            Msg::Tool { instance, grip } => Ok(OutboundRecord::Tool {
                node: node_of(ids, *instance)?,
                grip: *grip,
            }),
            Msg::Tree { .. } => Err(EncodeError::UnsupportedMsg("Tree")),
            Msg::Parent { .. } => Err(EncodeError::UnsupportedMsg("Parent")),
            Msg::Prop { .. } => Err(EncodeError::UnsupportedMsg("Prop")),
            Msg::Attr { .. } => Err(EncodeError::UnsupportedMsg("Attr")),
            Msg::Tag { .. } => Err(EncodeError::UnsupportedMsg("Tag")),
            Msg::Destroy { .. } => Err(EncodeError::UnsupportedMsg("Destroy")),
            Msg::Terrain { .. } => Err(EncodeError::UnsupportedMsg("Terrain")),
            Msg::Track { .. } => Err(EncodeError::UnsupportedMsg("Track")),
        }
    }

    /// Encodes a drained batch. Failures are counted by kind and skipped —
    /// one refused message must not stall the outbound journal (the caller
    /// fails its pending invokes from the stats/call ids it tracks, as the
    /// live flush does).
    pub fn encode_batch(
        &mut self,
        msgs: &[Msg],
        ids: &Ids,
    ) -> (Vec<OutboundRecord>, EncodeStats) {
        let mut stats = EncodeStats::default();
        let mut records = Vec::with_capacity(msgs.len());
        for msg in msgs {
            match self.encode(msg, ids) {
                Ok(record) => {
                    stats.encoded += 1;
                    match &record {
                        OutboundRecord::RemoteEvent { .. } => stats.remote_events += 1,
                        OutboundRecord::ServerCall { .. } => stats.server_calls += 1,
                        OutboundRecord::ClientReply { .. } => stats.client_replies += 1,
                        OutboundRecord::PhysicsPose { .. } => stats.physics_poses += 1,
                        OutboundRecord::Tool { .. } => stats.tool_records += 1,
                    }
                    records.push(record);
                }
                Err(EncodeError::UnknownInstance(_)) => {
                    stats.dropped_unknown_instance += 1;
                }
                Err(EncodeError::UnknownCall(_)) => stats.dropped_unknown_call += 1,
                Err(EncodeError::CallIdOverflow(_)) => stats.dropped_overflow += 1,
                Err(EncodeError::UnsupportedValue(_)) => {
                    stats.dropped_unsupported_value += 1;
                }
                Err(EncodeError::UnsupportedMsg(_)) => {
                    stats.dropped_unsupported_msg += 1;
                }
            }
        }
        (records, stats)
    }
}

fn node_of(ids: &Ids, instance: InstanceId) -> Result<String, EncodeError> {
    ids.id_of(instance)
        .map(str::to_owned)
        .ok_or(EncodeError::UnknownInstance(instance))
}

fn encode_args(args: &[OwnedValue], ids: &Ids) -> Result<Vec<J>, EncodeError> {
    // A value with no wire encoding fails the whole message: silently
    // dropping one argument would change every later position (the live
    // flush's rule, kept).
    args.iter().map(|a| owned_to_wire_json(a, ids)).collect()
}

/// Encodes a 3×4 row-major CFrame (12 `f32`) as rove's wire object:
/// `{"$cframe": {"position": [x, y, z], "rotation": [9 row-major]}}` —
/// the shape `outbound_value`/`cframe_to_wire_json` already emit.
fn cframe_wire(m: &[f32; 12]) -> Result<J, EncodeError> {
    if !m.iter().all(|n| n.is_finite()) {
        return Err(unsupported("non-finite CFrame"));
    }
    Ok(json!({
        "$cframe": {
            "position": [m[3], m[7], m[11]],
            "rotation": [m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]],
        }
    }))
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn finite3(v: &[f32; 3], what: &str) -> Result<J, EncodeError> {
    if !v.iter().all(|n| n.is_finite()) {
        return Err(unsupported(what));
    }
    Ok(json!([v[0], v[1], v[2]]))
}

/// Converts one owned value to its wire JSON, mirroring the live flush's
/// `outbound_value` tags. `Rect`/`Axes`/`NumberRange` have no encoding
/// there today and are refused here too.
pub fn owned_to_wire_json(value: &OwnedValue, ids: &Ids) -> Result<J, EncodeError> {
    Ok(match value {
        OwnedValue::Nil => J::Null,
        OwnedValue::Bool(b) => json!(*b),
        OwnedValue::Float(n) => {
            if n.is_finite() {
                json!(*n)
            } else {
                return Err(unsupported("non-finite Float"));
            }
        }
        OwnedValue::Int(n) => json!(*n),
        OwnedValue::String(s) => json!(s),
        OwnedValue::Bytes(bytes) => json!({ "$bytes_hex": hex_encode(bytes) }),
        // Client-only instances marshal as nil, never as an error.
        OwnedValue::Instance(id) => {
            json!({ "$ref": ids.id_of(*id).map(str::to_owned) })
        }
        OwnedValue::CFrame(m) => cframe_wire(m)?,
        OwnedValue::Vector2(v) => {
            if !v.iter().all(|n| n.is_finite()) {
                return Err(unsupported("non-finite Vector2"));
            }
            json!({ "$vector2": [v[0], v[1]] })
        }
        OwnedValue::Vector3(v) => json!({ "$vector3": finite3(v, "non-finite Vector3")? }),
        OwnedValue::Color3(v) => json!({ "$color3": finite3(v, "non-finite Color3")? }),
        OwnedValue::Color3uint8(v) => json!({ "$color3uint8": [v[0], v[1], v[2]] }),
        OwnedValue::BrickColor(n) => json!({ "$brickcolor": *n }),
        OwnedValue::Udim { scale, offset } => {
            if !scale.is_finite() {
                return Err(unsupported("non-finite UDim scale"));
            }
            json!({ "$udim": [*scale, *offset] })
        }
        OwnedValue::Udim2 {
            x_scale,
            x_offset,
            y_scale,
            y_offset,
        } => {
            if !x_scale.is_finite() || !y_scale.is_finite() {
                return Err(unsupported("non-finite UDim2 scale"));
            }
            json!({ "$udim2": [
                { "$udim": [*x_scale, *x_offset] },
                { "$udim": [*y_scale, *y_offset] },
            ]})
        }
        OwnedValue::Ray { origin, direction } => json!({
            "$ray": [
                { "$vector3": finite3(origin, "non-finite Ray origin")? },
                { "$vector3": finite3(direction, "non-finite Ray direction")? },
            ]
        }),
        OwnedValue::NumberSequence(points) => {
            let mut encoded = Vec::with_capacity(points.len());
            for (time, value, easing) in points {
                if !time.is_finite() || !value.is_finite() || !easing.is_finite() {
                    return Err(unsupported("non-finite number keypoint"));
                }
                encoded.push(json!({ "$number_keypoint": [*time, *value, *easing] }));
            }
            json!({ "$number_sequence": encoded })
        }
        OwnedValue::ColorSequence(points) => {
            let mut encoded = Vec::with_capacity(points.len());
            for (time, rgb) in points {
                if !time.is_finite() || !rgb.iter().all(|n| n.is_finite()) {
                    return Err(unsupported("non-finite color keypoint"));
                }
                encoded.push(json!({
                    "$color_keypoint": [*time, { "$color3": [rgb[0], rgb[1], rgb[2]] }]
                }));
            }
            json!({ "$color_sequence": encoded })
        }
        OwnedValue::Faces(bits) => json!({ "$faces": *bits }),
        OwnedValue::Enum(n) => json!({ "$enum": *n }),
        OwnedValue::Rect { .. } => return Err(unsupported("Rect has no wire encoding yet")),
        OwnedValue::Axes(_) => return Err(unsupported("Axes has no wire encoding yet")),
        OwnedValue::NumberRange { .. } => {
            return Err(unsupported("NumberRange has no wire encoding yet"));
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ROOT_ID;
    use serde_json::json;

    fn setup() -> (Ids, InstanceId) {
        let mut ids = Ids::new();
        let part = ids.bind("3:12", ROOT_ID).0;
        (ids, part)
    }

    #[test]
    fn wire_tags_mirror_the_live_flush() {
        let (ids, part) = setup();
        let wire = |v: &OwnedValue| owned_to_wire_json(v, &ids);
        assert_eq!(wire(&OwnedValue::Nil), Ok(J::Null));
        assert_eq!(wire(&OwnedValue::Bool(true)), Ok(json!(true)));
        assert_eq!(wire(&OwnedValue::Float(2.5)), Ok(json!(2.5)));
        assert_eq!(wire(&OwnedValue::Int(-3)), Ok(json!(-3)));
        assert_eq!(
            wire(&OwnedValue::String("hi".to_owned())),
            Ok(json!("hi"))
        );
        assert_eq!(
            wire(&OwnedValue::BrickColor(21)),
            Ok(json!({"$brickcolor": 21}))
        );
        assert_eq!(
            wire(&OwnedValue::Bytes(vec![0xDE, 0xAD])),
            Ok(json!({"$bytes_hex": "dead"}))
        );
        assert_eq!(
            wire(&OwnedValue::Vector3([1.0, 2.0, 3.0])),
            Ok(json!({"$vector3": [1.0, 2.0, 3.0]}))
        );
        assert_eq!(
            wire(&OwnedValue::Instance(part)),
            Ok(json!({"$ref": "3:12"}))
        );
        assert_eq!(
            wire(&OwnedValue::Instance(InstanceId(999))),
            Ok(json!({"$ref": null}))
        );
        assert_eq!(wire(&OwnedValue::Instance(ROOT_ID)), Ok(json!({"$ref": null})));
        assert_eq!(
            wire(&OwnedValue::Udim2 {
                x_scale: 1.0,
                x_offset: 2,
                y_scale: 0.0,
                y_offset: 3,
            }),
            Ok(json!({"$udim2": [{"$udim": [1.0, 2]}, {"$udim": [0.0, 3]}]}))
        );
        assert!(wire(&OwnedValue::Float(f64::NAN)).is_err());
        assert!(wire(&OwnedValue::Vector3([f32::INFINITY, 0.0, 0.0])).is_err());
        assert!(wire(&OwnedValue::Rect {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 1.0,
            max_y: 1.0,
        })
        .is_err());
    }

    #[test]
    fn cframe_wire_extracts_position_and_row_major_rotation() {
        let (ids, _part) = setup();
        let m = [
            1.0f32, 0.0, 0.0, 10.0, //
            0.0, 1.0, 0.0, 20.0, //
            0.0, 0.0, 1.0, 30.0,
        ];
        assert_eq!(
            owned_to_wire_json(&OwnedValue::CFrame(m), &ids),
            Ok(json!({
                "$cframe": {
                    "position": [10.0, 20.0, 30.0],
                    "rotation": [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                }
            }))
        );
        let mut bad = m;
        bad[0] = f32::NAN;
        assert!(owned_to_wire_json(&OwnedValue::CFrame(bad), &ids).is_err());
    }

    #[test]
    fn event_invoke_return_round_trip_through_pending_calls() {
        let (ids, part) = setup();
        let mut enc = OutboundEncoder::new();
        let event = Msg::Event {
            instance: part,
            name: "OnClientEvent".to_owned(),
            args: vec![OwnedValue::String("go".to_owned()), OwnedValue::Float(1.5)],
        };
        assert_eq!(
            enc.encode(&event, &ids),
            Ok(OutboundRecord::RemoteEvent {
                node: "3:12".to_owned(),
                name: "OnClientEvent".to_owned(),
                arguments: vec![json!("go"), json!(1.5)],
            })
        );
        let invoke = Msg::Invoke {
            instance: part,
            name: "OnClientInvoke".to_owned(),
            args: vec![OwnedValue::Int(7)],
            call_id: 42,
        };
        assert_eq!(
            enc.encode(&invoke, &ids),
            Ok(OutboundRecord::ServerCall {
                node: "3:12".to_owned(),
                request_id: 42,
                name: "OnClientInvoke".to_owned(),
                arguments: vec![json!(7)],
            })
        );
        assert_eq!(enc.pending_calls(), 1);
        let ret = Msg::Return {
            call_id: 42,
            ok: true,
            value: OwnedValue::String("done".to_owned()),
            error: None,
        };
        assert_eq!(
            enc.encode(&ret, &ids),
            Ok(OutboundRecord::ClientReply {
                node: "3:12".to_owned(),
                request_id: 42,
                ok: true,
                values: vec![json!("done")],
                error: None,
            })
        );
        assert_eq!(enc.pending_calls(), 0);
        // The same return again answers no pending call.
        assert_eq!(
            enc.encode(&ret, &ids),
            Err(EncodeError::UnknownCall(42))
        );
    }

    #[test]
    fn one_bad_argument_refuses_the_whole_message() {
        let (ids, part) = setup();
        let mut enc = OutboundEncoder::new();
        let event = Msg::Event {
            instance: part,
            name: "OnClientEvent".to_owned(),
            args: vec![
                OwnedValue::String("fine".to_owned()),
                OwnedValue::Float(f64::INFINITY),
            ],
        };
        assert!(matches!(
            enc.encode(&event, &ids),
            Err(EncodeError::UnsupportedValue(_))
        ));
    }

    #[test]
    fn physics_and_tool_encode_with_their_nodes() {
        let (ids, part) = setup();
        let mut enc = OutboundEncoder::new();
        let pose = Msg::Physics {
            instance: part,
            cframe: [
                1.0, 0.0, 0.0, 1.0, //
                0.0, 1.0, 0.0, 2.0, //
                0.0, 0.0, 1.0, 3.0,
            ],
            velocity: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
        };
        assert_eq!(
            enc.encode(&pose, &ids),
            Ok(OutboundRecord::PhysicsPose {
                node: "3:12".to_owned(),
                cframe: json!({
                    "$cframe": {
                        "position": [1.0, 2.0, 3.0],
                        "rotation": [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    }
                }),
                velocity: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0],
            })
        );
        let tool = Msg::Tool {
            instance: part,
            grip: 2,
        };
        assert_eq!(
            enc.encode(&tool, &ids),
            Ok(OutboundRecord::Tool {
                node: "3:12".to_owned(),
                grip: 2,
            })
        );
        let ghost = Msg::Tool {
            instance: InstanceId(999),
            grip: 0,
        };
        assert_eq!(
            enc.encode(&ghost, &ids),
            Err(EncodeError::UnknownInstance(InstanceId(999)))
        );
    }

    #[test]
    fn batch_counts_each_drop_kind_and_continues() {
        let (ids, part) = setup();
        let mut enc = OutboundEncoder::new();
        let msgs = vec![
            Msg::Tree {
                parent: ROOT_ID,
                child: part,
                name: "Part".to_owned(),
            },
            Msg::Tool {
                instance: part,
                grip: 1,
            },
            Msg::Return {
                call_id: 9,
                ok: true,
                value: OwnedValue::Nil,
                error: None,
            },
            Msg::Event {
                instance: part,
                name: "OnClientEvent".to_owned(),
                args: vec![OwnedValue::Rect {
                    min_x: 0.0,
                    min_y: 0.0,
                    max_x: 1.0,
                    max_y: 1.0,
                }],
            },
            Msg::Event {
                instance: part,
                name: "OnClientEvent".to_owned(),
                args: vec![OwnedValue::Bool(true)],
            },
        ];
        let (records, stats) = enc.encode_batch(&msgs, &ids);
        assert_eq!(records.len(), 2);
        assert_eq!(stats.encoded, 2);
        assert_eq!(stats.tool_records, 1);
        assert_eq!(stats.remote_events, 1);
        assert_eq!(stats.dropped_unsupported_msg, 1);
        assert_eq!(stats.dropped_unknown_call, 1);
        assert_eq!(stats.dropped_unsupported_value, 1);
    }

    #[test]
    fn failed_return_carries_error_text_and_no_values() {
        let mut ids = Ids::new();
        let part = ids.bind("3:12", ROOT_ID).0;
        let mut enc = OutboundEncoder::new();
        let invoke = Msg::Invoke {
            instance: part,
            name: "OnClientInvoke".to_owned(),
            args: vec![],
            call_id: 7,
        };
        enc.encode(&invoke, &ids).expect("invoke encodes");
        let failed = Msg::Return {
            call_id: 7,
            ok: false,
            value: OwnedValue::String("boom".to_owned()),
            error: Some("handler blew up".to_owned()),
        };
        assert_eq!(
            enc.encode(&failed, &ids),
            Ok(OutboundRecord::ClientReply {
                node: "3:12".to_owned(),
                request_id: 7,
                ok: false,
                values: vec![],
                error: Some("handler blew up".to_owned()),
            })
        );
        assert_eq!(enc.pending_calls(), 0, "failed return still answers the call");
        // No VM-supplied text: a generic message, still no values.
        let invoke = Msg::Invoke {
            instance: part,
            name: "OnClientInvoke".to_owned(),
            args: vec![],
            call_id: 8,
        };
        enc.encode(&invoke, &ids).expect("invoke encodes");
        let failed = Msg::Return {
            call_id: 8,
            ok: false,
            value: OwnedValue::Nil,
            error: None,
        };
        assert_eq!(
            enc.encode(&failed, &ids),
            Ok(OutboundRecord::ClientReply {
                node: "3:12".to_owned(),
                request_id: 8,
                ok: false,
                values: vec![],
                error: Some("remote function errored".to_owned()),
            })
        );
    }

    #[test]
    fn forget_call_drops_a_pending_correlation() {
        let (ids, part) = setup();
        let mut enc = OutboundEncoder::new();
        let invoke = Msg::Invoke {
            instance: part,
            name: "OnClientInvoke".to_owned(),
            args: Vec::new(),
            call_id: 5,
        };
        enc.encode(&invoke, &ids).expect("invoke encodes");
        assert_eq!(enc.pending_calls(), 1);
        assert!(enc.forget_call(5));
        assert!(!enc.forget_call(5));
        assert_eq!(enc.pending_calls(), 0);
    }
}

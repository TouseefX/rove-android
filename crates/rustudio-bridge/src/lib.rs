//! The rove→r-engine replication bridge: inbound translation (design §7
//! step 4, D2).
//!
//! rove's decoder publishes journal records — JSON actions in rove's own
//! vocabulary (`create`/`set`/`remove`/`attribute`/`event`, see
//! `rustudio-live`'s module docs). This crate is the hybrid's consumer of
//! that journal: it parses each record into a typed [`DecodedAction`], binds
//! rove's `scope:index` ids to engine [`InstanceId`]s in [`Ids`], and
//! translates actions into owned-data [`Msg`]s for `replicate::apply` to
//! consume on the engine thread (§4.3: `Msg` construction happens here, never
//! on a network thread).
//!
//! The semantics mirrored here are `rustudio-live`'s current Document
//! consumer (`Live::apply` and friends) — that consumer is the spec this
//! translation must match while the two coexist, and it is retired as the
//! hybrid takes over. Per §4.0 this crate is the bridge the design names:
//! it owns the thread journals ([`journal`]) and this translation. It
//! depends on `rustudio-engine` only for the `rstack` mirror types
//! (`Msg`/`OwnedValue`/ids) until r-engine itself lands.
//!
//! Value conversion covers the *untyped* subset only: untagged JSON scalars
//! and the scalar `$`-tags (`$vector2`/`$vector3`/`$color3`/`$cframe` as a
//! 12-number array/`$string`/`$number`). The typed path — api-dump-driven,
//! class-aware conversion and instance-state frames — stays single-owned by
//! rustudio-live's `ValueConverter` and unifies here as the typed path lands;
//! values it would own are refused and counted, never guessed.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::Value as J;

use rustudio_engine::rstack::{InstanceId, Msg, OwnedValue};

pub mod journal;

pub use journal::{BoundaryFrame, BoundedJournal, JournalError, JournalReceiver, JournalSender};

pub mod cframe;
pub mod outbound;

pub use outbound::{
    owned_to_wire_json, EncodeError, EncodeStats, OutboundEncoder, OutboundRecord,
};

/// The reserved parent for top-level instances (services). Never allocated by
/// [`Ids`]: internal ids start at 1.
pub const ROOT_ID: InstanceId = InstanceId(0);

/// Parses a rove instance id (`scope:index`, e.g. `"3:12"`) into its two
/// words. Anything else — missing colon, non-numeric words, a second colon —
/// is `None`.
pub fn parse_rove_id(id: &str) -> Option<(u64, u64)> {
    let (scope, index) = id.split_once(':')?;
    Some((scope.parse().ok()?, index.parse().ok()?))
}

/// The rove-id ↔ internal-id map (D2's `Ids`), with parent links so a remove
/// can tear down a subtree in one deterministic pass.
///
/// Deterministic by construction: both directions are `BTreeMap`s, so
/// iteration order never depends on hash seeds (rustport determinism rule).
#[derive(Debug, Clone, Default)]
pub struct Ids {
    by_rove: BTreeMap<String, InstanceId>,
    by_internal: BTreeMap<InstanceId, String>,
    parent: BTreeMap<InstanceId, InstanceId>,
    /// Parked parent edges: child rove id -> wanted parent rove id (the
    /// wanted parent has not arrived yet).
    waiting_for_parent: BTreeMap<String, String>,
    /// Reverse index: wanted parent rove id -> parked child rove ids,
    /// in parking order.
    waiting_by_parent: BTreeMap<String, Vec<String>>,
    /// The class each bound instance's create named (the duplicate-
    /// create same-class gate reads it).
    class: BTreeMap<InstanceId, String>,
    next: u64,
}

impl Ids {
    /// Creates an empty map. Internal ids allocate from 1; [`ROOT_ID`] (0) is
    /// reserved and never handed out.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds `rove` to an internal id under `parent`, allocating a fresh id
    /// for a new rove id. Returns `(id, true)` when newly bound, or
    /// `(existing, false)` for a repeat bind (the recorded parent is kept;
    /// reparenting goes through [`Ids::set_parent`]).
    pub fn bind(&mut self, rove: &str, parent: InstanceId) -> (InstanceId, bool) {
        if let Some(&existing) = self.by_rove.get(rove) {
            return (existing, false);
        }
        self.next += 1;
        let id = InstanceId(self.next);
        self.by_rove.insert(rove.to_owned(), id);
        self.by_internal.insert(id, rove.to_owned());
        self.parent.insert(id, parent);
        (id, true)
    }

    /// The internal id a rove id is bound to, if bound.
    pub fn lookup(&self, rove: &str) -> Option<InstanceId> {
        self.by_rove.get(rove).copied()
    }

    /// The rove id an internal id answers to, if bound.
    pub fn id_of(&self, id: InstanceId) -> Option<&str> {
        self.by_internal.get(&id).map(String::as_str)
    }

    /// Records the class a create named for a bound instance.
    pub fn record_class(&mut self, id: InstanceId, class: &str) {
        if self.by_internal.contains_key(&id) {
            self.class.insert(id, class.to_owned());
        }
    }

    /// The recorded class of a bound instance, if a create named one.
    pub fn class_of(&self, id: InstanceId) -> Option<&str> {
        self.class.get(&id).map(String::as_str)
    }

    /// The recorded parent of a bound instance.
    pub fn parent_of(&self, id: InstanceId) -> Option<InstanceId> {
        self.parent.get(&id).copied()
    }

    /// Records `parent` for a bound `child`. Returns whether the child was
    /// bound (an unbound child has nowhere to record).
    pub fn set_parent(&mut self, child: InstanceId, parent: InstanceId) -> bool {
        if self.by_internal.contains_key(&child) {
            self.parent.insert(child, parent);
            true
        } else {
            false
        }
    }

    /// Parks `child` (rove id) under wanted `parent` (rove id) until the
    /// parent arrives — mirrors the live consumer's `set_waiting_parent`,
    /// including replacing a previously parked edge.
    pub fn set_waiting_parent(&mut self, child: &str, parent: &str) {
        if let Some(old_parent) =
            self.waiting_for_parent.insert(child.to_owned(), parent.to_owned())
        {
            if old_parent != parent {
                if let Some(list) = self.waiting_by_parent.get_mut(&old_parent) {
                    list.retain(|c| c.as_str() != child);
                    if list.is_empty() {
                        self.waiting_by_parent.remove(&old_parent);
                    }
                }
            }
        }
        let list = self.waiting_by_parent.entry(parent.to_owned()).or_default();
        if !list.iter().any(|c| c.as_str() == child) {
            list.push(child.to_owned());
        }
    }

    /// Drops any parked parent edge for `child` (reparented, detached,
    /// cycle-refused, or destroyed): it will not attach later.
    pub fn clear_waiting_parent(&mut self, child: &str) {
        if let Some(old_parent) = self.waiting_for_parent.remove(child) {
            if let Some(list) = self.waiting_by_parent.get_mut(&old_parent) {
                list.retain(|c| c.as_str() != child);
                if list.is_empty() {
                    self.waiting_by_parent.remove(&old_parent);
                }
            }
        }
    }

    /// The wanted parent `child` (rove id) is parked under, if any.
    pub fn waiting_parent_of(&self, child: &str) -> Option<&str> {
        self.waiting_for_parent.get(child).map(String::as_str)
    }

    /// How many parent edges are parked right now.
    pub fn waiting_count(&self) -> usize {
        self.waiting_for_parent.len()
    }

    /// Takes (removing) the parked children waiting for `parent` (rove id),
    /// in parking order.
    pub fn take_waiters(&mut self, parent: &str) -> Vec<String> {
        self.waiting_by_parent.remove(parent).unwrap_or_default()
    }

    /// Unbinds `root` and its whole subtree, returning the doomed internal
    /// ids deepest-first (children before parents, ties by id ascending) —
    /// the order `Msg::Destroy` must arrive in so no destroy names a parent
    /// that is already gone. An unbound root yields an empty vec.
    pub fn remove_subtree(&mut self, root: InstanceId) -> Vec<InstanceId> {
        if !self.by_internal.contains_key(&root) {
            return Vec::new();
        }
        let mut subtree: Vec<InstanceId> = Vec::new();
        let mut stack = vec![root];
        while let Some(current) = stack.pop() {
            subtree.push(current);
            for (&child, &parent) in &self.parent {
                if parent == current {
                    stack.push(child);
                }
            }
        }
        let mut ordered: Vec<(usize, InstanceId)> = subtree
            .iter()
            .map(|&id| (self.depth_of(id), id))
            .collect();
        ordered.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let doomed: Vec<InstanceId> = ordered.into_iter().map(|(_, id)| id).collect();
        for &id in &doomed {
            if let Some(rove) = self.by_internal.remove(&id) {
                // A destroyed child must not resurrect when its wanted
                // parent arrives later (the live consumer clears likewise).
                self.clear_waiting_parent(&rove);
                self.by_rove.remove(&rove);
            }
            self.parent.remove(&id);
            self.class.remove(&id);
        }
        doomed
    }

    /// How many instances are bound.
    pub fn len(&self) -> usize {
        self.by_internal.len()
    }

    /// Whether nothing is bound.
    pub fn is_empty(&self) -> bool {
        self.by_internal.is_empty()
    }

    /// Depth below [`ROOT_ID`] (root's children are depth 1). The walk is
    /// bounded by the map size so a corrupt parent cycle cannot loop.
    fn depth_of(&self, id: InstanceId) -> usize {
        let bound = self.by_internal.len() + 1;
        let mut depth = 0;
        let mut current = id;
        while depth < bound {
            match self.parent.get(&current) {
                Some(&p) if p != ROOT_ID => {
                    depth += 1;
                    current = p;
                }
                _ => break,
            }
        }
        depth
    }
}

/// Why a JSON value could not become an [`OwnedValue`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    /// A value shape the untyped bridge subset does not convert — reported,
    /// counted, and skipped, never guessed.
    UnsupportedValue(String),
}

impl fmt::Display for TranslateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TranslateError::UnsupportedValue(detail) => {
                write!(f, "unsupported value: {detail}")
            }
        }
    }
}

impl std::error::Error for TranslateError {}

/// One journal record, typed. Field lookups and fallbacks mirror
/// `rustudio-live`'s consumer exactly (normalized and raw delta spellings).
#[derive(Debug, Clone, PartialEq)]
pub enum DecodedAction {
    /// A `create`: instance `id` of `class` under `parent` (rove id, when the
    /// delta named one), with its received `properties` (sorted by name).
    Create {
        /// The rove id (`scope:index`).
        id: String,
        /// The instance class (`class_name`, or the older `class` spelling).
        class: String,
        /// The wanted parent rove id, when the delta named one.
        parent: Option<String>,
        /// The instance name, when the delta carried one.
        name: Option<String>,
        /// Received properties, sorted by property name.
        properties: Vec<(String, J)>,
    },
    /// A `set`: property writes for `id` (sorted by property name).
    Set {
        /// The rove id.
        id: String,
        /// The fields being written, sorted by property name.
        fields: Vec<(String, J)>,
    },
    /// An `attribute` carrying one `attribute_update`.
    Attribute {
        /// The rove id.
        id: String,
        /// The attribute name (empty when the record carried none).
        name: String,
        /// Whether the record marked the attribute `known`.
        known: bool,
        /// The new value: `None` when the record carried no `value` key,
        /// `Some(Null)` for a removal.
        value: Option<J>,
    },
    /// A `remove`: destroy `id` and its subtree.
    Remove {
        /// The rove id.
        id: String,
    },
    /// A replicated `event` fired at `id`.
    Event {
        /// The rove id.
        id: String,
        /// The event name.
        name: String,
        /// The event arguments, when the record carried an `args` array.
        args: Vec<J>,
    },
    /// A record whose `kind` is absent or not in rove's vocabulary (version
    /// skew; counted by the caller, never fatal).
    Unknown,
    /// A record missing a field its kind requires. The string names it.
    Malformed(String),
}

/// What one batch of translations did and dropped. Dropped work is counted,
/// never panicked on and never silently swallowed (§4.3's reporting ethos,
/// and the live consumer's `ApplyStats` shapes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslateStats {
    /// Journal records consumed by the batch.
    pub actions: usize,
    /// Creates that bound a new instance.
    pub creates: usize,
    /// Creates naming an already-bound id (authoritative refresh).
    pub duplicate_creates: usize,
    /// `set` actions applied to a bound instance.
    pub sets: usize,
    /// Property writes emitted.
    pub properties: usize,
    /// Reparents emitted (including detach-to-root).
    pub reparents: usize,
    /// Attribute writes emitted (including removals).
    pub attributes: usize,
    /// Removes applied.
    pub removes: usize,
    /// Events emitted.
    pub events: usize,
    /// Actions naming an id the map does not have.
    pub dropped_unknown_id: usize,
    /// Unknown kinds and malformed records.
    pub dropped_malformed: usize,
    /// Attributes the record's own gates refused (`known` false, empty or
    /// over-long name, no value key).
    pub dropped_gated: usize,
    /// Parent or `$ref` targets that are not bound yet.
    pub dropped_unbound_ref: usize,
    /// Parent edges parked because the wanted parent has not arrived.
    pub parent_waits: usize,
    /// Parked edges attached when their parent arrived.
    pub parent_attached: usize,
    /// Reparents refused because they would create a cycle.
    pub dropped_cycle: usize,
    /// Values the untyped subset cannot convert (counted per value).
    pub dropped_unsupported_value: usize,
}

/// Parses one journal record into a [`DecodedAction`]. Never panics: a record
/// missing what its kind needs comes back [`DecodedAction::Malformed`].
pub fn decode(action: &J) -> DecodedAction {
    let kind = action.get("kind").and_then(J::as_str);
    match kind {
        Some("create") => decode_create(action),
        Some("set") => decode_set(action),
        Some("attribute") => decode_attribute(action),
        Some("remove") => match action.get("id").and_then(J::as_str) {
            Some(id) => DecodedAction::Remove { id: id.to_owned() },
            None => DecodedAction::Malformed("remove without id".into()),
        },
        Some("event") => {
            let Some(id) = action.get("id").and_then(J::as_str) else {
                return DecodedAction::Malformed("event without id".into());
            };
            let Some(name) = action.get("event").and_then(J::as_str) else {
                return DecodedAction::Malformed("event without event name".into());
            };
            let args = action
                .get("args")
                .and_then(J::as_array)
                .cloned()
                .unwrap_or_default();
            DecodedAction::Event {
                id: id.to_owned(),
                name: name.to_owned(),
                args,
            }
        }
        _ => DecodedAction::Unknown,
    }
}

fn decode_create(action: &J) -> DecodedAction {
    // Normalized deltas carry the id on the action; raw deltas may carry only
    // `node.id`. Accept both, as the live consumer does.
    let node = action.get("node");
    let Some(id) = action
        .get("id")
        .and_then(J::as_str)
        .or_else(|| node.and_then(|n| n.get("id")).and_then(J::as_str))
    else {
        return DecodedAction::Malformed("create without id".into());
    };
    let Some(node) = node else {
        return DecodedAction::Malformed("create without node".into());
    };
    let Some(class) = node
        .get("class_name")
        .or_else(|| node.get("class"))
        .and_then(J::as_str)
    else {
        return DecodedAction::Malformed("create without class".into());
    };
    let properties = node
        .get("properties")
        .and_then(J::as_object)
        .map(sorted_fields)
        .unwrap_or_default();
    let name = node
        .get("properties")
        .and_then(|p| p.get("Name"))
        .and_then(name_of)
        .or_else(|| node.get("name").and_then(name_of));
    DecodedAction::Create {
        id: id.to_owned(),
        class: class.to_owned(),
        parent: node.get("parent").and_then(parent_id),
        name,
        properties,
    }
}

fn decode_set(action: &J) -> DecodedAction {
    let Some(id) = action.get("id").and_then(J::as_str) else {
        return DecodedAction::Malformed("set without id".into());
    };
    let fields = action
        .get("fields")
        .and_then(J::as_object)
        .map(sorted_fields)
        .unwrap_or_default();
    DecodedAction::Set {
        id: id.to_owned(),
        fields,
    }
}

fn decode_attribute(action: &J) -> DecodedAction {
    let Some(id) = action.get("id").and_then(J::as_str) else {
        return DecodedAction::Malformed("attribute without id".into());
    };
    let Some(update) = action.get("attribute_update") else {
        return DecodedAction::Malformed("attribute without attribute_update".into());
    };
    DecodedAction::Attribute {
        id: id.to_owned(),
        name: update
            .get("name")
            .and_then(J::as_str)
            .unwrap_or_default()
            .to_owned(),
        known: update.get("known").and_then(J::as_bool) == Some(true),
        value: update.get("value").cloned(),
    }
}

/// Object fields as a name-sorted vec: translation order must not depend on
/// the JSON object's key order (determinism).
fn sorted_fields(object: &serde_json::Map<String, J>) -> Vec<(String, J)> {
    let mut fields: Vec<(String, J)> = object
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    fields.sort_by(|a, b| a.0.cmp(&b.0));
    fields
}

/// A parent reference as rove writes it: a bare id string, or `{"$ref": id}`.
fn parent_id(v: &J) -> Option<String> {
    match v {
        J::String(s) => Some(s.clone()),
        J::Object(o) => o.get("$ref").and_then(J::as_str).map(str::to_string),
        _ => None,
    }
}

/// A name from a received value, including rove's non-UTF8 byte form
/// (mirrors the live consumer's reader).
fn name_of(v: &J) -> Option<String> {
    match v {
        J::String(s) => Some(s.clone()),
        J::Object(o) if o.len() == 1 => {
            if let Some(s) = o
                .get("$string")
                .or_else(|| o.get("$shared_string"))
                .and_then(J::as_str)
            {
                return Some(s.to_string());
            }
            let hex = o.get("$bytes_hex")?.as_str()?;
            let bytes = hex_bytes(hex)?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        _ => None,
    }
}

pub(crate) fn hex_bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for pair in hex.as_bytes().chunks_exact(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

/// The `$ref` target of a single-key `{"$ref": "scope:index"}` object.
fn ref_target(v: &J) -> Option<&str> {
    let object = v.as_object()?;
    if object.len() != 1 {
        return None;
    }
    object.get("$ref").and_then(J::as_str)
}

/// Converts one untagged or `$`-tagged JSON value to owned data.
///
/// Supported: untagged bool/number/string/null, `$vector2`, `$vector3`,
/// `$color3`, `$color3uint8`, `$cframe` as a 12-number array, `$string`/
/// `$shared_string`, `$number`, `$brickcolor`, `$bytes_hex`, `$udim`,
/// `$udim2`, `$rect`, `$ray`, `$axes`, `$number_range`. Everything else —
/// arrays, multi-key objects, `$ref` (resolved by the translator, which owns
/// the id map), the object `$cframe` shapes, sequences, and the class-typed
/// reader — is [`TranslateError::UnsupportedValue`].
pub fn owned_value(v: &J) -> Result<OwnedValue, TranslateError> {
    owned_value_for(v, None)
}

/// [`owned_value`] with the property the value arrived on. The context
/// matters exactly where rove's reader is property-sensitive: a numeric
/// `$cframe` rotation selector indexes the PAIRS table for
/// `ReplicationPV` and the rotation_id table everywhere else.
pub fn owned_value_for(v: &J, property: Option<&str>) -> Result<OwnedValue, TranslateError> {
    match v {
        J::Null => Ok(OwnedValue::Nil),
        J::Bool(b) => Ok(OwnedValue::Bool(*b)),
        J::String(s) => Ok(OwnedValue::String(s.clone())),
        J::Number(n) => n
            .as_f64()
            .filter(|x| x.is_finite())
            .map(OwnedValue::Float)
            .ok_or_else(|| TranslateError::UnsupportedValue("non-finite number".into())),
        J::Array(_) => Err(TranslateError::UnsupportedValue(
            "untagged array (typed path owns it)".into(),
        )),
        J::Object(object) => {
            // An untagged frame object ({"position": …, …}): rove writes
            // this shape in create node properties and ISR records, and
            // the converter reads it through the same frame reader a
            // `$cframe` tag uses.
            if object.contains_key("position") {
                return crate::cframe::frame12(v, property)
                    .map(OwnedValue::CFrame)
                    .ok_or_else(|| {
                        TranslateError::UnsupportedValue(
                            "$cframe: no position, or an unusable rotation".into(),
                        )
                    });
            }
            owned_tagged_value(v, property)
        }
    }
}

fn owned_tagged_value(v: &J, property: Option<&str>) -> Result<OwnedValue, TranslateError> {
    let unsupported = |detail: &str| TranslateError::UnsupportedValue(detail.to_owned());
    let object = v
        .as_object()
        .ok_or_else(|| unsupported("tagged value is not an object"))?;
    if object.len() != 1 {
        return Err(unsupported("multi-key object"));
    }
    let (tag, inner) = match object.iter().next() {
        Some(pair) => pair,
        None => return Err(unsupported("empty object")),
    };
    if !tag.starts_with('$') {
        return Err(unsupported("untagged object (typed path owns it)"));
    }
    let finite_f32 = |x: &J| -> Result<f32, TranslateError> {
        x.as_f64()
            .filter(|n| n.is_finite() && (*n as f32).is_finite())
            .map(|n| n as f32)
            .ok_or_else(|| unsupported("non-finite component"))
    };
    let numbers = |count: usize| -> Result<Vec<f32>, TranslateError> {
        let array = inner
            .as_array()
            .filter(|a| a.len() == count)
            .ok_or_else(|| unsupported("wrong component count"))?;
        array.iter().map(finite_f32).collect()
    };
    let vector3_of = |v: &J| -> Result<[f32; 3], TranslateError> {
        let array = v
            .get("$vector3")
            .unwrap_or(v)
            .as_array()
            .filter(|a| a.len() == 3)
            .ok_or_else(|| unsupported("bad vector3"))?;
        Ok([
            finite_f32(&array[0])?,
            finite_f32(&array[1])?,
            finite_f32(&array[2])?,
        ])
    };
    let udim_part = |part: &J| -> Result<(f32, i32), TranslateError> {
        let part = part.get("$udim").unwrap_or(part);
        let (scale, offset) = if let Some(a) = part.as_array().filter(|a| a.len() == 2) {
            (a[0].as_f64(), a[1].as_i64())
        } else {
            (
                part.get("scale").and_then(J::as_f64),
                part.get("offset").and_then(J::as_i64),
            )
        };
        let scale = scale
            .filter(|n| n.is_finite() && (*n as f32).is_finite())
            .map(|n| n as f32)
            .ok_or_else(|| unsupported("bad UDim scale"))?;
        let offset = offset
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| unsupported("bad UDim offset"))?;
        Ok((scale, offset))
    };
    match tag.as_str() {
        "$vector2" => {
            let a = numbers(2)?;
            Ok(OwnedValue::Vector2([a[0], a[1]]))
        }
        "$vector3" => {
            let a = numbers(3)?;
            Ok(OwnedValue::Vector3([a[0], a[1], a[2]]))
        }
        "$color3" => {
            let a = numbers(3)?;
            Ok(OwnedValue::Color3([a[0], a[1], a[2]]))
        }
        "$cframe" => {
            if inner.is_array() {
                let a = numbers(12)?;
                let mut frame = [0.0f32; 12];
                frame.copy_from_slice(&a);
                return Ok(OwnedValue::CFrame(frame));
            }
            crate::cframe::frame12(inner, property)
                .map(OwnedValue::CFrame)
                .ok_or_else(|| unsupported("$cframe: no position, or an unusable rotation"))
        }
        "$string" | "$shared_string" => inner
            .as_str()
            .map(|s| OwnedValue::String(s.to_owned()))
            .ok_or_else(|| unsupported("string tag without a string")),
        "$number" => inner
            .as_f64()
            .filter(|x| x.is_finite())
            .map(OwnedValue::Float)
            .ok_or_else(|| unsupported("number tag without a finite number")),
        "$brickcolor" => inner
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .map(OwnedValue::BrickColor)
            .ok_or_else(|| unsupported("bad BrickColor number")),
        "$color3uint8" => {
            let a = numbers(3)?;
            let byte = |x: f32| {
                if (0.0..=1.0).contains(&x) {
                    (x * 255.0).round() as u8
                } else {
                    x.round().clamp(0.0, 255.0) as u8
                }
            };
            Ok(OwnedValue::Color3uint8([
                byte(a[0]),
                byte(a[1]),
                byte(a[2]),
            ]))
        }
        "$bytes_hex" => {
            let hex = inner
                .as_str()
                .ok_or_else(|| unsupported("bytes tag without a string"))?;
            hex_bytes(hex)
                .map(OwnedValue::Bytes)
                .ok_or_else(|| unsupported("bad hex bytes"))
        }
        "$udim" => {
            let (scale, offset) = udim_part(inner)?;
            Ok(OwnedValue::Udim { scale, offset })
        }
        "$udim2" => {
            let (x, y) = if let Some(a) = inner.as_array().filter(|a| a.len() == 2) {
                (&a[0], &a[1])
            } else {
                (
                    inner.get("x").ok_or_else(|| unsupported("bad UDim2"))?,
                    inner.get("y").ok_or_else(|| unsupported("bad UDim2"))?,
                )
            };
            let (x_scale, x_offset) = udim_part(x)?;
            let (y_scale, y_offset) = udim_part(y)?;
            Ok(OwnedValue::Udim2 {
                x_scale,
                x_offset,
                y_scale,
                y_offset,
            })
        }
        "$rect" => {
            let flat: Vec<f32> = if let Some(rows) = inner.as_array().filter(|a| a.len() == 2) {
                let mut out = Vec::with_capacity(4);
                for row in rows {
                    let row = row.get("$vector2").unwrap_or(row);
                    let pair = row
                        .as_array()
                        .filter(|a| a.len() == 2)
                        .ok_or_else(|| unsupported("bad Rect"))?;
                    for component in pair {
                        out.push(finite_f32(component)?);
                    }
                }
                out
            } else {
                numbers(4)?
            };
            Ok(OwnedValue::Rect {
                min_x: flat[0],
                min_y: flat[1],
                max_x: flat[2],
                max_y: flat[3],
            })
        }
        "$ray" => {
            let parts = inner
                .as_array()
                .filter(|a| a.len() == 2)
                .ok_or_else(|| unsupported("bad Ray"))?;
            Ok(OwnedValue::Ray {
                origin: vector3_of(&parts[0])?,
                direction: vector3_of(&parts[1])?,
            })
        }
        "$axes" => inner
            .as_u64()
            .and_then(|n| u8::try_from(n).ok())
            .filter(|bits| *bits & !0b111 == 0)
            .map(OwnedValue::Axes)
            .ok_or_else(|| unsupported("bad Axes bits")),
        "$number_range" => {
            let a = numbers(2)?;
            Ok(OwnedValue::NumberRange {
                min: a[0],
                max: a[1],
            })
        }
        "$number_sequence" => {
            // The whole sequence is rejected when malformed — silently
            // dropping a keypoint changes gradients (the converter's rule).
            let points = inner
                .as_array()
                .filter(|a| a.len() <= 20)
                .ok_or_else(|| unsupported("invalid number sequence"))?;
            let mut keypoints = Vec::with_capacity(points.len());
            for point in points {
                let p = point
                    .get("$number_keypoint")
                    .and_then(J::as_array)
                    .filter(|a| a.len() == 3)
                    .ok_or_else(|| unsupported("invalid number keypoint"))?;
                keypoints.push((finite_f32(&p[0])?, finite_f32(&p[1])?, finite_f32(&p[2])?));
            }
            Ok(OwnedValue::NumberSequence(keypoints))
        }
        "$color_sequence" => {
            let points = inner
                .as_array()
                .filter(|a| a.len() <= 20)
                .ok_or_else(|| unsupported("invalid color sequence"))?;
            let mut keypoints = Vec::with_capacity(points.len());
            for point in points {
                let p = point
                    .get("$color_keypoint")
                    .and_then(J::as_array)
                    .filter(|a| a.len() == 2)
                    .ok_or_else(|| unsupported("invalid color keypoint"))?;
                let rgb = p[1]
                    .get("$color3")
                    .and_then(J::as_array)
                    .filter(|a| a.len() == 3)
                    .ok_or_else(|| unsupported("invalid keypoint color"))?;
                keypoints.push((
                    finite_f32(&p[0])?,
                    [finite_f32(&rgb[0])?, finite_f32(&rgb[1])?, finite_f32(&rgb[2])?],
                ));
            }
            Ok(OwnedValue::ColorSequence(keypoints))
        }
        // The wire's numeric byte form only; the named object/list forms
        // need the face-bit assignments, which are the typed path's.
        "$faces" => inner
            .as_u64()
            .filter(|b| *b & !0b111_111 == 0)
            .map(|b| OwnedValue::Faces(b as u8))
            .ok_or_else(|| unsupported("bad Faces byte")),
        "$enum" => inner
            .as_f64()
            .filter(|n| n.is_finite())
            .map(|n| OwnedValue::Enum(n as u32))
            .ok_or_else(|| unsupported("bad enum number")),
        other => Err(unsupported(other)),
    }
}

/// Translates one decoded action into `Msg`s, updating `ids` and `stats`.
/// Dropped work is counted in `stats`, never returned as an error: one bad
/// record must not stall a join burst.
pub fn translate(
    action: &DecodedAction,
    ids: &mut Ids,
    stats: &mut TranslateStats,
) -> Vec<Msg> {
    match action {
        DecodedAction::Unknown | DecodedAction::Malformed(_) => {
            stats.dropped_malformed += 1;
            Vec::new()
        }
        DecodedAction::Create {
            id,
            class,
            parent,
            name,
            properties,
        } => translate_create(create_fields(id, class, parent, name, properties), ids, stats),
        DecodedAction::Set { id, fields } => translate_set(id, fields, ids, stats),
        DecodedAction::Attribute {
            id,
            name,
            known,
            value,
        } => translate_attribute(id, name, *known, value, ids, stats),
        DecodedAction::Remove { id } => match ids.lookup(id) {
            Some(child) => {
                stats.removes += 1;
                ids.remove_subtree(child)
                    .into_iter()
                    .map(|instance| Msg::Destroy { instance })
                    .collect()
            }
            None => {
                stats.dropped_unknown_id += 1;
                Vec::new()
            }
        },
        DecodedAction::Event { id, name, args } => match ids.lookup(id) {
            Some(instance) => {
                stats.events += 1;
                let mut converted = Vec::with_capacity(args.len());
                for arg in args {
                    match owned_value(arg) {
                        Ok(value) => converted.push(value),
                        Err(_) => stats.dropped_unsupported_value += 1,
                    }
                }
                vec![Msg::Event {
                    instance,
                    name: name.clone(),
                    args: converted,
                }]
            }
            None => {
                stats.dropped_unknown_id += 1;
                Vec::new()
            }
        },
    }
}

/// Bundle for `translate_create`'s fields (keeps the call site readable).
struct CreateFields<'a> {
    id: &'a str,
    class: &'a str,
    parent: &'a Option<String>,
    name: &'a Option<String>,
    properties: &'a [(String, J)],
}

fn create_fields<'a>(
    id: &'a str,
    class: &'a str,
    parent: &'a Option<String>,
    name: &'a Option<String>,
    properties: &'a [(String, J)],
) -> CreateFields<'a> {
    CreateFields {
        id,
        class,
        parent,
        name,
        properties,
    }
}

fn translate_create(fields: CreateFields<'_>, ids: &mut Ids, stats: &mut TranslateStats) -> Vec<Msg> {
    let parent_instance = match fields.parent {
        Some(parent_id) => match ids.lookup(parent_id) {
            Some(parent) => parent,
            None => {
                // Parent has not arrived: binds at the root now, edge parks
                // below; when the parent's create arrives, attach_waiters
                // reparents it (Live::attach_waiting parity).
                ROOT_ID
            }
        },
        None => ROOT_ID,
    };
    let parent_unbound = matches!(fields.parent, Some(p) if ids.lookup(p).is_none());
    let (child, is_new) = ids.bind(fields.id, parent_instance);
    // The live consumer refreshes a duplicate create only when the class
    // it names matches the existing instance's; a different class under
    // the same id applies nothing (counted as a duplicate only).
    let class_matches =
        is_new || ids.class_of(child).is_none_or(|known| known == fields.class);
    let mut msgs = Vec::new();
    if is_new {
        stats.creates += 1;
        ids.record_class(child, fields.class);
        if parent_unbound {
            if let Some(wanted) = fields.parent {
                ids.set_waiting_parent(fields.id, wanted);
                stats.parent_waits += 1;
            }
        }
        msgs.push(Msg::Tree {
            parent: parent_instance,
            child,
            name: fields.name.clone().unwrap_or_else(|| fields.class.to_owned()),
        });
        // Interim encoding: until the real r-engine `Msg` replaces this
        // mirror, the class rides as a `ClassName` property right after the
        // tree insert (PORT.md §9).
        msgs.push(Msg::Prop {
            instance: child,
            name: "ClassName".to_owned(),
            value: OwnedValue::String(fields.class.to_owned()),
            quiet: false,
        });
        stats.properties += 1;
    } else {
        // A re-sent create carries authoritative properties (the live
        // consumer's same-class refresh); a node parent reparents.
        // A *different* class under the same id refreshes nothing.
        stats.duplicate_creates += 1;
        if class_matches {
            ids.record_class(child, fields.class);
            if let Some(name) = fields.name {
                msgs.push(Msg::Prop {
                    instance: child,
                    name: "Name".to_owned(),
                    value: OwnedValue::String(name.clone()),
                    quiet: false,
                });
                stats.properties += 1;
            }
        }
        if class_matches {
            if let Some(parent_id) = fields.parent {
            match ids.lookup(parent_id) {
                Some(new_parent) => {
                    reparent_bound(child, new_parent, Some(fields.id), ids, stats, &mut msgs);
                }
                None => {
                    ids.set_waiting_parent(fields.id, parent_id);
                    stats.parent_waits += 1;
                }
            }
        }
        }
    }
    if class_matches {
        for (property, value) in fields.properties {
        // The name rides on the tree insert; it is not also a property write.
        if property.as_str() == "Name" {
            continue;
        }
            emit_property(child, property, value, ids, stats, &mut msgs);
        }
    }
    if is_new {
        // Children parked on this id attach now that it exists (their
        // parent edges were recorded when they were created/detached).
        attach_waiters(fields.id, ids, stats, &mut msgs);
    }
    msgs
}

fn translate_set(
    id: &str,
    fields: &[(String, J)],
    ids: &mut Ids,
    stats: &mut TranslateStats,
) -> Vec<Msg> {
    let Some(child) = ids.lookup(id) else {
        stats.dropped_unknown_id += 1;
        return Vec::new();
    };
    stats.sets += 1;
    let mut msgs = Vec::new();
    for (property, value) in fields {
        if property.as_str() == "AttributesReplicate" {
            continue;
        }
        if property.as_str() == "Parent" {
            emit_parent(child, value, ids, stats, &mut msgs);
            continue;
        }
        emit_property(child, property, value, ids, stats, &mut msgs);
    }
    msgs
}

fn emit_parent(
    child: InstanceId,
    value: &J,
    ids: &mut Ids,
    stats: &mut TranslateStats,
    msgs: &mut Vec<Msg>,
) {
    let child_rove = ids.id_of(child).map(str::to_owned);
    let detached = value.is_null()
        || value
            .as_object()
            .and_then(|o| o.get("$ref"))
            .is_some_and(J::is_null);
    if detached {
        if let Some(rove) = &child_rove {
            ids.clear_waiting_parent(rove);
        }
        if ids.set_parent(child, ROOT_ID) {
            msgs.push(Msg::Parent {
                instance: child,
                new_parent: ROOT_ID,
            });
            stats.reparents += 1;
        }
        return;
    }
    match parent_id(value) {
        Some(wanted) => match ids.lookup(&wanted) {
            Some(new_parent) => {
                reparent_bound(child, new_parent, child_rove.as_deref(), ids, stats, msgs);
            }
            None => {
                // Wanted parent has not arrived: park the edge; the child
                // stays under its current parent until then.
                if let Some(rove) = &child_rove {
                    ids.set_waiting_parent(rove, &wanted);
                    stats.parent_waits += 1;
                } else {
                    stats.dropped_unbound_ref += 1;
                }
            }
        },
        None => stats.dropped_unbound_ref += 1,
    }
}

/// Reparents a bound `child` under a bound `new_parent`, mirroring the live
/// consumer's `reparent`: already-there clears any parked edge silently, a
/// cycle (the child is among the new parent's ancestors) clears the edge and
/// is refused and counted, otherwise the move is recorded and emitted.
fn reparent_bound(
    child: InstanceId,
    new_parent: InstanceId,
    child_rove: Option<&str>,
    ids: &mut Ids,
    stats: &mut TranslateStats,
    msgs: &mut Vec<Msg>,
) {
    if ids.parent_of(child) == Some(new_parent) {
        if let Some(rove) = child_rove {
            ids.clear_waiting_parent(rove);
        }
        return;
    }
    if would_cycle(ids, child, new_parent) {
        if let Some(rove) = child_rove {
            ids.clear_waiting_parent(rove);
        }
        stats.dropped_cycle += 1;
        return;
    }
    if ids.set_parent(child, new_parent) {
        msgs.push(Msg::Parent {
            instance: child,
            new_parent,
        });
        stats.reparents += 1;
        if let Some(rove) = child_rove {
            ids.clear_waiting_parent(rove);
        }
    }
}

/// Whether parenting `child` under `new_parent` would cycle (the child is
/// the new parent or one of its ancestors). The walk is bounded by the map
/// size so a corrupt parent chain cannot loop.
fn would_cycle(ids: &Ids, child: InstanceId, new_parent: InstanceId) -> bool {
    let bound = ids.len() + 2;
    let mut cursor = new_parent;
    let mut steps = 0;
    loop {
        if cursor == child {
            return true;
        }
        if steps >= bound {
            return false;
        }
        steps += 1;
        match ids.parent_of(cursor) {
            Some(parent) if parent != ROOT_ID => cursor = parent,
            _ => return false,
        }
    }
}

/// Attaches children parked on `parent_rove` now that its create has bound
/// it (the live consumer's `attach_waiting`, run per arriving parent).
fn attach_waiters(
    parent_rove: &str,
    ids: &mut Ids,
    stats: &mut TranslateStats,
    msgs: &mut Vec<Msg>,
) {
    let Some(new_parent) = ids.lookup(parent_rove) else {
        return;
    };
    for child_rove in ids.take_waiters(parent_rove) {
        if ids.waiting_parent_of(&child_rove) != Some(parent_rove) {
            continue;
        }
        let Some(child) = ids.lookup(&child_rove) else {
            ids.clear_waiting_parent(&child_rove);
            continue;
        };
        let before = stats.reparents;
        reparent_bound(child, new_parent, Some(&child_rove), ids, stats, msgs);
        if stats.reparents > before {
            stats.parent_attached += 1;
        }
    }
}

fn translate_attribute(
    id: &str,
    name: &str,
    known: bool,
    value: &Option<J>,
    ids: &Ids,
    stats: &mut TranslateStats,
) -> Vec<Msg> {
    let Some(instance) = ids.lookup(id) else {
        stats.dropped_unknown_id += 1;
        return Vec::new();
    };
    // The live consumer's gates: unknown attributes, empty or over-long
    // names, and records with no value key do not write.
    if !known || name.is_empty() || name.len() > 100 {
        stats.dropped_gated += 1;
        return Vec::new();
    }
    let Some(value) = value else {
        stats.dropped_gated += 1;
        return Vec::new();
    };
    if value.is_null() {
        stats.attributes += 1;
        return vec![Msg::Attr {
            instance,
            key: name.to_owned(),
            value: OwnedValue::Nil,
        }];
    }
    match owned_value(value) {
        Ok(converted) => {
            stats.attributes += 1;
            vec![Msg::Attr {
                instance,
                key: name.to_owned(),
                value: converted,
            }]
        }
        Err(_) => {
            stats.dropped_unsupported_value += 1;
            Vec::new()
        }
    }
}

/// Emits one property write. A `{"$ref": …}` value resolves through the id
/// map to [`OwnedValue::Instance`]; an unbound target is counted and skipped
/// (the live consumer's pending-ref binding, simplified to bound-or-drop
/// — PORT.md §9).
fn emit_property(
    instance: InstanceId,
    property: &str,
    value: &J,
    ids: &Ids,
    stats: &mut TranslateStats,
    msgs: &mut Vec<Msg>,
) {
    if let Some(target) = ref_target(value) {
        match ids.lookup(target) {
            Some(bound) => {
                msgs.push(Msg::Prop {
                    instance,
                    name: property.to_owned(),
                    value: OwnedValue::Instance(bound),
                    quiet: false,
                });
                stats.properties += 1;
            }
            None => stats.dropped_unbound_ref += 1,
        }
        return;
    }
    match owned_value_for(value, Some(property)) {
        Ok(converted) => {
            msgs.push(Msg::Prop {
                instance,
                name: property.to_owned(),
                value: converted,
                quiet: false,
            });
            stats.properties += 1;
        }
        Err(_) => stats.dropped_unsupported_value += 1,
    }
}

/// Translates a journal batch under a per-frame budget (design §7 step 4:
/// join bursts must not stall the engine thread). At most `budget` records
/// are consumed; the caller re-presents the remainder next frame. Returns
/// the messages, how many records were consumed, and the stats.
pub fn translate_batch(
    actions: &[J],
    ids: &mut Ids,
    budget: usize,
) -> (Vec<Msg>, usize, TranslateStats) {
    let mut stats = TranslateStats::default();
    let mut msgs = Vec::new();
    let take = budget.min(actions.len());
    for action in actions.iter().take(take) {
        stats.actions += 1;
        let decoded = decode(action);
        msgs.extend(translate(&decoded, ids, &mut stats));
    }
    (msgs, take, stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bound_parent(ids: &mut Ids) -> InstanceId {
        ids.bind("3:1", ROOT_ID).0
    }

    #[test]
    fn parse_rove_id_accepts_scope_colon_index_only() {
        assert_eq!(parse_rove_id("3:12"), Some((3, 12)));
        assert_eq!(parse_rove_id("0:0"), Some((0, 0)));
        assert_eq!(parse_rove_id("abc"), None);
        assert_eq!(parse_rove_id("3:"), None);
        assert_eq!(parse_rove_id(":12"), None);
        assert_eq!(parse_rove_id("3:12:1"), None);
        assert_eq!(parse_rove_id(""), None);
    }

    #[test]
    fn create_from_live_doc_example_becomes_tree_and_props() {
        let mut ids = Ids::new();
        let parent = bound_parent(&mut ids);
        let action = json!({
            "sequence": 7, "kind": "create", "id": "3:12",
            "node": {
                "class_name": "Part", "parent": "3:1",
                "properties": {
                    "Name": "Block",
                    "Size": {"$vector3": [4, 1, 2]},
                    "Anchored": true
                }
            }
        });
        let mut stats = TranslateStats::default();
        let msgs = translate(&decode(&action), &mut ids, &mut stats);
        let child = ids.lookup("3:12").expect("create binds the id");
        assert_eq!(stats.creates, 1);
        assert_eq!(msgs.len(), 4);
        assert_eq!(
            msgs[0],
            Msg::Tree {
                parent,
                child,
                name: "Block".to_owned()
            }
        );
        assert_eq!(
            msgs[1],
            Msg::Prop {
                instance: child,
                name: "ClassName".to_owned(),
                value: OwnedValue::String("Part".to_owned()),
                quiet: false,
            }
        );
        // Properties are emitted name-sorted (Anchored before Size), and the
        // Name property is carried by the tree insert, not repeated.
        assert_eq!(
            msgs[2],
            Msg::Prop {
                instance: child,
                name: "Anchored".to_owned(),
                value: OwnedValue::Bool(true),
                quiet: false,
            }
        );
        assert_eq!(
            msgs[3],
            Msg::Prop {
                instance: child,
                name: "Size".to_owned(),
                value: OwnedValue::Vector3([4.0, 1.0, 2.0]),
                quiet: false,
            }
        );
    }

    #[test]
    fn duplicate_create_refreshes_properties_without_second_tree() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let first = json!({
            "kind": "create", "id": "3:1",
            "node": {"class_name": "Part", "properties": {"Anchored": true}}
        });
        let second = json!({
            "kind": "create", "id": "3:1",
            "node": {"class_name": "Part", "properties": {"Anchored": false}}
        });
        let first_msgs = translate(&decode(&first), &mut ids, &mut stats);
        assert_eq!(stats.creates, 1);
        assert!(first_msgs.iter().any(|m| matches!(m, Msg::Tree { .. })));
        let second_msgs = translate(&decode(&second), &mut ids, &mut stats);
        assert_eq!(stats.creates, 1);
        assert_eq!(stats.duplicate_creates, 1);
        assert!(!second_msgs.iter().any(|m| matches!(m, Msg::Tree { .. })));
        assert!(second_msgs.iter().any(|m| matches!(
            m,
            Msg::Prop { name, value: OwnedValue::Bool(false), .. } if name.as_str() == "Anchored"
        )));
    }

    #[test]
    fn set_parent_and_property_in_sorted_order() {
        let mut ids = Ids::new();
        bound_parent(&mut ids);
        let target = ids.bind("3:9", ROOT_ID).0;
        let mut stats = TranslateStats::default();
        let create = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part", "parent": "3:1"}
        });
        let child = translate(&decode(&create), &mut ids, &mut stats)
            .into_iter()
            .find_map(|m| match m {
                Msg::Tree { child, .. } => Some(child),
                _ => None,
            })
            .expect("create emits a tree");
        let set = json!({
            "kind": "set", "id": "3:2",
            "fields": {"Transparency": 0.5, "Parent": "3:9"}
        });
        let msgs = translate(&decode(&set), &mut ids, &mut stats);
        assert_eq!(stats.sets, 1);
        assert_eq!(ids.parent_of(child), Some(target));
        assert_eq!(
            msgs[0],
            Msg::Parent {
                instance: child,
                new_parent: target
            }
        );
        assert_eq!(
            msgs[1],
            Msg::Prop {
                instance: child,
                name: "Transparency".to_owned(),
                value: OwnedValue::Float(0.5),
                quiet: false,
            }
        );
        // A null Parent detaches to the root.
        let detach = json!({"kind": "set", "id": "3:2", "fields": {"Parent": null}});
        let msgs = translate(&decode(&detach), &mut ids, &mut stats);
        assert_eq!(
            msgs,
            vec![Msg::Parent {
                instance: child,
                new_parent: ROOT_ID
            }]
        );
        assert_eq!(ids.parent_of(child), Some(ROOT_ID));
    }

    #[test]
    fn remove_destroys_subtree_deepest_first_and_unbinds() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        for (id, parent) in [("1:1", None), ("1:2", Some("1:1")), ("1:3", Some("1:2"))] {
            let mut node = json!({"class_name": "Folder"});
            if let Some(parent) = parent {
                node["parent"] = json!(parent);
            }
            let action = json!({"kind": "create", "id": id, "node": node});
            translate(&decode(&action), &mut ids, &mut stats);
        }
        let first = ids.lookup("1:1").expect("root bound");
        let second = ids.lookup("1:2").expect("child bound");
        let third = ids.lookup("1:3").expect("grandchild bound");
        let remove = json!({"kind": "remove", "id": "1:1"});
        let msgs = translate(&decode(&remove), &mut ids, &mut stats);
        assert_eq!(stats.removes, 1);
        assert_eq!(
            msgs,
            vec![
                Msg::Destroy { instance: third },
                Msg::Destroy { instance: second },
                Msg::Destroy { instance: first },
            ]
        );
        assert!(ids.is_empty());
    }

    #[test]
    fn unknown_ids_are_counted_drops_never_panics() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        for action in [
            json!({"kind": "set", "id": "9:99", "fields": {"Anchored": true}}),
            json!({"kind": "remove", "id": "9:99"}),
            json!({"kind": "event", "id": "9:99", "event": "ChildAdded"}),
            json!({
                "kind": "attribute", "id": "9:99",
                "attribute_update": {"known": true, "name": "Health", "value": 3}
            }),
        ] {
            let msgs = translate(&decode(&action), &mut ids, &mut stats);
            assert!(msgs.is_empty());
        }
        assert_eq!(stats.dropped_unknown_id, 4);
    }

    #[test]
    fn attribute_gates_and_null_removal() {
        let mut ids = Ids::new();
        let instance = bound_parent(&mut ids);
        let mut stats = TranslateStats::default();
        // known != true: gated, as the live consumer refuses it.
        let gated = json!({
            "kind": "attribute", "id": "3:1",
            "attribute_update": {"known": false, "name": "Health", "value": 3}
        });
        assert!(translate(&decode(&gated), &mut ids, &mut stats).is_empty());
        assert_eq!(stats.dropped_gated, 1);
        // A present value writes.
        let write = json!({
            "kind": "attribute", "id": "3:1",
            "attribute_update": {"known": true, "name": "Health", "value": 3}
        });
        assert_eq!(
            translate(&decode(&write), &mut ids, &mut stats),
            vec![Msg::Attr {
                instance,
                key: "Health".to_owned(),
                value: OwnedValue::Float(3.0),
            }]
        );
        // Null removes, signalled with the Nil value.
        let remove = json!({
            "kind": "attribute", "id": "3:1",
            "attribute_update": {"known": true, "name": "Health", "value": null}
        });
        assert_eq!(
            translate(&decode(&remove), &mut ids, &mut stats),
            vec![Msg::Attr {
                instance,
                key: "Health".to_owned(),
                value: OwnedValue::Nil,
            }]
        );
        assert_eq!(stats.attributes, 2);
    }

    #[test]
    fn ref_values_resolve_through_the_id_map() {
        let mut ids = Ids::new();
        let target = ids.bind("3:5", ROOT_ID).0;
        let mut stats = TranslateStats::default();
        let create = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part"}
        });
        let child = translate(&decode(&create), &mut ids, &mut stats)
            .into_iter()
            .find_map(|m| match m {
                Msg::Tree { child, .. } => Some(child),
                _ => None,
            })
            .expect("create emits a tree");
        let set = json!({
            "kind": "set", "id": "3:2",
            "fields": {"Target": {"$ref": "3:5"}}
        });
        assert_eq!(
            translate(&decode(&set), &mut ids, &mut stats),
            vec![Msg::Prop {
                instance: child,
                name: "Target".to_owned(),
                value: OwnedValue::Instance(target),
                quiet: false,
            }]
        );
        let unbound = json!({
            "kind": "set", "id": "3:2",
            "fields": {"Target": {"$ref": "3:77"}}
        });
        assert!(translate(&decode(&unbound), &mut ids, &mut stats).is_empty());
        assert_eq!(stats.dropped_unbound_ref, 1);
    }

    #[test]
    fn unsupported_values_are_skipped_and_counted_per_value() {
        let mut ids = Ids::new();
        bound_parent(&mut ids);
        let mut stats = TranslateStats::default();
        let set = json!({
            "kind": "set", "id": "3:1",
            "fields": {"BrickThing": {"$brickcolor": 21}, "Anchored": true}
        });
        let msgs = translate(&decode(&set), &mut ids, &mut stats);
        // The supported field still applies; the typed-tag field is counted.
        assert_eq!(msgs.len(), 1);
        assert_eq!(stats.dropped_unsupported_value, 1);
        assert_eq!(stats.properties, 1);
    }

    #[test]
    fn batch_budget_consumes_at_most_budget_records() {
        let mut ids = Ids::new();
        let actions = vec![
            json!({
                "kind": "create", "id": "3:1",
                "node": {"class_name": "Part"}
            }),
            json!({"kind": "set", "id": "3:1", "fields": {"Anchored": true}}),
            json!({"kind": "remove", "id": "3:1"}),
        ];
        let (msgs, consumed, stats) = translate_batch(&actions, &mut ids, 2);
        assert_eq!(consumed, 2);
        assert_eq!(stats.actions, 2);
        assert_eq!(stats.removes, 0);
        assert!(!msgs.is_empty());
        assert_eq!(ids.len(), 1);
        // A zero budget consumes nothing, so a caller can park a burst.
        let (msgs, consumed, _) = translate_batch(&actions, &mut ids, 0);
        assert_eq!(consumed, 0);
        assert!(msgs.is_empty());
        // The remainder translates on the next frame.
        let (_, consumed, stats) = translate_batch(&actions[2..], &mut ids, 16);
        assert_eq!(consumed, 1);
        assert_eq!(stats.removes, 1);
        assert!(ids.is_empty());
    }

    #[test]
    fn owned_value_covers_the_untyped_subset() {
        assert_eq!(owned_value(&json!(null)), Ok(OwnedValue::Nil));
        assert_eq!(owned_value(&json!(true)), Ok(OwnedValue::Bool(true)));
        assert_eq!(owned_value(&json!(2.5)), Ok(OwnedValue::Float(2.5)));
        assert_eq!(
            owned_value(&json!("text")),
            Ok(OwnedValue::String("text".to_owned()))
        );
        assert_eq!(
            owned_value(&json!({"$vector2": [1, 2]})),
            Ok(OwnedValue::Vector2([1.0, 2.0]))
        );
        assert_eq!(
            owned_value(&json!({"$color3": [1, 0.5, 0]})),
            Ok(OwnedValue::Color3([1.0, 0.5, 0.0]))
        );
        assert_eq!(
            owned_value(&json!({"$string": "shared"})),
            Ok(OwnedValue::String("shared".to_owned()))
        );
        assert!(owned_value(&json!({"$ref": "3:5"})).is_err());
        assert!(owned_value(&json!([1, 2, 3])).is_err());
        assert!(owned_value(&json!({"$vector3": [1, 2]})).is_err());
    }

    #[test]
    fn malformed_and_unknown_records_are_counted_not_fatal() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        for action in [
            json!({"kind": "teleport", "id": "3:1"}),
            json!({"kind": "create", "id": "3:1"}),
            json!({"no_kind": true}),
        ] {
            assert!(translate(&decode(&action), &mut ids, &mut stats).is_empty());
        }
        assert_eq!(stats.dropped_malformed, 3);
        assert!(ids.is_empty());
    }

    fn tree_child(msgs: &[Msg]) -> InstanceId {
        msgs.iter()
            .find_map(|m| match m {
                Msg::Tree { child, .. } => Some(*child),
                _ => None,
            })
            .expect("create emits a tree")
    }

    fn parent_msgs(msgs: &[Msg]) -> Vec<Msg> {
        msgs.iter()
            .filter(|m| matches!(m, Msg::Parent { .. }))
            .cloned()
            .collect()
    }

    #[test]
    fn object_cframe_spellings_and_sequences_convert() {
        use rustudio_engine::rstack::OwnedValue as OV;
        // Basis selector (rotation_id 3): rove's matrix, row-major.
        let v = owned_value(&json!({
            "$cframe": {"position": [4, 5, 6], "rotation_id": 3}
        }))
        .expect("selector decodes");
        assert_eq!(
            v,
            OV::CFrame([1.0, 0.0, 0.0, 4.0, 0.0, 0.0, -1.0, 5.0, 0.0, 1.0, 0.0, 6.0])
        );
        // Packed identity quaternion, inline.
        let v = owned_value(&json!({
            "$cframe": {"position": [1, 2, 3], "rotation": "0000000000c0"}
        }))
        .expect("packed decodes");
        assert_eq!(
            v,
            OV::CFrame([1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 2.0, 0.0, 0.0, 1.0, 3.0])
        );
        // Untagged frame object (create node props / ISR spelling).
        let v = owned_value(&json!({"position": [7, 8, 9], "rotation_id": 2}))
            .expect("untagged frame decodes");
        assert_eq!(
            v,
            OV::CFrame([1.0, 0.0, 0.0, 7.0, 0.0, 1.0, 0.0, 8.0, 0.0, 0.0, 1.0, 9.0])
        );
        // ReplicationPV small-number selectors use the PAIRS table: 1 is
        // identity there (invalid in rotation_id space where 1 is a
        // parallel pair).
        let pv = owned_value_for(
            &json!({"position": [0, 0, 0], "rotation": 1}),
            Some("ReplicationPV"),
        )
        .expect("pv selector 1 is identity");
        assert_eq!(
            pv,
            OV::CFrame([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0])
        );
        assert!(owned_value(&json!({"position": [0, 0, 0], "rotation": 1})).is_err());
        // Sequences.
        let seq = owned_value(&json!({
            "$number_sequence": [
                {"$number_keypoint": [0, 1, 0]},
                {"$number_keypoint": [1, 2, 0]}
            ]
        }))
        .expect("number sequence converts");
        assert_eq!(
            seq,
            OV::NumberSequence(vec![(0.0, 1.0, 0.0), (1.0, 2.0, 0.0)])
        );
        let cseq = owned_value(&json!({
            "$color_sequence": [
                {"$color_keypoint": [0, {"$color3": [1, 0, 0]}]}
            ]
        }))
        .expect("color sequence converts");
        assert_eq!(cseq, OV::ColorSequence(vec![(0.0, [1.0, 0.0, 0.0])]));
        // Malformed sequence refused whole.
        assert!(owned_value(&json!({
            "$number_sequence": [{"$number_keypoint": [0, 1]}]
        }))
        .is_err());
        // Faces byte and enum number.
        assert_eq!(owned_value(&json!({"$faces": 63})).expect("faces"), OV::Faces(63));
        assert!(owned_value(&json!({"$faces": 255})).is_err(), "bit outside the six faces");
        assert_eq!(
            owned_value(&json!({"$enum": 5})).expect("enum"),
            OV::Enum(5)
        );
    }

    #[test]
    fn duplicate_create_with_a_different_class_applies_nothing() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let first = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part", "properties": {"Anchored": true}}
        });
        let msgs = translate(&decode(&first), &mut ids, &mut stats);
        let child = ids.lookup("3:2").expect("create binds the id");
        assert_eq!(ids.class_of(child), Some("Part"));
        assert!(msgs.iter().any(|m| matches!(m,
            Msg::Prop { name, value: OwnedValue::Bool(true), .. } if name == "Anchored")));
        // Duplicate create, SAME class: refreshes — Name rides as a Prop,
        // properties apply.
        let again = json!({
            "kind": "create", "id": "3:2",
            "node": {
                "class_name": "Part", "name": "Renamed",
                "properties": {"Anchored": false}
            }
        });
        let msgs = translate(&decode(&again), &mut ids, &mut stats);
        assert_eq!(stats.duplicate_creates, 1);
        assert!(
            msgs.iter().any(|m| matches!(m,
                Msg::Prop { instance, name, value: OwnedValue::String(s), .. }
                if *instance == child && name == "Name" && s == "Renamed")),
            "same-class duplicate refreshes Name: {msgs:?}"
        );
        assert!(
            msgs.iter().any(|m| matches!(m,
                Msg::Prop { name, value: OwnedValue::Bool(false), .. } if name == "Anchored")),
            "same-class duplicate refreshes props: {msgs:?}"
        );
        // Duplicate create, DIFFERENT class: counted, nothing applied.
        let other = json!({
            "kind": "create", "id": "3:2",
            "node": {
                "class_name": "MeshPart", "name": "Nope",
                "properties": {"Anchored": true}
            }
        });
        let msgs = translate(&decode(&other), &mut ids, &mut stats);
        assert_eq!(stats.duplicate_creates, 2);
        assert!(msgs.is_empty(), "class-changed duplicate applies nothing: {msgs:?}");
        assert_eq!(ids.class_of(child), Some("Part"), "recorded class unchanged");
    }

    #[test]
    fn child_before_parent_attaches_when_parent_arrives() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let child_create = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part", "parent": "3:1"}
        });
        let msgs = translate(&decode(&child_create), &mut ids, &mut stats);
        let child = tree_child(&msgs);
        // Parked at the root, edge recorded, not dropped.
        assert_eq!(ids.parent_of(child), Some(ROOT_ID));
        assert_eq!(ids.waiting_parent_of("3:2"), Some("3:1"));
        assert_eq!(ids.waiting_count(), 1);
        assert_eq!(stats.parent_waits, 1);
        assert_eq!(stats.parent_attached, 0);
        let parent_create = json!({
            "kind": "create", "id": "3:1",
            "node": {"class_name": "Folder"}
        });
        let msgs = translate(&decode(&parent_create), &mut ids, &mut stats);
        let parent = ids.lookup("3:1").expect("parent bound");
        assert_eq!(
            parent_msgs(&msgs),
            vec![Msg::Parent {
                instance: child,
                new_parent: parent
            }]
        );
        assert_eq!(ids.parent_of(child), Some(parent));
        assert_eq!(ids.waiting_count(), 0);
        assert_eq!(stats.parent_attached, 1);
    }

    #[test]
    fn grandchild_chain_attaches_as_each_parent_arrives() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        for action in [
            json!({
                "kind": "create", "id": "1:3",
                "node": {"class_name": "Part", "parent": "1:2"}
            }),
            json!({
                "kind": "create", "id": "1:2",
                "node": {"class_name": "Folder", "parent": "1:1"}
            }),
            json!({
                "kind": "create", "id": "1:1",
                "node": {"class_name": "Folder"}
            }),
        ] {
            translate(&decode(&action), &mut ids, &mut stats);
        }
        let grandparent = ids.lookup("1:1").expect("grandparent bound");
        let parent = ids.lookup("1:2").expect("parent bound");
        let child = ids.lookup("1:3").expect("child bound");
        assert_eq!(ids.parent_of(child), Some(parent));
        assert_eq!(ids.parent_of(parent), Some(grandparent));
        assert_eq!(ids.waiting_count(), 0);
        assert_eq!(stats.parent_waits, 2);
        assert_eq!(stats.parent_attached, 2);
    }

    #[test]
    fn set_parent_to_an_unbound_id_parks_then_attaches() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let a = ids.bind("3:1", ROOT_ID).0;
        let create = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part", "parent": "3:1"}
        });
        let b = tree_child(&translate(&decode(&create), &mut ids, &mut stats));
        let set = json!({"kind": "set", "id": "3:2", "fields": {"Parent": "3:9"}});
        let msgs = translate(&decode(&set), &mut ids, &mut stats);
        assert!(msgs.is_empty(), "a parked reparent emits nothing yet");
        assert_eq!(ids.parent_of(b), Some(a));
        assert_eq!(ids.waiting_parent_of("3:2"), Some("3:9"));
        assert_eq!(stats.parent_waits, 1);
        let create9 = json!({
            "kind": "create", "id": "3:9",
            "node": {"class_name": "Folder"}
        });
        let msgs = translate(&decode(&create9), &mut ids, &mut stats);
        let nine = ids.lookup("3:9").expect("bound");
        assert_eq!(
            parent_msgs(&msgs),
            vec![Msg::Parent {
                instance: b,
                new_parent: nine
            }]
        );
        assert_eq!(ids.parent_of(b), Some(nine));
        assert_eq!(stats.parent_attached, 1);
    }

    #[test]
    fn detach_clears_the_parked_edge() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let create = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part", "parent": "3:1"}
        });
        let child = tree_child(&translate(&decode(&create), &mut ids, &mut stats));
        assert_eq!(ids.waiting_count(), 1);
        let detach = json!({"kind": "set", "id": "3:2", "fields": {"Parent": null}});
        let msgs = translate(&decode(&detach), &mut ids, &mut stats);
        assert_eq!(
            msgs,
            vec![Msg::Parent {
                instance: child,
                new_parent: ROOT_ID
            }]
        );
        assert_eq!(ids.waiting_count(), 0);
        let parent_create = json!({
            "kind": "create", "id": "3:1",
            "node": {"class_name": "Folder"}
        });
        let msgs = translate(&decode(&parent_create), &mut ids, &mut stats);
        assert!(parent_msgs(&msgs).is_empty(), "a detached child stays detached");
        assert_eq!(ids.parent_of(child), Some(ROOT_ID));
    }

    #[test]
    fn cycle_through_a_parked_edge_is_refused_on_attach() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let create_x = json!({
            "kind": "create", "id": "3:1",
            "node": {"class_name": "Folder", "parent": "3:2"}
        });
        let x = tree_child(&translate(&decode(&create_x), &mut ids, &mut stats));
        let create_y = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Folder", "parent": "3:1"}
        });
        let msgs = translate(&decode(&create_y), &mut ids, &mut stats);
        let y = ids.lookup("3:2").expect("y bound");
        assert!(parent_msgs(&msgs).is_empty(), "the cycle attach emits nothing");
        assert_eq!(stats.dropped_cycle, 1);
        assert_eq!(ids.parent_of(y), Some(x));
        assert_eq!(ids.parent_of(x), Some(ROOT_ID));
        assert_eq!(ids.waiting_count(), 0);
    }

    #[test]
    fn cycle_on_set_is_refused_and_counted() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let a = ids.bind("3:1", ROOT_ID).0;
        let create = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part", "parent": "3:1"}
        });
        translate(&decode(&create), &mut ids, &mut stats);
        let set = json!({"kind": "set", "id": "3:1", "fields": {"Parent": "3:2"}});
        let msgs = translate(&decode(&set), &mut ids, &mut stats);
        assert!(msgs.is_empty());
        assert_eq!(stats.dropped_cycle, 1);
        assert_eq!(ids.parent_of(a), Some(ROOT_ID));
    }

    #[test]
    fn removing_a_parked_child_prevents_resurrection() {
        let mut ids = Ids::new();
        let mut stats = TranslateStats::default();
        let create = json!({
            "kind": "create", "id": "3:2",
            "node": {"class_name": "Part", "parent": "3:1"}
        });
        let child = tree_child(&translate(&decode(&create), &mut ids, &mut stats));
        assert_eq!(ids.waiting_count(), 1);
        let remove = json!({"kind": "remove", "id": "3:2"});
        assert_eq!(
            translate(&decode(&remove), &mut ids, &mut stats),
            vec![Msg::Destroy { instance: child }]
        );
        assert_eq!(ids.waiting_count(), 0);
        let parent_create = json!({
            "kind": "create", "id": "3:1",
            "node": {"class_name": "Folder"}
        });
        let msgs = translate(&decode(&parent_create), &mut ids, &mut stats);
        assert!(parent_msgs(&msgs).is_empty());
    }

    #[test]
    fn typed_tags_convert_to_owned_values() {
        assert_eq!(
            owned_value(&json!({"$brickcolor": 21})),
            Ok(OwnedValue::BrickColor(21))
        );
        assert!(owned_value(&json!({"$brickcolor": 70000})).is_err());
        assert_eq!(
            owned_value(&json!({"$color3uint8": [1.0, 0.5, 0]})),
            Ok(OwnedValue::Color3uint8([255, 128, 0]))
        );
        assert_eq!(
            owned_value(&json!({"$bytes_hex": "deadbeef"})),
            Ok(OwnedValue::Bytes(vec![0xDE, 0xAD, 0xBE, 0xEF]))
        );
        assert!(owned_value(&json!({"$bytes_hex": "xyz"})).is_err());
        assert_eq!(
            owned_value(&json!({"$udim": [0.5, 10]})),
            Ok(OwnedValue::Udim {
                scale: 0.5,
                offset: 10
            })
        );
        assert_eq!(
            owned_value(&json!({"$udim": {"scale": 0.5, "offset": 10}})),
            Ok(OwnedValue::Udim {
                scale: 0.5,
                offset: 10
            })
        );
        assert_eq!(
            owned_value(&json!({"$udim2": [{"$udim": [1, 2]}, {"scale": 0, "offset": 3}]})),
            Ok(OwnedValue::Udim2 {
                x_scale: 1.0,
                x_offset: 2,
                y_scale: 0.0,
                y_offset: 3,
            })
        );
        assert_eq!(
            owned_value(&json!({"$rect": [[0, 0], [10, 20]]})),
            Ok(OwnedValue::Rect {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 10.0,
                max_y: 20.0,
            })
        );
        assert_eq!(
            owned_value(&json!({"$rect": [1, 2, 3, 4]})),
            Ok(OwnedValue::Rect {
                min_x: 1.0,
                min_y: 2.0,
                max_x: 3.0,
                max_y: 4.0,
            })
        );
        assert_eq!(
            owned_value(&json!({"$ray": [{"$vector3": [1, 2, 3]}, {"$vector3": [0, 1, 0]}]})),
            Ok(OwnedValue::Ray {
                origin: [1.0, 2.0, 3.0],
                direction: [0.0, 1.0, 0.0],
            })
        );
        assert_eq!(
            owned_value(&json!({"$axes": 5})),
            Ok(OwnedValue::Axes(5))
        );
        assert!(owned_value(&json!({"$axes": 8})).is_err());
        assert_eq!(
            owned_value(&json!({"$number_range": [1, 9]})),
            Ok(OwnedValue::NumberRange {
                min: 1.0,
                max: 9.0
            })
        );
    }
}

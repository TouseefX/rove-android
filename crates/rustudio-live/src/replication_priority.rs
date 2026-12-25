//! Replication prioritisation and pre-serialised replication data.
//!
//! Both halves of this module exist in Roblox's client, by name, in the
//! `0.751.0.7511587` binary's own string table (read out of
//! `RobloxPlayer-arm64-0.751.0.7511587.i64`, see
//! `roblox-0751-parallelism-re.md`):
//!
//! | here | Roblox `0.751` |
//! |---|---|
//! | [`DefaultReplicationPrioritizer`] | `DefaultReplicationPrioritizer`, `RbxInstanceReplicationPrioritizer`, `IReplicationObjPrioritizer` |
//! | [`PreserializedReplicationCache`] | `PreserializedReplicationCache`, `ReplicationDataPreBlob`, `PerReplicatorCacheState` |
//! | [`ParallelTaskDispatcher`] | `ParallelTaskDispatcher`, `ParallelManager`, `aParalleltaskqu…`, `aIsrparallelwor…` |
//!
//! # Why they matter here
//!
//! `rustudio` drained its worker→editor queue **FIFO** and, under pressure,
//! *dropped* batches (`live_world.rs`'s five-tier shedding) — so a slow frame
//! lost world state rather than deferring it. Roblox does the opposite: it
//! prioritises *what* replicates first, and it pre-serialises replication data
//! so a resend is a copy instead of a re-encode.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

// ---------------------------------------------------------------------------
// Prioritisation
// ---------------------------------------------------------------------------

/// How soon a replicated action should be applied.
///
/// Roblox's prioritizer works at **instance** granularity: the local player, the
/// local character and the things a script is about to read go first, and scenery
/// goes last. These bands are this client's spelling of that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReplicationPriority {
    /// Anything the local player's own game state depends on this frame:
    /// `Players`/`Player` for us, our character, its `Humanoid`, our camera,
    /// and any remote call — a dropped remote stalls a script.
    Critical,
    /// The local player's belongings and the scripts that run with them:
    /// `LocalScript`, `ModuleScript`, `Tool`, `Backpack`, `PlayerGui`.
    High,
    /// The ordinary world: parts, models, lighting, terrain.
    Normal,
    /// Effects, decorations and anything a frame can be late for without a
    /// script noticing: `ParticleEmitter`, `Decal`, `Texture`, `Sound`.
    Low,
}

/// Classes Roblox's own replication treats as needing to be there *now*.
///
/// The list is derived from what `rustudio`'s live client actually blocks on
/// (`live_remote.rs`, `join_window.rs`'s character/local-player waits), not
/// guessed: a missing entry here only costs ordering, never correctness.
const CRITICAL_CLASSES: [&str; 12] = [
    "Players",
    "Player",
    "Humanoid",
    "HumanoidRootPart",
    "Camera",
    "RemoteEvent",
    "RemoteFunction",
    "UnreliableRemoteEvent",
    "DataModel",
    "Workspace",
    "ReplicatedFirst",
    "ReplicatedStorage",
];

const HIGH_CLASSES: [&str; 8] = [
    "LocalScript",
    "ModuleScript",
    "Script",
    "Tool",
    "Backpack",
    "PlayerGui",
    "StarterPlayerScripts",
    "StarterCharacterScripts",
];

const LOW_CLASSES: [&str; 10] = [
    "ParticleEmitter",
    "Trail",
    "Beam",
    "Fire",
    "Smoke",
    "Sparkles",
    "Explosion",
    "Decal",
    "Texture",
    "Sound",
];

/// Properties whose arrival unblocks something, whatever the class is.
const CRITICAL_PROPERTIES: [&str; 6] = [
    "Character",
    "Team",
    "Health",
    "GameplayPaused",
    "PrimaryPart",
    "ReplicationFocus",
];

/// Roblox's `DefaultReplicationPrioritizer`, as this client can express it.
///
/// Pure and cheap: one pass over the action array, no allocation per action
/// beyond the returned ordering. It never changes *what* is applied, only the
/// order — and it guarantees that for any one instance the wire order of its
/// actions is preserved, so a `set` can never overtake its `create`.
#[derive(Debug, Default)]
pub struct DefaultReplicationPrioritizer {
    /// Ids the caller knows are "ours": the local player, its character, the
    /// current camera. Roblox learns these from the server's ownership
    /// assignment (`NetworkOwnerJob`); here the join tells us.
    hot_ids: FxHashSet<String>,
    /// Statistics, so the overlay can say what the prioritizer did.
    reordered: usize,
}

impl DefaultReplicationPrioritizer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tell the prioritizer which rove ids belong to the local player's own
    /// state. Cheap to call repeatedly; the set is replaced, not merged.
    pub fn set_hot_ids<I: IntoIterator<Item = String>>(&mut self, ids: I) {
        self.hot_ids.clear();
        self.hot_ids.extend(ids);
    }

    /// Add one hot id (the local player arriving, the character spawning).
    pub fn add_hot_id(&mut self, id: impl Into<String>) {
        self.hot_ids.insert(id.into());
    }

    /// How many actions this prioritizer has moved out of wire order.
    pub fn reordered(&self) -> usize {
        self.reordered
    }

    /// The band one action falls in.
    pub fn priority_of(&self, action: &Value) -> ReplicationPriority {
        let kind = action.get("kind").and_then(Value::as_str);
        let id = action.get("id").and_then(Value::as_str);

        // A remote call is never late: a script is waiting on it.
        if matches!(kind, Some("event")) {
            return ReplicationPriority::Critical;
        }
        if let Some(id) = id {
            if self.hot_ids.contains(id) {
                return ReplicationPriority::Critical;
            }
        }
        // Class of the created node, when the action names one.
        let class = action
            .get("node")
            .and_then(|n| n.get("class_name"))
            .and_then(Value::as_str);
        if let Some(class) = class {
            if CRITICAL_CLASSES.contains(&class) {
                return ReplicationPriority::Critical;
            }
            if HIGH_CLASSES.contains(&class) {
                return ReplicationPriority::High;
            }
            if LOW_CLASSES.contains(&class) {
                return ReplicationPriority::Low;
            }
        }
        // A property write that unblocks something outranks its class.
        if let Some(fields) = action.get("fields").and_then(Value::as_object) {
            for name in CRITICAL_PROPERTIES {
                if fields.contains_key(name) {
                    return ReplicationPriority::Critical;
                }
            }
        }
        // A removal frees memory and unblocks `Destroying` waiters.
        if matches!(kind, Some("remove")) {
            return ReplicationPriority::High;
        }
        ReplicationPriority::Normal
    }

    /// Reorder `actions` by priority, **preserving wire order within each
    /// instance and within each band**.
    ///
    /// The guarantee that matters: for any single `id`, the relative order of
    /// every action naming that id is exactly as it arrived. So a `create`
    /// always precedes its own `set`s, and a `set` never overtakes the `create`
    /// that makes its target. Only whole instances move relative to each other.
    ///
    /// This is why the sort is by *instance group* rather than by action: an
    /// action-level stable sort by priority could lift a `set` on instance X
    /// above the `create` of X if the two fell in different bands.
    pub fn prioritize(&mut self, actions: &mut Vec<Value>) {
        if actions.len() < 2 {
            return;
        }
        // Pass 1: the highest priority any action on this id needs.
        let mut by_id: FxHashMap<&str, ReplicationPriority> =
            FxHashMap::with_capacity_and_hasher(actions.len(), Default::default());
        let mut own: Vec<ReplicationPriority> = Vec::with_capacity(actions.len());
        for action in actions.iter() {
            let p = self.priority_of(action);
            own.push(p);
            if let Some(id) = action.get("id").and_then(Value::as_str) {
                by_id
                    .entry(id)
                    .and_modify(|slot| {
                        if p < *slot {
                            *slot = p;
                        }
                    })
                    .or_insert(p);
            }
        }
        // Pass 2: each action takes the best priority its id needs, so an
        // instance's `create` is lifted with its `set`s and the group moves as
        // one. Actions with no id keep their own band.
        let effective: Vec<ReplicationPriority> = actions
            .iter()
            .zip(own.iter())
            .map(|(action, &p)| {
                action
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| by_id.get(id).copied())
                    .map_or(p, |best| best.min(p))
            })
            .collect();
        // Pass 3: stable sort by effective band. `sort_by_key` is stable, so
        // equal bands keep wire order and an instance's actions stay in order.
        let before: Vec<ReplicationPriority> = own.clone();
        let mut order: Vec<usize> = (0..actions.len()).collect();
        order.sort_by_key(|&i| effective[i]);
        let moved = order
            .iter()
            .enumerate()
            .filter(|(new, &old)| *new != old && before[*new] != effective[old])
            .count();
        // Only rewrite when the order actually changed.
        if order.iter().enumerate().any(|(new, &old)| new != old) {
            let mut slots: Vec<Option<Value>> = actions.drain(..).map(Some).collect();
            actions.reserve(order.len());
            for i in order {
                if let Some(v) = slots[i].take() {
                    actions.push(v);
                }
            }
            self.reordered += moved;
        }
    }

    /// Split `actions` into priority bands, preserving order inside each.
    /// Used by the bounded replay pass so a frame's budget is spent on the
    /// things a script is waiting for first.
    pub fn bands(&self, actions: &[Value]) -> [Vec<usize>; 4] {
        let mut out: [Vec<usize>; 4] = Default::default();
        for (i, action) in actions.iter().enumerate() {
            let band = match self.priority_of(action) {
                ReplicationPriority::Critical => 0,
                ReplicationPriority::High => 1,
                ReplicationPriority::Normal => 2,
                ReplicationPriority::Low => 3,
            };
            out[band].push(i);
        }
        out
    }
}

// ---------------------------------------------------------------------------
// Pre-serialised replication data
// ---------------------------------------------------------------------------

/// A cache of already-decoded replication payloads.
///
/// Roblox's `PreserializedReplicationCache` / `ReplicationDataPreBlob` /
/// `PerReplicatorCacheState`. The payload this client decodes over and over is
/// `AttributesReplicate`: `Live::set` skips it as a property and decodes it
/// separately, `inject_raw_attribute_blobs` decodes it *again* on the worker,
/// and the same blob is re-sent for an instance on every update. Decoding is a
/// full walk of the blob; caching it by content hash turns the repeats into a
/// hash lookup.
#[derive(Debug, Default)]
pub struct PreserializedReplicationCache {
    /// content hash -> decoded snapshot
    decoded: FxHashMap<u64, serde_json::Map<String, Value>>,
    /// Content hashes in insertion order, for eviction.
    order: Vec<u64>,
    hits: u64,
    misses: u64,
    /// Distinct blobs the cache holds, and how many it has been asked for.
    cap: usize,
}

/// Blobs held before the oldest is dropped. An initial join carries one
/// attribute blob per instance that has attributes; this holds the working set
/// without growing with the world.
const PREBLOB_CAP: usize = 8192;

impl PreserializedReplicationCache {
    pub fn new() -> Self {
        Self {
            decoded: FxHashMap::default(),
            order: Vec::new(),
            hits: 0,
            misses: 0,
            cap: PREBLOB_CAP,
        }
    }

    /// Cache hits and misses since construction — the number that says whether
    /// this is earning its keep.
    pub fn stats(&self) -> (u64, u64) {
        (self.hits, self.misses)
    }

    pub fn len(&self) -> usize {
        self.decoded.len()
    }

    pub fn is_empty(&self) -> bool {
        self.decoded.is_empty()
    }

    /// A content hash for a blob. Uses `serde_json`'s own serialisation, which
    /// is canonical for `Value` (the workspace builds it with `preserve_order`,
    /// so key order is stable and equal blobs hash equally).
    pub fn content_hash(blob: &Value) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        // Hashing the serialised form rather than walking the tree keeps this
        // correct for nested objects and cheap for the common small blob.
        match serde_json::to_vec(blob) {
            Ok(bytes) => bytes.hash(&mut hasher),
            Err(_) => 0u8.hash(&mut hasher),
        }
        hasher.finish()
    }

    /// Decode `blob` through `decode`, memoised by content.
    ///
    /// `decode` is only called on a miss, and its result is shared. The caller
    /// gets a clone of the cached map, which is much cheaper than re-decoding
    /// the blob.
    pub fn decode_attributes<F>(
        &mut self,
        blob: &Value,
        decode: F,
    ) -> serde_json::Map<String, Value>
    where
        F: FnOnce(&Value) -> serde_json::Map<String, Value>,
    {
        let key = Self::content_hash(blob);
        if let Some(hit) = self.decoded.get(&key) {
            self.hits += 1;
            return hit.clone();
        }
        self.misses += 1;
        let decoded = decode(blob);
        if self.decoded.len() >= self.cap {
            // Drop the oldest half in one go rather than one per insert.
            let drop_n = self.cap / 2;
            for old in self.order.drain(..drop_n.min(self.order.len())) {
                self.decoded.remove(&old);
            }
        }
        self.decoded.insert(key, decoded.clone());
        self.order.push(key);
        decoded
    }

    /// True when a blob's decoded form is already held.
    pub fn contains(&self, blob: &Value) -> bool {
        self.decoded.contains_key(&Self::content_hash(blob))
    }

    pub fn clear(&mut self) {
        self.decoded.clear();
        self.order.clear();
    }
}

/// A per-instance "what did we already send" table — Roblox's
/// `PerReplicatorCacheState`.
///
/// A server re-sends the same property values; a client that recognises the
/// repeat can skip the write and, more importantly, skip the signal it would
/// otherwise fire. Bounded and instance-scoped.
#[derive(Debug, Default)]
pub struct PerReplicatorCacheState {
    /// (rove id, property) -> hash of the last value written.
    last: FxHashMap<(String, String), u64>,
    cap: usize,
    repeats: u64,
}

const PER_REPLICATOR_CAP: usize = 16384;

impl PerReplicatorCacheState {
    pub fn new() -> Self {
        Self {
            last: FxHashMap::default(),
            cap: PER_REPLICATOR_CAP,
            repeats: 0,
        }
    }

    /// How many writes were recognised as repeats.
    pub fn repeats(&self) -> u64 {
        self.repeats
    }

    /// Record a write. Returns `true` when this exact value was already the
    /// last one written for this `(id, property)` — i.e. the write is a repeat.
    pub fn note(&mut self, id: &str, property: &str, value: &Value) -> bool {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        match serde_json::to_vec(value) {
            Ok(bytes) => bytes.hash(&mut hasher),
            Err(_) => return false,
        }
        let hash = hasher.finish();
        let key = (id.to_owned(), property.to_owned());
        if let Some(&previous) = self.last.get(&key) {
            if previous == hash {
                self.repeats += 1;
                return true;
            }
        }
        if self.last.len() >= self.cap {
            self.last.clear();
        }
        self.last.insert(key, hash);
        false
    }

    /// Forget everything about one instance (it was removed).
    pub fn forget(&mut self, id: &str) {
        self.last.retain(|(owner, _), _| owner != id);
    }

    pub fn clear(&mut self) {
        self.last.clear();
    }
}

// ---------------------------------------------------------------------------
// Parallel work
// ---------------------------------------------------------------------------

/// Roblox's `ParallelTaskDispatcher` / `aIsrparallelwor…`, in the one form this
/// crate can use without a new dependency: a scoped fan-out over `std::thread`.
///
/// `rustudio` applied every replicated action on one core, and Roblox's client
/// has a parallel ISR step and a parallel receive job. The work that is safe to
/// split here is **decoding** — `received_attributes::snapshot` is pure, and each
/// action's attribute blob is independent of every other action — so this fans
/// that out across cores and nothing else. Ordering of the action array is
/// untouched: results are written back by index.
pub struct ParallelTaskDispatcher {
    /// Threads the last fan-out used.
    last_threads: usize,
    /// Items the last fan-out processed.
    last_items: usize,
}

/// Below this many items a fan-out costs more than it saves.
const PARALLEL_MIN_ITEMS: usize = 512;
/// Never start more than this many threads: the sandbox this ships into is a
/// phone, and the workspace's own build host has two cores.
const PARALLEL_MAX_THREADS: usize = 4;

impl Default for ParallelTaskDispatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl ParallelTaskDispatcher {
    pub fn new() -> Self {
        Self {
            last_threads: 0,
            last_items: 0,
        }
    }

    /// `(threads, items)` of the last `map` call, for the overlay.
    pub fn last_fanout(&self) -> (usize, usize) {
        (self.last_threads, self.last_items)
    }

    /// `fanned_out`: true when the last call actually used more than one thread.
    pub fn last_was_parallel(&self) -> bool {
        self.last_threads > 1
    }

    /// Compute `f(item)` for every item, in parallel when that is worthwhile.
    ///
    /// Returns the results **in input order**. `f` must be pure — it runs on
    /// another thread — and the closure is shared, so it must be `Sync`.
    /// Falls back to a plain map for small inputs, on one core, or if a thread
    /// cannot be spawned.
    pub fn map<T, R, F>(&mut self, items: &[T], f: F) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T) -> R + Sync,
    {
        self.last_items = items.len();
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        let threads = cores.min(PARALLEL_MAX_THREADS);
        if items.len() < PARALLEL_MIN_ITEMS || threads < 2 {
            self.last_threads = 1;
            return items.iter().map(|item| f(item)).collect();
        }
        let chunk = items.len().div_ceil(threads);
        let mut out: Vec<R> = Vec::with_capacity(items.len());
        let mut used = 0usize;
        // `std::thread::scope` borrows the input, so nothing is copied and no
        // `'static` bound is needed. Each worker writes its own slice of the
        // result through its own `Vec`, and they are concatenated in order.
        let mut parts: Vec<Vec<R>> = Vec::with_capacity(threads);
        std::thread::scope(|scope| {
            let mut handles = Vec::with_capacity(threads);
            for slice in items.chunks(chunk) {
                used += 1;
                let f = &f;
                handles.push(scope.spawn(move || slice.iter().map(f).collect::<Vec<R>>()));
            }
            for handle in handles {
                match handle.join() {
                    Ok(part) => parts.push(part),
                    // A panicking worker must not take the frame down: fall back
                    // to serial for what is missing, below.
                    Err(_) => parts.push(Vec::new()),
                }
            }
        });
        if parts.len() == used {
            for part in parts {
                out.extend(part);
            }
        }
        if out.len() != items.len() {
            // Something went wrong in a worker. Redo serially — correct and
            // slower beats fast and wrong.
            self.last_threads = 1;
            return items.iter().map(|item| f(item)).collect();
        }
        self.last_threads = used;
        out
    }

    /// How many threads this would use for `items` right now.
    pub fn would_use(&self, items: usize) -> usize {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
        if items < PARALLEL_MIN_ITEMS {
            1
        } else {
            cores.min(PARALLEL_MAX_THREADS)
        }
    }
}

/// How urgent one replayed `LiveChange` is — Roblox's prioritizer applied to the
/// signal-replay backlog rather than the wire actions.
///
/// The replay pass has a fixed budget per frame (`replay_budget_for_age`), so
/// *which* changes are replayed inside that budget decides what a script notices
/// this frame. Health, script code and team membership are what a game reacts to;
/// a part's colour is not.
pub fn change_priority(change: &crate::live::LiveChange) -> ReplicationPriority {
    use crate::live::LiveChange;
    match change {
        // A script that just got its code has to start this frame.
        LiveChange::ScriptCode { .. } => ReplicationPriority::Critical,
        // A death/respawn is a gameplay transition.
        LiveChange::Health { .. } => ReplicationPriority::Critical,
        LiveChange::TeamMembership { .. } => ReplicationPriority::Critical,
        // A new instance or a removal changes the tree a script iterates.
        LiveChange::Created { .. } => ReplicationPriority::High,
        LiveChange::Removed { .. } => ReplicationPriority::High,
        LiveChange::Reparented { .. } => ReplicationPriority::High,
        // A property or attribute write is what `Changed` listeners read.
        LiveChange::Property { .. } => ReplicationPriority::Normal,
        LiveChange::Attribute { .. } => ReplicationPriority::Normal,
    }
}

/// Split a replay backlog into priority bands, preserving order inside each.
pub fn replay_bands(changes: &[crate::live::LiveChange]) -> [Vec<usize>; 4] {
    let mut out: [Vec<usize>; 4] = Default::default();
    for (i, change) in changes.iter().enumerate() {
        let band = match change_priority(change) {
            ReplicationPriority::Critical => 0,
            ReplicationPriority::High => 1,
            ReplicationPriority::Normal => 2,
            ReplicationPriority::Low => 3,
        };
        out[band].push(i);
    }
    out
}

/// Convenience: hash a `Value` the way the caches here do.
pub fn value_hash(value: &Value) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match serde_json::to_vec(value) {
        Ok(bytes) => bytes.hash(&mut hasher),
        Err(_) => 0u8.hash(&mut hasher),
    }
    hasher.finish()
}

/// Unused import guard: `HashMap` is used by callers that build their own.
#[allow(dead_code)]
fn _hashmap_witness() -> HashMap<u8, u8> {
    HashMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn create(id: &str, class: &str) -> Value {
        json!({"kind":"create","id":id,"node":{"id":id,"class_name":class,"properties":{}}})
    }
    fn set(id: &str, fields: Value) -> Value {
        json!({"kind":"set","id":id,"fields":fields})
    }

    #[test]
    fn local_player_and_character_go_first() {
        let mut p = DefaultReplicationPrioritizer::new();
        let mut actions = vec![
            create("9:1", "ParticleEmitter"),
            create("9:2", "Part"),
            create("9:3", "Player"),
        ];
        p.prioritize(&mut actions);
        assert_eq!(actions[0]["id"], json!("9:3"), "Player must be first");
        assert_eq!(actions[2]["id"], json!("9:1"), "the effect must be last");
    }

    #[test]
    fn a_set_never_overtakes_its_own_create() {
        let mut p = DefaultReplicationPrioritizer::new();
        // The set names a critical property and would outrank a plain create if
        // actions were sorted individually.
        let mut actions = vec![
            create("9:1", "Part"),
            set("9:1", json!({"Character": {"$ref": "9:2"}})),
            create("9:2", "Model"),
        ];
        p.prioritize(&mut actions);
        let create_pos = actions.iter().position(|a| a["kind"] == json!("create") && a["id"] == json!("9:1")).unwrap();
        let set_pos = actions.iter().position(|a| a["kind"] == json!("set") && a["id"] == json!("9:1")).unwrap();
        assert!(create_pos < set_pos, "create must stay before its set");
    }

    #[test]
    fn hot_ids_outrank_ordinary_world() {
        let mut p = DefaultReplicationPrioritizer::new();
        p.add_hot_id("1:1");
        // A plain Part would be Normal; the same id, marked hot, is Critical and
        // must move ahead of another Part. (A `Player` is Critical too, so it
        // would tie and the stable sort would keep wire order — that is correct,
        // which is why this test uses ordinary parts.)
        let mut actions = vec![create("9:9", "Part"), create("1:1", "Part")];
        p.prioritize(&mut actions);
        assert_eq!(actions[0]["id"], json!("1:1"), "the hot id goes first");
    }

    #[test]
    fn hot_ids_tie_with_a_player_and_keep_wire_order() {
        let mut p = DefaultReplicationPrioritizer::new();
        p.add_hot_id("1:1");
        let mut actions = vec![create("9:9", "Player"), create("1:1", "Part")];
        p.prioritize(&mut actions);
        // Both Critical: the sort is stable, so nothing moves. This is the
        // documented behaviour, not an accident.
        assert_eq!(actions[0]["id"], json!("9:9"));
        assert_eq!(p.reordered(), 0);
    }

    #[test]
    fn ordering_is_stable_within_a_band() {
        let mut p = DefaultReplicationPrioritizer::new();
        let mut actions = vec![create("9:1", "Part"), create("9:2", "Part"), create("9:3", "Part")];
        p.prioritize(&mut actions);
        let ids: Vec<_> = actions.iter().map(|a| a["id"].clone()).collect();
        assert_eq!(ids, vec![json!("9:1"), json!("9:2"), json!("9:3")]);
        assert_eq!(p.reordered(), 0, "nothing needed moving");
    }

    #[test]
    fn empty_and_single_action_are_no_ops() {
        let mut p = DefaultReplicationPrioritizer::new();
        let mut empty: Vec<Value> = Vec::new();
        p.prioritize(&mut empty);
        assert!(empty.is_empty());
        let mut one = vec![create("9:1", "Part")];
        p.prioritize(&mut one);
        assert_eq!(one.len(), 1);
    }

    #[test]
    fn preserialized_cache_decodes_once_per_blob() {
        let mut cache = PreserializedReplicationCache::new();
        let blob = json!({"__attributes": {"Health": 100}});
        let mut calls = 0;
        for _ in 0..5 {
            let out = cache.decode_attributes(&blob, |_| {
                calls += 1;
                let mut m = serde_json::Map::new();
                m.insert("attributes_known".to_owned(), Value::Bool(true));
                m
            });
            assert_eq!(out.get("attributes_known"), Some(&Value::Bool(true)));
        }
        assert_eq!(calls, 1, "the blob must be decoded once, not five times");
        assert_eq!(cache.stats(), (4, 1));
    }

    #[test]
    fn per_replicator_state_detects_a_repeat() {
        let mut state = PerReplicatorCacheState::new();
        let v = json!(100);
        assert!(!state.note("1:1", "Health", &v), "first write is not a repeat");
        assert!(state.note("1:1", "Health", &v), "the same value again is");
        assert!(!state.note("1:1", "Health", &json!(50)), "a new value is not");
        assert_eq!(state.repeats(), 1);
        state.forget("1:1");
        assert!(!state.note("1:1", "Health", &json!(50)), "forgetting clears the memory");
    }

    #[test]
    fn parallel_map_preserves_order() {
        let mut d = ParallelTaskDispatcher::new();
        let items: Vec<u64> = (0..2000u64).collect();
        let out = d.map(&items, |n| n * 2);
        assert_eq!(out.len(), items.len());
        assert!(out.iter().enumerate().all(|(i, &v)| v == (i as u64) * 2));
    }

    #[test]
    fn parallel_map_is_serial_for_small_input() {
        let mut d = ParallelTaskDispatcher::new();
        let items: Vec<u64> = (0..10u64).collect();
        let out = d.map(&items, |n| n + 1);
        assert_eq!(out.len(), 10);
        assert!(!d.last_was_parallel(), "ten items must not fan out");
    }

    #[test]
    fn bands_partition_every_action() {
        let p = DefaultReplicationPrioritizer::new();
        let actions = vec![create("9:1", "Player"), create("9:2", "Part"), create("9:3", "Sound")];
        let bands = p.bands(&actions);
        let total: usize = bands.iter().map(Vec::len).sum();
        assert_eq!(total, actions.len());
        assert_eq!(bands[0], vec![0], "Player is critical");
        assert_eq!(bands[3], vec![2], "Sound is low");
    }
}

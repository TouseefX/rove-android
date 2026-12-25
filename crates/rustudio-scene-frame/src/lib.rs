//! Scene extraction (design §4.2): pull-based, version-keyed frame snapshots.
//!
//! The load-bearing path out of the engine's DOM toward rendering is not a
//! delta journal mirrored from r-engine's recorder (`LiveDeltaFrame` is an
//! optional optimization shaped for r-object). Instead the consumer pulls a
//! frame snapshot from the DOM, keyed on the DOM's own change versions — all
//! pub in r-engine's `dom.rs`: per-instance `version` / `child_version`, and
//! the globals `structure_version`, `write_version`, `direct_version`,
//! `name_version`.
//!
//! This crate owns that contract as owned, plain data (§4.3): [`SceneFrame`]
//! is the snapshot that crosses the thread boundary toward rustudio-render,
//! and [`SceneExtractor`] is the pull logic — walk the [`DomView`] once per
//! change, reuse the cached frame while every global version stands still,
//! and report exactly which nodes changed or disappeared. The `DomView`
//! trait is the only seam to a concrete DOM: the spike host implements it
//! over the real r-engine `State` (world transforms via r-engine's pub
//! `world_cframe` / `transformed_world_cframe`), and rustudio-render's
//! traversal retarget (§4.2's second step) consumes the same frames.
//!
//! Node ids are opaque `u64`s minted by the `DomView` implementation: the
//! extractor never invents or reinterprets them. The r-engine view packs
//! `(generation, index)`; a fake DOM in tests uses plain serials.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// One instance's change versions: bumped on its own property / attribute /
/// tag changes (`version`) and on child-list changes (`child_version`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeVersions {
    /// Bumped on every own property / attribute / tag change.
    pub version: u32,
    /// Bumped when the child list changes.
    pub child_version: u32,
}

/// The DOM-wide change counters a consumer keys its cache on (§4.2).
///
/// A frame may be reused untouched only while all four stand still: any
/// property write moves `write`, any parent change moves `structure`, any
/// direct mutation bypassing the normal store moves `direct`, and any
/// rename moves `name`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneVersions {
    /// Bumped on every parent change anywhere.
    pub structure: u64,
    /// Bumped on every property / attribute / tag change anywhere.
    pub write: u64,
    /// Bumped on direct mutations that bypass the normal property store.
    pub direct: u64,
    /// Bumped on every name change anywhere.
    pub name: u32,
}

/// One extracted instance: its identity, place in the tree, world transform
/// and the BasePart look properties the renderer reads first. Everything is
/// owned plain data (§4.3) — no engine handles survive the extraction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractedNode {
    /// The view's opaque node id.
    pub id: u64,
    /// The parent node id; `None` only for nodes outside the extracted tree.
    pub parent: Option<u64>,
    /// The instance's class name (`"Part"`, `"Folder"`, …).
    pub class: String,
    /// The instance's effective name.
    pub name: String,
    /// The node's versions at extraction time.
    pub versions: NodeVersions,
    /// World CFrame as 12 `f32`: position (`x, y, z`) then the rotation as
    /// three row-major rows — the same layout the bridge's `OwnedValue::CFrame`
    /// and `Msg::Physics` carry.
    pub world_cframe: [f32; 12],
    /// The animated world frame where it differs from `world_cframe`
    /// (`Bone.TransformedWorldCFrame`, r-engine's
    /// `transformed_world_cframe`): skinning and attachment effects read
    /// this; `None` means "use `world_cframe`".
    pub transformed_cframe: Option<[f32; 12]>,
    /// `Size` for BaseParts; `None` where the class has no such property.
    pub size: Option<[f32; 3]>,
    /// `Color` (linear RGB in 0–1) where the class has one.
    pub color: Option<[f32; 3]>,
    /// `Transparency` where the class has one.
    pub transparency: Option<f32>,
    /// `Anchored` where the class has one.
    pub anchored: Option<bool>,
}

/// One pulled frame: the global versions it was extracted under, the root it
/// was walked from, and every reachable node in DFS pre-order (children in
/// DOM order) — the order the walk visited them, stable across unchanged
/// frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneFrame {
    /// The global versions this frame was extracted under.
    pub versions: SceneVersions,
    /// The node the walk started from.
    pub root: u64,
    /// Every node reachable from `root`, DFS pre-order.
    pub nodes: Vec<ExtractedNode>,
}

impl SceneFrame {
    /// The node with `id`, if the frame holds it.
    pub fn node(&self, id: u64) -> Option<&ExtractedNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// The first node carrying `name` (walk order), for probes and tests
    /// that address the tree the way scripts do.
    pub fn node_by_name(&self, name: &str) -> Option<&ExtractedNode> {
        self.nodes.iter().find(|n| n.name == name)
    }

    /// `id`'s children in frame order, derived from the parent links.
    pub fn children_of(&self, id: u64) -> Vec<u64> {
        self.nodes
            .iter()
            .filter(|n| n.parent == Some(id))
            .map(|n| n.id)
            .collect()
    }

    /// The deterministic text form used by golden-frame tests: one header
    /// line with the global versions, then one line per node. Floats print
    /// at fixed 4-decimal precision with trailing zeros trimmed (and
    /// `-0.0000` normalized to `0`), so a pinned engine + fixed script
    /// reproduces the same text byte for byte.
    pub fn golden(&self) -> String {
        let v = &self.versions;
        let mut out = format!(
            "scene structure={} write={} direct={} name={} root={}\n",
            v.structure, v.write, v.direct, v.name, self.root
        );
        for n in &self.nodes {
            out.push_str(&format!(
                "{} parent={} {} {:?} v={} cv={} cf={} size={} color={} transparency={} anchored={} tcf={}\n",
                n.id,
                n.parent.map_or_else(|| "-".to_owned(), |p| p.to_string()),
                n.class,
                n.name,
                n.versions.version,
                n.versions.child_version,
                fmt_arr(&n.world_cframe),
                n.size.map_or_else(|| "-".to_owned(), |s| fmt_arr(&s)),
                n.color.map_or_else(|| "-".to_owned(), |c| fmt_arr(&c)),
                n.transparency.map_or_else(|| "-".to_owned(), fmt_f),
                n.anchored.map_or_else(|| "-".to_owned(), |b| b.to_string()),
                n.transformed_cframe
                    .map_or_else(|| "-".to_owned(), |c| fmt_arr(&c)),
            ));
        }
        out
    }
}

/// What a refresh found relative to the previous frame.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SceneDelta {
    /// Nodes new since the last frame or whose per-node versions moved, in
    /// walk order.
    pub changed: Vec<u64>,
    /// Nodes the last frame held that this walk no longer reaches, sorted.
    pub removed: Vec<u64>,
}

impl SceneDelta {
    /// Whether nothing changed — the cached frame was reused as-is.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.removed.is_empty()
    }
}

/// The read seam onto a concrete DOM (§4.2: `world_cframe` /
/// `transformed_world_cframe` are the transform reads; the version counters
/// are the cache keys). Ids are opaque to the extractor and must stay stable
/// for the duration of one refresh; every id handed back must be live in
/// the view (the r-engine view panics on a stale id, by its DOM's contract).
pub trait DomView {
    /// The DOM-wide counters the cache keys on.
    fn versions(&self) -> SceneVersions;
    /// The node extraction walks from (the Workspace in a client).
    fn root(&self) -> u64;
    /// The class name of `id`.
    fn class_of(&self, id: u64) -> String;
    /// The effective name of `id`.
    fn name_of(&self, id: u64) -> String;
    /// `id`'s parent, if it has one.
    fn parent_of(&self, id: u64) -> Option<u64>;
    /// `id`'s children in DOM order.
    fn children_of(&self, id: u64) -> Vec<u64>;
    /// `id`'s change versions.
    fn node_versions(&self, id: u64) -> NodeVersions;
    /// `id`'s world CFrame, 12 `f32` row-major 3×4 (see [`ExtractedNode`]).
    fn world_cframe(&self, id: u64) -> [f32; 12];
    /// `id`'s animated world frame where it differs from [`DomView::world_cframe`]
    /// (a Bone's `TransformedWorldCFrame`); `None` to reuse the world frame.
    fn transformed_world_cframe(&self, id: u64) -> Option<[f32; 12]> {
        let _ = id;
        None
    }
    /// `Size` where the class has one.
    fn size_of(&self, id: u64) -> Option<[f32; 3]> {
        let _ = id;
        None
    }
    /// `Color` where the class has one.
    fn color_of(&self, id: u64) -> Option<[f32; 3]> {
        let _ = id;
        None
    }
    /// `Transparency` where the class has one.
    fn transparency_of(&self, id: u64) -> Option<f32> {
        let _ = id;
        None
    }
    /// `Anchored` where the class has one.
    fn anchored_of(&self, id: u64) -> Option<bool> {
        let _ = id;
        None
    }
}

/// Pulls [`SceneFrame`]s from a [`DomView`], reusing the cached frame while
/// every global version stands still and otherwise re-walking the tree,
/// reporting the per-node delta against the previous frame.
#[derive(Debug, Default)]
pub struct SceneExtractor {
    frame: Option<SceneFrame>,
    seen: HashMap<u64, NodeVersions>,
    delta: SceneDelta,
}

impl SceneExtractor {
    /// An extractor with no frame yet: the first refresh always walks.
    pub fn new() -> Self {
        Self::default()
    }

    /// The last extracted frame, if any refresh has run.
    pub fn frame(&self) -> Option<&SceneFrame> {
        self.frame.as_ref()
    }

    /// The delta the last refresh computed.
    pub fn last_delta(&self) -> &SceneDelta {
        &self.delta
    }

    /// Refresh against `dom`: fast-path reuse while all four global versions
    /// stand still, else a full walk. Returns the (possibly reused) frame
    /// and the delta against the previous one. A node already visited in
    /// this walk is never re-entered, so a view that reports a cycle reads
    /// as a truncated tree instead of looping.
    pub fn refresh(&mut self, dom: &dyn DomView) -> (&SceneFrame, &SceneDelta) {
        let versions = dom.versions();
        let reuse = self
            .frame
            .as_ref()
            .is_some_and(|frame| frame.versions == versions);
        if reuse {
            self.delta = SceneDelta::default();
            return (self.frame.as_ref().expect("frame held"), &self.delta);
        }

        let root = dom.root();
        let mut nodes: Vec<ExtractedNode> = Vec::new();
        let mut visited: HashSet<u64> = HashSet::new();
        let mut stack: Vec<u64> = vec![root];
        // DFS pre-order with DOM-ordered children: pop, record, then push
        // children reversed so they pop in order.
        while let Some(id) = stack.pop() {
            if !visited.insert(id) {
                continue;
            }
            let versions_now = dom.node_versions(id);
            nodes.push(ExtractedNode {
                id,
                parent: dom.parent_of(id),
                class: dom.class_of(id),
                name: dom.name_of(id),
                versions: versions_now,
                world_cframe: dom.world_cframe(id),
                transformed_cframe: dom.transformed_world_cframe(id),
                size: dom.size_of(id),
                color: dom.color_of(id),
                transparency: dom.transparency_of(id),
                anchored: dom.anchored_of(id),
            });
            let children = dom.children_of(id);
            for child in children.iter().rev() {
                stack.push(*child);
            }
        }

        let mut changed: Vec<u64> = Vec::new();
        let mut now_seen: HashMap<u64, NodeVersions> = HashMap::with_capacity(nodes.len());
        for node in &nodes {
            now_seen.insert(node.id, node.versions);
            if self.seen.get(&node.id) != Some(&node.versions) {
                changed.push(node.id);
            }
        }
        let mut removed: Vec<u64> = self
            .seen
            .keys()
            .filter(|id| !visited.contains(*id))
            .copied()
            .collect();
        removed.sort_unstable();

        self.seen = now_seen;
        self.delta = SceneDelta { changed, removed };
        self.frame = Some(SceneFrame {
            versions,
            root,
            nodes,
        });
        (self.frame.as_ref().expect("frame stored"), &self.delta)
    }
}

/// One-shot extraction with no caching: the walk a first refresh performs.
pub fn extract_scene(dom: &dyn DomView) -> SceneFrame {
    let mut extractor = SceneExtractor::new();
    let (frame, _) = extractor.refresh(dom);
    frame.clone()
}

fn fmt_f(x: f32) -> String {
    // Sub-ulp trig residue (cos(90°) ≈ -4.4e-8) must not reach the golden
    // text as "-0.0000".
    let x = if x.abs() < 0.00005 { 0.0 } else { x };
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

fn fmt_arr(values: &[f32]) -> String {
    let parts: Vec<String> = values.iter().map(|v| fmt_f(*v)).collect();
    format!("[{}]", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[derive(Clone)]
    struct FakeNode {
        parent: Option<u64>,
        children: Vec<u64>,
        class: String,
        name: String,
        versions: NodeVersions,
        cframe: [f32; 12],
        transformed: Option<[f32; 12]>,
        size: Option<[f32; 3]>,
        color: Option<[f32; 3]>,
        transparency: Option<f32>,
        anchored: Option<bool>,
    }

    #[derive(Default)]
    struct FakeDom {
        nodes: BTreeMap<u64, FakeNode>,
        versions: SceneVersions,
        root: u64,
    }

    impl FakeDom {
        fn node(&mut self, id: u64, parent: Option<u64>, class: &str, name: &str) -> u64 {
            self.nodes.insert(
                id,
                FakeNode {
                    parent,
                    children: Vec::new(),
                    class: class.to_owned(),
                    name: name.to_owned(),
                    versions: NodeVersions {
                        version: 1,
                        child_version: 0,
                    },
                    cframe: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                    transformed: None,
                    size: None,
                    color: None,
                    transparency: None,
                    anchored: None,
                },
            );
            if let Some(p) = parent {
                self.nodes.get_mut(&p).expect("parent").children.push(id);
                let parent_node = self.nodes.get_mut(&p).expect("parent");
                parent_node.versions.child_version += 1;
            }
            self.versions.structure += 1;
            id
        }

        fn bump_write(&mut self, id: u64) {
            self.nodes.get_mut(&id).expect("node").versions.version += 1;
            self.versions.write += 1;
        }
    }

    impl DomView for FakeDom {
        fn versions(&self) -> SceneVersions {
            self.versions
        }
        fn root(&self) -> u64 {
            self.root
        }
        fn class_of(&self, id: u64) -> String {
            self.nodes[&id].class.clone()
        }
        fn name_of(&self, id: u64) -> String {
            self.nodes[&id].name.clone()
        }
        fn parent_of(&self, id: u64) -> Option<u64> {
            self.nodes[&id].parent
        }
        fn children_of(&self, id: u64) -> Vec<u64> {
            self.nodes[&id].children.clone()
        }
        fn node_versions(&self, id: u64) -> NodeVersions {
            self.nodes[&id].versions
        }
        fn world_cframe(&self, id: u64) -> [f32; 12] {
            self.nodes[&id].cframe
        }
        fn transformed_world_cframe(&self, id: u64) -> Option<[f32; 12]> {
            self.nodes[&id].transformed
        }
        fn size_of(&self, id: u64) -> Option<[f32; 3]> {
            self.nodes[&id].size
        }
        fn color_of(&self, id: u64) -> Option<[f32; 3]> {
            self.nodes[&id].color
        }
        fn transparency_of(&self, id: u64) -> Option<f32> {
            self.nodes[&id].transparency
        }
        fn anchored_of(&self, id: u64) -> Option<bool> {
            self.nodes[&id].anchored
        }
    }

    fn golden_dom() -> FakeDom {
        let mut dom = FakeDom::default();
        dom.root = dom.node(1, None, "Workspace", "Workspace");
        let folder = dom.node(2, Some(1), "Folder", "Golden");
        let part = dom.node(3, Some(folder), "Part", "Base");
        let node = dom.nodes.get_mut(&part).expect("part");
        node.cframe = [1.0, 2.0, 3.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0];
        node.size = Some([4.0, 1.0, 2.0]);
        node.color = Some([1.0, 0.502, 0.0]);
        node.transparency = Some(0.25);
        node.anchored = Some(true);
        dom
    }

    #[test]
    fn extract_walks_dfs_in_dom_order() {
        let dom = golden_dom();
        let frame = extract_scene(&dom);
        let ids: Vec<u64> = frame.nodes.iter().map(|n| n.id).collect();
        assert_eq!(ids, vec![1, 2, 3]);
        assert_eq!(frame.root, 1);
        assert_eq!(frame.children_of(1), vec![2]);
        assert_eq!(frame.children_of(2), vec![3]);
        let base = frame.node_by_name("Base").expect("part extracted");
        assert_eq!(base.class, "Part");
        assert_eq!(base.parent, Some(2));
        assert_eq!(base.size, Some([4.0, 1.0, 2.0]));
        assert_eq!(base.anchored, Some(true));
    }

    #[test]
    fn golden_text_is_stable_and_normalizes_negative_zero() {
        let dom = golden_dom();
        let frame = extract_scene(&dom);
        let golden = frame.golden();
        assert!(golden.starts_with("scene structure=3 write=0 direct=0 name=0 root=1\n"));
        assert!(golden.contains("3 parent=2 Part \"Base\" v=1 cv=0 cf=[1, 2, 3, 0, 0, 1, 0, 1, 0, -1, 0, 0] size=[4, 1, 2] color=[1, 0.502, 0] transparency=0.25 anchored=true tcf=-\n"));
        assert!(golden.contains("2 parent=1 Folder \"Golden\" v=1 cv=1"));
    }

    #[test]
    fn transformed_frame_rides_along_when_present() {
        let mut dom = golden_dom();
        dom.nodes.get_mut(&3).expect("part").transformed =
            Some([9.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let frame = extract_scene(&dom);
        let base = frame.node_by_name("Base").expect("part extracted");
        assert_eq!(base.transformed_cframe.expect("tcf present")[0], 9.0);
        assert!(frame.golden().contains("tcf=[9, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]"));
        // Nodes without a distinct animated frame keep tcf empty.
        assert!(frame.node_by_name("Golden").expect("folder").transformed_cframe.is_none());
    }

    #[test]
    fn unchanged_versions_reuse_frame_with_empty_delta() {
        let dom = golden_dom();
        let mut extractor = SceneExtractor::new();
        let (frame, delta) = extractor.refresh(&dom);
        assert_eq!(delta.changed, vec![1, 2, 3], "first walk reports all new");
        let first_root = frame.root;
        let (again, delta) = extractor.refresh(&dom);
        assert!(delta.is_empty());
        assert_eq!(again.root, first_root);
        assert_eq!(again.nodes.len(), 3);
    }

    #[test]
    fn property_write_reports_only_the_written_node() {
        let mut dom = golden_dom();
        let mut extractor = SceneExtractor::new();
        extractor.refresh(&dom);
        dom.bump_write(3);
        let (_, delta) = extractor.refresh(&dom);
        assert_eq!(delta.changed, vec![3]);
        assert!(delta.removed.is_empty());
    }

    #[test]
    fn added_child_reports_child_and_parent_child_version() {
        let mut dom = golden_dom();
        let mut extractor = SceneExtractor::new();
        extractor.refresh(&dom);
        dom.node(4, Some(2), "Part", "Top");
        let (_, delta) = extractor.refresh(&dom);
        assert_eq!(delta.changed, vec![2, 4]);
        assert!(delta.removed.is_empty());
    }

    #[test]
    fn destroyed_subtree_reports_removed() {
        let mut dom = golden_dom();
        let mut extractor = SceneExtractor::new();
        extractor.refresh(&dom);
        // Destroy Base (3) and then Golden (2) from the fake tree.
        dom.nodes.get_mut(&2).expect("folder").children.retain(|c| *c != 3);
        dom.nodes.remove(&3);
        dom.nodes.get_mut(&1).expect("workspace").children.retain(|c| *c != 2);
        dom.nodes.remove(&2);
        dom.versions.structure += 2;
        let (frame, delta) = extractor.refresh(&dom);
        assert_eq!(delta.removed, vec![2, 3]);
        assert!(frame.node(3).is_none());
        assert!(frame.node_by_name("Base").is_none());
    }
}

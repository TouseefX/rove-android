//! The client-created copies of streamed StarterPlayerScripts.
//!
//! Only copies made by this client are tracked. A later code property is
//! mirrored into its particular copy if neither its ancestry nor its code has
//! been changed locally. New children can be copied into a still-matching
//! tracked parent; later removals and server/place overrides are not reconciled.

use std::collections::HashMap;

use rbx_dom_weak::types::{Ref, Variant};
use rbx_dom_weak::ustr;
use rustudio_core::doc::Document;

const CODE: [&str; 3] = ["Source", "Bytecode", "ScriptBytecode"];

type Code = [Option<Variant>; 3];

struct ScriptCopy {
    copy: Ref,
    last: Code,
}

pub(super) struct Templates {
    root: Ref,
    copies: HashMap<Ref, Ref>,
    scripts: HashMap<Ref, ScriptCopy>,
}

fn code(doc: &Document, r: Ref) -> Option<Code> {
    let instance = doc.dom.get_by_ref(r)?;
    Some(CODE.map(|name| instance.properties.get(&ustr(name)).cloned()))
}

impl Templates {
    pub(super) fn new(source_root: Ref, target_root: Ref) -> Self {
        let mut copies = HashMap::new();
        copies.insert(source_root, target_root);
        Self { root: source_root, copies, scripts: HashMap::new() }
    }

    /// Records a clone made by `clone_within`. Validate the entire parallel
    /// tree before keeping any mapping: ambiguous/mismatched trees are not
    /// allowed to update an unrelated script.
    pub(super) fn track_clone(&mut self, doc: &mut Document, source: Ref, copy: Ref) {
        let mut stack = vec![(source, copy)];
        let mut pairs = Vec::new();
        while let Some((a, b)) = stack.pop() {
            let (Some(src), Some(dst)) = (doc.dom.get_by_ref(a), doc.dom.get_by_ref(b)) else { return };
            if src.class != dst.class || src.name != dst.name || src.children().len() != dst.children().len() {
                return;
            }
            stack.extend(src.children().iter().copied().zip(dst.children().iter().copied()));
            pairs.push((a, b));
        }
        for (src, dst) in pairs {
            self.copies.insert(src, dst);
            let is_script = doc.dom.get_by_ref(src).is_some_and(|i| {
                matches!(i.class.as_str(), "LocalScript" | "ModuleScript" | "Script")
            });
            if is_script && doc.replicated_peer.contains_key(&src) {
                if let Some(last) = code(doc, dst) {
                    self.scripts.insert(src, ScriptCopy { copy: dst, last });
                    doc.live_template_scripts.insert(dst);
                    for name in CODE {
                        let key = ustr(name);
                        if let Some(value) = doc.live_received_code.get(&(src, key)).cloned() {
                            if doc.dom.get_by_ref(dst).and_then(|i| i.properties.get(&key)) == Some(&value) {
                                doc.live_received_code.insert((dst, key), value);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Copy a newly streamed child only under an unchanged, tracked parent.
    /// A same-named destination is treated as a place/local override, not
    /// replaced. Existing clones are never copied twice, including when a
    /// whole newly arrived subtree is reported one node at a time.
    pub(super) fn sync_child(&mut self, doc: &mut Document, source: Ref) -> Option<(Ref, Ref)> {
        if source == self.root || self.copies.contains_key(&source) {
            return None;
        }
        let source_instance = doc.dom.get_by_ref(source)?;
        let name = source_instance.name.clone();
        let parent = source_instance.parent();
        let target = *self.copies.get(&parent)?;
        // Verify the entire tracked path, since a local script can move or
        // rename a copy after the initial bind.
        let mut a = parent;
        for _ in 0..=self.copies.len() {
            let b = *self.copies.get(&a)?;
            let src = doc.dom.get_by_ref(a)?;
            let dst = doc.dom.get_by_ref(b)?;
            if a == self.root {
                break;
            }
            if src.name != dst.name || src.class != dst.class
                || self.copies.get(&src.parent()).copied() != Some(dst.parent())
            {
                return None;
            }
            a = src.parent();
        }
        if a != self.root || target == source || doc.is_ancestor(source, target)
            || doc.is_ancestor(self.root, target)
            || rustudio_core::default_scripts::child_named(doc, target, &name).is_some()
        {
            return None;
        }
        let copy = doc.dom.clone_within(source);
        doc.dom.transfer_within(copy, target);
        self.track_clone(doc, source, copy);
        doc.mark_tree(copy);
        Some((copy, target))
    }

    /// Mirror a late code update only into the unchanged, still-corresponding
    /// local copy. Returns that copy when anything was actually updated.
    pub(super) fn sync_code(&mut self, doc: &mut Document, source: Ref) -> Option<Ref> {
        let entry = self.scripts.get(&source)?;
        let copy = entry.copy;
        if code(doc, copy)? != entry.last {
            return None;
        }
        let mut a = source;
        for _ in 0..=self.copies.len() {
            let b = *self.copies.get(&a)?;
            if a == self.root {
                break;
            }
            let a_parent = doc.dom.get_by_ref(a)?.parent();
            let b_parent = doc.dom.get_by_ref(b)?.parent();
            if self.copies.get(&a_parent).copied() != Some(b_parent) {
                return None;
            }
            a = a_parent;
        }
        if a != self.root {
            return None;
        }
        let next = code(doc, source)?;
        if next == entry.last {
            return None;
        }
        for (key, value) in CODE.into_iter().zip(next.iter()) {
            let name = ustr(key);
            let dst = doc.dom.get_by_ref_mut(copy)?;
            match value {
                Some(value) => { dst.properties.insert(name, value.clone()); }
                None => { dst.properties.remove(&name); }
            }
            let received = doc.live_received_code.get(&(source, name)).cloned();
            if let Some(received) = received.filter(|v| Some(v) == value.as_ref()) {
                doc.live_received_code.insert((copy, name), received);
            } else {
                doc.live_received_code.remove(&(copy, name));
            }
            doc.mark_prop(copy, name);
        }
        self.scripts.get_mut(&source)?.last = next;
        Some(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_dom_weak::InstanceBuilder;

    fn fixture() -> (Document, Templates, Ref, Ref) {
        let mut doc = Document::empty();
        let root = doc.dom.root_ref();
        let source_root = doc.dom.insert(root, InstanceBuilder::new("StarterPlayerScripts"));
        let target_root = doc.dom.insert(root, InstanceBuilder::new("PlayerScripts"));
        let folder = doc.dom.insert(source_root, InstanceBuilder::new("Folder").with_name("Modules"));
        let script = doc.dom.insert(folder, InstanceBuilder::new("LocalScript").with_name("Client"));
        doc.replicated_peer.insert(script, 17);
        let cloned_folder = doc.dom.clone_within(folder);
        doc.dom.transfer_within(cloned_folder, target_root);
        let copy = doc.find_named(cloned_folder, "Client").unwrap();
        let mut templates = Templates::new(source_root, target_root);
        templates.track_clone(&mut doc, folder, cloned_folder);
        (doc, templates, script, copy)
    }

    #[test]
    fn streamed_code_updates_only_the_actual_clone() {
        let (mut doc, mut templates, source, copy) = fixture();
        assert!(doc.live_template_scripts.contains(&copy));
        assert!(!doc.replicated_peer.contains_key(&copy), "copy is not network-owned");
        doc.set_prop_live(source, ustr("Source"), Variant::String("print('arrived')".into()));
        assert_eq!(templates.sync_code(&mut doc, source), Some(copy));
        assert_eq!(doc.prop(copy, "Source"), Some(Variant::String("print('arrived')".into())));
        assert_eq!(templates.sync_code(&mut doc, source), None);
    }

    #[test]
    fn only_received_code_provenance_is_copied_to_live_templates() {
        let (mut doc, mut templates, source, copy) = fixture();
        let received = Variant::BinaryString(rbx_dom_weak::types::BinaryString::from(vec![13, 3, 0]));
        doc.note_received_code(source, ustr("Source"), &received);
        doc.set_prop_live(source, ustr("Source"), received.clone());
        assert_eq!(templates.sync_code(&mut doc, source), Some(copy));
        assert_eq!(doc.live_received_code.get(&(copy, ustr("Source"))), Some(&received));
        let local = Variant::BinaryString(rbx_dom_weak::types::BinaryString::from(vec![13, 3, 1]));
        doc.set_prop_live(copy, ustr("Source"), local.clone());
        assert_ne!(doc.live_received_code.get(&(copy, ustr("Source"))), Some(&local));
    }

    #[test]
    fn local_override_and_moved_copy_are_not_overwritten() {
        let (mut doc, mut templates, source, copy) = fixture();
        doc.set_prop_live(copy, ustr("Source"), Variant::String("local override".into()));
        doc.set_prop_live(source, ustr("Source"), Variant::String("server code".into()));
        assert_eq!(templates.sync_code(&mut doc, source), None);
        assert_eq!(doc.prop(copy, "Source"), Some(Variant::String("local override".into())));

        let (mut doc, mut templates, source, copy) = fixture();
        let root = doc.dom.root_ref();
        doc.dom.transfer_within(copy, root);
        doc.set_prop_live(source, ustr("Source"), Variant::String("server code".into()));
        assert_eq!(templates.sync_code(&mut doc, source), None);

        let (mut doc, mut templates, source, copy) = fixture();
        let root = doc.dom.root_ref();
        let folder = doc.dom.get_by_ref(source).unwrap().parent();
        doc.dom.transfer_within(folder, root);
        doc.set_prop_live(source, ustr("Source"), Variant::String("server code".into()));
        assert_eq!(templates.sync_code(&mut doc, source), None);
        assert!(!matches!(doc.prop(copy, "Source"), Some(Variant::String(s)) if s == "server code"));
    }

    #[test]
    fn late_children_are_copied_once_and_receive_later_code() {
        let (mut doc, mut templates, source, copy) = fixture();
        let folder = doc.dom.get_by_ref(source).unwrap().parent();
        let target_folder = doc.dom.get_by_ref(copy).unwrap().parent();
        let late = doc.dom.insert(folder, InstanceBuilder::new("Folder").with_name("Late"));
        let script = doc.dom.insert(late, InstanceBuilder::new("LocalScript").with_name("Client"));
        doc.replicated_peer.insert(script, 17);
        let (late_copy, target) = templates.sync_child(&mut doc, late).unwrap();
        assert_eq!(target, target_folder);
        let script_copy = doc.find_named(late_copy, "Client").unwrap();
        assert!(doc.live_template_scripts.contains(&script_copy));
        assert_eq!(templates.sync_child(&mut doc, script), None);
        assert_eq!(templates.sync_child(&mut doc, late), None);
        doc.set_prop_live(script, ustr("Source"), Variant::String("print('late')".into()));
        assert_eq!(templates.sync_code(&mut doc, script), Some(script_copy));
        assert_eq!(doc.prop(script_copy, "Source"), Some(Variant::String("print('late')".into())));
    }

    #[test]
    fn late_children_do_not_replace_overrides_or_follow_moved_copies() {
        let (mut doc, mut templates, source, copy) = fixture();
        let folder = doc.dom.get_by_ref(source).unwrap().parent();
        let target_folder = doc.dom.get_by_ref(copy).unwrap().parent();
        let local = doc.dom.insert(target_folder, InstanceBuilder::new("Folder").with_name("Override"));
        let late = doc.dom.insert(folder, InstanceBuilder::new("LocalScript").with_name("Override"));
        assert_eq!(templates.sync_child(&mut doc, late), None);
        assert_eq!(doc.find_named(target_folder, "Override"), Some(local));
        let root = doc.dom.root_ref();
        doc.dom.transfer_within(target_folder, root);
        let other = doc.dom.insert(folder, InstanceBuilder::new("LocalScript").with_name("Other"));
        assert_eq!(templates.sync_child(&mut doc, other), None);
    }

    #[test]
    fn mismatched_clone_is_not_tracked() {
        let mut doc = Document::empty();
        let root = doc.dom.root_ref();
        let template = doc.dom.insert(root, InstanceBuilder::new("StarterPlayerScripts"));
        let target = doc.dom.insert(root, InstanceBuilder::new("PlayerScripts"));
        let source = doc.dom.insert(template, InstanceBuilder::new("LocalScript").with_name("Server"));
        let unrelated = doc.dom.insert(target, InstanceBuilder::new("LocalScript").with_name("Other"));
        doc.replicated_peer.insert(source, 17);
        let mut templates = Templates::new(template, target);
        templates.track_clone(&mut doc, source, unrelated);
        doc.set_prop_live(source, ustr("Source"), Variant::String("server code".into()));
        assert_eq!(templates.sync_code(&mut doc, source), None);
        assert!(!doc.live_template_scripts.contains(&unrelated));
    }
}

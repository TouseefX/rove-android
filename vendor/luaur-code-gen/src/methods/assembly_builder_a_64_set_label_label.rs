use crate::records::assembly_builder_a_64::AssemblyBuilderA64;
use crate::records::label::Label;

impl AssemblyBuilderA64 {
    /// `AssemblyBuilderA64::setLabel(Label&)` — define `label` at the current
    /// code position.
    ///
    /// This overload was missing from the port. `emit_abort` compensated by
    /// calling `place_b(null, label, 0)` with a comment claiming it set the
    /// label, but `place_b` is a *branch*: it emits a B instruction and calls
    /// `patch_label`, which only ever registers or resolves a fixup. The label
    /// therefore stayed at `~0u`, `finalize`'s
    /// `CODEGEN_ASSERT(labelLocations[label - 1] != ~0u)` fired on the dangling
    /// fixup, and `LUAU_DEBUGBREAK` (`int 3`) produced the SIGILL reported as
    /// `assembly_builder_a_64_finalize.rs:14`.
    ///
    /// Note the id-allocation order differs from `set_label()` above on
    /// purpose: upstream assigns `nextLabel++` before reading `getCodeSize()`,
    /// and so does this.
    pub fn set_label_label_mut(&mut self, label: &mut Label) {
        if label.id == 0 {
            label.id = self.next_label;
            self.next_label = self.next_label.wrapping_add(1);
            self.label_locations.push(!0u32);
        }

        label.location = self.get_code_size();
        self.label_locations[(label.id - 1) as usize] = label.location;

        if self.log_text {
            self.log_label(*label);
        }
    }
}

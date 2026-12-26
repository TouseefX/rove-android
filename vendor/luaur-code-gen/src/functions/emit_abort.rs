use crate::records::assembly_builder_a_64::AssemblyBuilderA64;
use crate::records::label::Label;

pub fn emit_abort(build: &mut AssemblyBuilderA64, abort: &mut Label) {
    let mut skip = Label::default();
    build.b_label(&mut skip);
    // Upstream is `build.setLabel(abort)` / `setLabel(skip)`. Those are label
    // DEFINITIONS; `place_b` below-with-null would emit an extra B instruction
    // and only register a fixup, leaving `abort` undefined for good.
    build.set_label_label_mut(abort);
    build.udf();
    build.set_label_label_mut(&mut skip);
}

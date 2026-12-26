use crate::records::global_state::global_State;
use crate::records::scoped_set_gc_threshold::ScopedSetGcThreshold;

impl ScopedSetGcThreshold {
    /// Port of `ScopedDisableGC::ScopedDisableGC(global_State*, size_t)`.
    ///
    /// With `LuauLoadExplicitGcDisable` on (the VM's current behaviour) this
    /// bumps `gcdisabled`, which also makes an explicit
    /// `collectgarbage("collect")` a no-op; otherwise it falls back to the
    /// legacy deprecated `GCthreshold` bump, which only suppresses the
    /// automatic step.
    pub fn scoped_set_gc_threshold_global_state_usize(
        &mut self,
        global: *mut global_State,
        new_threshold: usize,
    ) {
        self.global = global;
        unsafe {
            if luaur_common::FFlag::LuauLoadExplicitGcDisable.get() {
                self.original_gc_disabled = (*global).gcdisabled;
                (*global).gcdisabled = 1;
            } else {
                self.original_threshold = (*global).GCthreshold;
                (*global).GCthreshold = new_threshold;
            }
        }
    }
}

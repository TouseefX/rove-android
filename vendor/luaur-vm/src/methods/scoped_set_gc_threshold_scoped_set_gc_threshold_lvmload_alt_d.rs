use crate::records::scoped_set_gc_threshold::ScopedSetGcThreshold;

impl ScopedSetGcThreshold {
    /// Port of `ScopedDisableGC::~ScopedDisableGC()`: put back whichever field
    /// the constructor touched.
    pub fn drop(&mut self) {
        unsafe {
            if !self.global.is_null() {
                if luaur_common::FFlag::LuauLoadExplicitGcDisable.get() {
                    (*self.global).gcdisabled = self.original_gc_disabled;
                } else {
                    (*self.global).GCthreshold = self.original_threshold;
                }
            }
        }
    }
}

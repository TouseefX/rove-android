#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(non_camel_case_types)]
#[repr(C)]
pub enum FeedbackVectorSlotKind {
    CALL_TARGET,
    CONSTRUCT,
}

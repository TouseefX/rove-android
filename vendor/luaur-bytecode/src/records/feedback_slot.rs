//! Mirrors upstream `BytecodeBuilder::FeedbackSlot`.
//!
//! Before bytecode version 13 the feedback vector was a bare list of call
//! target pcs and every entry was implicitly `LFT_CALLTARGET`. Version 13
//! writes an explicit kind byte per slot, which is what lets a `LFT_CONSTRUCT`
//! slot carry a table-shape id instead of a pc.

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackSlotKind {
    CALLTARGET,
    /// Table-shape id consumed by `LOP_CONSTRUCT`.
    CONSTRUCT,
}

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackSlot {
    pub kind: FeedbackSlotKind,
    /// `callTarget.pc` for `CALLTARGET`, `construct.shape` for `CONSTRUCT`.
    pub pc_or_shape: u32,
}

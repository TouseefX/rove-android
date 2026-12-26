use crate::records::bytecode_builder::BytecodeBuilder;
use crate::records::feedback_slot::{FeedbackSlot, FeedbackSlotKind};
use luaur_common::enums::luau_feedback_type::LuauFeedbackType;
use luaur_common::macros::luau_assert::LUAU_ASSERT;

impl BytecodeBuilder {
    pub fn add_fb_slot(&mut self, t: LuauFeedbackType) -> u32 {
        LUAU_ASSERT!(t == LuauFeedbackType::LFT_CALLTARGET || t == LuauFeedbackType::LFT_CONSTRUCT);

        let kind = if t == LuauFeedbackType::LFT_CONSTRUCT {
            FeedbackSlotKind::CONSTRUCT
        } else {
            FeedbackSlotKind::CALLTARGET
        };

        // Upstream: `fbSlots.back().pc = getInstructionCount()` for CALLTARGET;
        // the shape id for CONSTRUCT is filled in by the compiler afterwards.
        let pc = self.get_instruction_count() as u32;

        self.fb_slots.push(FeedbackSlot {
            kind,
            pc_or_shape: pc,
        });
        (self.fb_slots.len() - 1) as u32
    }
}

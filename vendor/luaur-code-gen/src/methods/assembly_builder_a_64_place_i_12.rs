use crate::enums::kind_a_64::KindA64;
use crate::macros::codegen_assert::CODEGEN_ASSERT;
use crate::records::assembly_builder_a_64::AssemblyBuilderA64;
use crate::records::register_a_64::RegisterA64;

impl AssemblyBuilderA64 {
    pub fn place_i12(
        &mut self,
        name: *const core::ffi::c_char,
        dst: RegisterA64,
        src1: RegisterA64,
        src2: i32,
        op: u8,
    ) {
        if self.log_text {
            self.log_c_char_register_a_64_register_a_64_i32(name, dst, src1, src2);
        }

        // Upstream guards these with `CODEGEN_ASSERT`, which is compiled out
        // entirely in a release build (see `Luau/CodeGenCommon.h`: without
        // `LUAU_ASSERTENABLED` it expands to `(void)sizeof(!!(expr))`, so `expr`
        // is never evaluated). Release C++ therefore happily truncates an
        // out-of-range `src2` into the instruction word. Using a plain `assert!`
        // here made the port abort on programs the reference runs correctly —
        // notably `attrib.luau`'s closed-array test (`a[2^31] = 10`,
        // `a[-2^31] = 12`), where the index-times-`sizeof(TValue)` offset wraps.
        // Gate on the same flag as `LUAU_ASSERT!` so debug still checks.
        if luaur_common::macros::luau_assertenabled::LUAU_ASSERTENABLED {
            assert!(dst.kind() == KindA64::w || dst.kind() == KindA64::x || dst == RegisterA64::sp);
            assert!(
                dst.kind() == src1.kind()
                    || (dst.kind() == KindA64::x && src1 == RegisterA64::sp)
                    || (dst == RegisterA64::sp && src1.kind() == KindA64::x)
            );
            assert!(src2 >= 0 && src2 < (1 << 12));
        }

        let sf = if dst.kind() != KindA64::w {
            0x80000000
        } else {
            0
        };

        self.place(
            (dst.index() as u32)
                | ((src1.index() as u32) << 5)
                | ((src2 as u32) << 10)
                | ((op as u32) << 24)
                | sf,
        );
        self.commit();
    }
}

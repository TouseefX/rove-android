use crate::type_aliases::stk_id::StkId;

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct CallInfo {
    pub base: StkId,
    pub func: StkId,
    pub top: StkId,
    /// Cached `clvalue(func)->l.p`, mirroring C++ `CallInfo::p`
    /// (`VM/src/lstate.h:65`). C++ keeps this in the frame so the interpreter
    /// and the JIT'd call sequence can read the proto without dereferencing
    /// the closure; `emit_inst_call` loads it directly at
    /// `offsetof(CallInfo, p)`. Null for C functions and handler frames.
    pub p: *mut crate::records::proto::Proto,
    pub savedpc: *const u32,
    pub nresults: core::ffi::c_int,
    pub flags: core::ffi::c_uint,
}

#[allow(non_camel_case_types)]
pub type call_info = CallInfo;

impl CallInfo {
    /// C++ anonymous union `{ const Instruction* savedpc; int errfunc; }` on
    /// `CallInfo`. `errfunc` is only stored/read on C frames where `savedpc` is
    /// unused, preserving exact `#[repr(C)]` layout and field offsets for JIT.
    #[inline]
    pub fn errfunc(&self) -> core::ffi::c_int {
        self.savedpc as usize as core::ffi::c_int
    }

    #[inline]
    pub fn set_errfunc(&mut self, ef: core::ffi::c_int) {
        self.savedpc = ef as isize as usize as *const u32;
    }
}

impl Default for CallInfo {
    fn default() -> Self {
        Self {
            base: core::ptr::null_mut(),
            func: core::ptr::null_mut(),
            top: core::ptr::null_mut(),
            p: core::ptr::null_mut(),
            savedpc: core::ptr::null(),
            nresults: 0,
            flags: 0,
        }
    }
}

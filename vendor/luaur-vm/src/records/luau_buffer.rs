#[allow(non_camel_case_types)]
#[derive(Debug)]
pub(crate) struct Align8;

#[allow(non_camel_case_types)]
#[derive(Debug)]
#[repr(C)]
pub struct LuauBuffer {
    pub(crate) tt: u8,
    pub(crate) marked: u8,
    pub(crate) memcat: u8,
    pub(crate) len: core::ffi::c_uint,
    /// Mirrors `alignas(8) char data[1]` on the C++ `LuauBuffer`.
    ///
    /// The `alignas(8)` applies to the `data` field, so `data` is *padded out*
    /// to offset 8 rather than starting at 12. `[u64; 0]` used to stand in
    /// here, but a zero-sized array does not raise the alignment of the field
    /// that follows it, so `data` landed at 15 and every buffer access through
    /// `bufferAddrOp` was 7 bytes off.
    pub(crate) _align: [Align8; 0],
    pub(crate) data: [core::ffi::c_char; 1],
}

#[allow(non_camel_case_types)]
pub type Buffer = LuauBuffer;

/// `offsetof(LuauBuffer, len)`.
///
/// Derived rather than repeated as a literal: the two codegen backends had
/// drifted to 16 (A64) and 12 (x64) for the same field.
pub const offset_of_len: usize = core::mem::offset_of!(LuauBuffer, len);

/// `offsetof(LuauBuffer, data)`.
///
/// This is what `bufferAddrOp` adds to the buffer pointer; the C++ side gets
/// it from `offsetof` and it is 8 there too, but only because of `alignas`.
pub const offset_of_data: usize = core::mem::offset_of!(LuauBuffer, data);

const _: () = assert!(
    offset_of_data == 8,
    "LuauBuffer::data must mirror C++ alignas(8)"
);
const _: () = assert!(
    offset_of_len == 4,
    "LuauBuffer::len must mirror the C++ layout"
);

#[allow(non_camel_case_types)]
#[derive(Debug)]
#[repr(C)]
pub struct TString {
    pub(crate) hdr: crate::records::g_cheader::GCheader,
    pub(crate) _padding1: [core::ffi::c_char; 1],
    pub(crate) atom: i16,
    pub(crate) _padding2: [core::ffi::c_char; 2],
    pub(crate) next: *mut TString,
    pub(crate) hash: core::ffi::c_uint,
    pub(crate) len: core::ffi::c_uint,
    pub(crate) data: [core::ffi::c_char; 1],
}

#[allow(non_camel_case_types)]
pub type t_string = TString;

/// `offsetof(TString, len)`.
///
/// The codegen backends address this field directly (the C++ port writes
/// `offsetof(TString, len)` inline), so the offset has to be derived from the
/// Rust struct layout rather than repeated as a literal. A hardcoded 36 was
/// used on both backends while the real value is 20.
pub const offset_of_len: usize = core::mem::offset_of!(TString, len);

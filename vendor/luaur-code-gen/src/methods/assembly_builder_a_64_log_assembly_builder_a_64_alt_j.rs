use crate::records::assembly_builder_a_64::AssemblyBuilderA64;
use crate::records::register_a_64::RegisterA64;

impl AssemblyBuilderA64 {
    pub fn log_c_char_register_a_64(&mut self, opcode: *const core::ffi::c_char, src: RegisterA64) {
        // Tolerate a null opcode name: `CStr::from_ptr(null)` is UB, and one
        // caller used to pass null. C++ would have printed "(null)" here.
        let name = if opcode.is_null() {
            std::borrow::Cow::Borrowed("")
        } else {
            unsafe { core::ffi::CStr::from_ptr(opcode).to_string_lossy() }
        };
        self.log_append(format_args!(" {:<12}", name));
        self.log_register_a_64(src);
        self.text.push('\n');
    }
}

use crate::type_aliases::lua_state::lua_State;

/// `luau_codegen_create` (CodeGen/src/lcodegen.cpp): give `L` its own code-gen
/// context so the VM can run native code.
///
/// This used to be a no-op with the note that native codegen was not linked.
/// It is: the whole pipeline (`create`, `initHeaderFunctions`, the A64/X64
/// assemblers, the `ecb` callbacks) is implemented and the `ir_lowering_*`
/// conformance tests exercise it. Leaving it empty meant `global->ecb.context`
/// stayed null, so `setUserdataRemapper`/`getCodeGenContext`/`compile` all
/// bailed out and every codegen-dependent test short-circuited instead of
/// running.
pub fn luau_codegen_create(l: *mut lua_State) {
    crate::functions::create_code_gen_context::create(l);
}

pub fn luau_codegen_destroy(l: *mut lua_State) {
    crate::functions::on_close_state::on_close_state(l);
}

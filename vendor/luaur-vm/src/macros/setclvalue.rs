
#[allow(non_snake_case)]
#[macro_export]
macro_rules! setclvalue {
    ($L:expr, $obj:expr, $x:expr) => {{
        let i_o: *mut $crate::type_aliases::t_value::TValue = $obj;
        unsafe {
            (*i_o).value.gc =
                $crate::macros::cast_to::cast_to!(*mut $crate::records::gc_object::GCObject, $x);
            (*i_o).tt = $crate::enums::lua_type::lua_Type::LUA_TFUNCTION as core::ffi::c_int;
            $crate::macros::checkliveness::checkliveness!((*$L).global, i_o);
        }
    }};
}

pub use setclvalue;

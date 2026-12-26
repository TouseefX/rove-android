
#[allow(non_snake_case)]
#[macro_export]
macro_rules! ttisstring {
    ($o:expr) => {
        $crate::macros::ttype::ttype!($o) == ($crate::enums::lua_type::lua_Type::LUA_TSTRING as i32)
    };
}

pub use ttisstring;

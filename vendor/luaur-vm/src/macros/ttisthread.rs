
#[allow(non_snake_case)]
#[macro_export]
macro_rules! ttisthread {
    ($o:expr) => {
        $crate::macros::ttype::ttype!($o) == ($crate::enums::lua_type::lua_Type::LUA_TTHREAD as i32)
    };
}

pub use ttisthread;

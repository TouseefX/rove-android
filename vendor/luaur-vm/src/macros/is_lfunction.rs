
#[allow(non_snake_case)]
#[macro_export]
macro_rules! isLfunction {
    ($o:expr) => {
        $crate::macros::ttype::ttype!($o)
            == ($crate::enums::lua_type::lua_Type::LUA_TFUNCTION as i32)
            && unsafe { !(*$crate::macros::clvalue::clvalue!($o)).isC }
    };
}

pub use isLfunction;

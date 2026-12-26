use crate::records::ast_expr::AstExpr;

#[repr(C)]
#[derive(Debug, Clone)]
pub struct AstExprConstantBool {
    pub base: AstExpr,
    pub value: bool,
}

impl crate::rtti::AstNodeClass for AstExprConstantBool {
    const CLASS_INDEX: i32 = crate::rtti::ast_rtti_index("AstExprConstantBool");
}

#[allow(non_snake_case)]
impl AstExprConstantBool {
    pub const fn LUAU_RTTI() {
        crate::macros::luau_rtti::LUAU_RTTI::<Self>()
    }
}

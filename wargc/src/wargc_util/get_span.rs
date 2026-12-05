use std::ops::Range;
use crate::wargc_ast::node::Expr;
use crate::wargc_util::Position;

impl Expr {
    pub fn get_span(&self) -> Range<usize> {
        match &self {
            Expr::NumberLiteral(t) => t.span.clone(),
            Expr::StringLiteral(t) => t.span.clone(),
            Expr::ArrayLiteral { span, .. } => span.clone(),
            Expr::Identifier { token, .. } => token.span.clone(),
            Expr::Binary { span, .. } => span.clone(),
            Expr::Unary { span, .. } => span.clone(),
            Expr::FunctionCall { span, .. } => span.clone(),
            Expr::Index { span, .. } => span.clone(),
            Expr::Property { span, .. } => span.clone(),
            Expr::ConstructorCall { span, .. } => span.clone(),
            Expr::Typeof { span, .. } => span.clone(),
        }
    }
}
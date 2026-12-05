use std::iter::Peekable;
use std::vec::IntoIter;
use crate::wargc_ast::lexer::{Token, TokenKind};
use crate::wargc_ast::make::SYMBOL_COUNTER;
use crate::wargc_ast::node::{Expr, StaticVarDecl, SymbolId, Type};
use crate::wargc_driver::File;
use crate::wargc_util::{expect_token, inc_mutex, verify_symbol_name};

impl StaticVarDecl {
    pub fn parse(file: &File, iter: &mut Peekable<IntoIter<Token>>, export_flag: bool) -> StaticVarDecl {
        expect_token(file, iter, TokenKind::Static, "static");

        let name: Token;
        let data_type: Option<Expr>;
        let value: Expr;

        name = expect_token(file, iter, TokenKind::Identifier, "identifier");
        verify_symbol_name(file, &name);

        if let Some(next_token) = iter.peek() && matches!(next_token.kind, TokenKind::Colon) {
            expect_token(file, iter, TokenKind::Colon, ":");
            data_type = Some(
                // min_pr set to 2 so we don't parse '='
                Expr::parse(file, iter, 2, None)
            );
        } else {
            data_type = None;
        }

        expect_token(file, iter, TokenKind::Equals, "=");
        value =  Expr::parse(file, iter, 1, None);

        expect_token(file, iter, TokenKind::Semicolon, ";");

        StaticVarDecl {
            name,
            data_type: Type {
                name: match &data_type {
                    Some(t) => file.source[t.get_span()].to_string(),
                    None => "<unknown>".to_string()
                },
                is_array: match &data_type {
                    None => false,
                    Some(t) => file.source[t.get_span()]
                        .chars()
                        .rev()
                        .skip_while(|c| *c == ')')
                        .next()
                        .eq(&Some(']')),
                },
                expr: data_type,
                symbol_id: None,
            },
            value,
            exported: export_flag,
            symbol_id: SymbolId(
                inc_mutex(&SYMBOL_COUNTER)
            )
        }
    }
}
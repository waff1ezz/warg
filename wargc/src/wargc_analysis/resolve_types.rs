use std::slice::Iter;
use crate::wargc_ast::ast::Ast;
use crate::wargc_ast::lexer::{Token, TokenKind};
use crate::wargc_ast::node::{Expr, Node, Type};
use crate::wargc_driver::{File, Project};
use crate::wargc_errors::error::Error;
use crate::wargc_errors::fatal::throw_fatal;
use crate::wargc_errors::semantic::{SemanticError, SemanticErrorKind};
use crate::wargc_util::Position;

static BUILT_IN_TYPES: [&str; 5] = ["int", "float", "bool", "String", "void"];

impl Project {
    pub fn resolve_types(&self) {
        for module in &self.modules {
            if let Some(ast) = &module.ast {
                let mut iter = ast.nodes.iter();
                Self::resolve_scope_types(module, &mut iter);
            } else {
                throw_fatal("an attempt to resolve types of an unready file")
            }
        }
    }

    fn resolve_scope_types(file: &File, iter: &mut Iter<Node>) {
        while let Some(node) = iter.next() {
            match node {
                Node::Function(func_decl) => {
                    Self::resolve_scope_types(file, &mut func_decl.body.members.iter());
                }

                Node::StaticVariable(var_decl) => {
                    let inferred_type = Self::infer_expr_type(file, &var_decl.value);

                    let inferred_is_builtin = BUILT_IN_TYPES.contains(&&*inferred_type.name.chars().skip_while(|c| *c == '*').collect::<String>());
                    let declared_is_builtin = BUILT_IN_TYPES.contains(&&*var_decl.data_type.name.chars().skip_while(|c| *c == '*').collect::<String>());

                    let compatible = if inferred_is_builtin && declared_is_builtin {
                        inferred_type.name == var_decl.data_type.name
                    } else if !inferred_is_builtin && !declared_is_builtin {
                        inferred_type.symbol_id == var_decl.data_type.symbol_id
                    } else {
                        false
                    };

                    if !compatible {
                        let pos = Position::from_span(&file.source, &var_decl.value.get_span());

                        let err = SemanticError {
                            src: &file.source,
                            file_path: file.path.clone(),
                            line: pos.line,
                            char: pos.char,
                            length: file.source[var_decl.value.get_span()].chars().count(),
                            kind: SemanticErrorKind::IncompatibleType(
                                &var_decl.data_type.name,
                                &inferred_type.name,
                            )
                        };

                        err.throw();
                    }
                }

                Node::Expression(_) => {}
                Node::Block(_) => {}
                Node::For(_) => {}
                Node::If(_) => {}
                Node::Return(_) => {}
                Node::Import(_) => {}
                Node::Variable(_) => {}
                Node::Structure(_) => {}
                Node::Interface(_) => {}
            }
        }
    }

    fn infer_expr_type<'src>(file: &File, expr: &Expr) -> Type {
        match expr {
            Expr::NumberLiteral(token) => {
                if token.original_slice(&file.source).parse::<i32>().is_ok() {
                    Type {
                        name: "int".to_string(),
                        expr: None,
                        symbol_id: None,
                        is_array: false,
                    }
                }

                else if token.original_slice(&file.source).parse::<f64>().is_ok() {
                    Type {
                        name: "float".to_string(),
                        expr: None,
                        symbol_id: None,
                        is_array: false,
                    }
                }

                else {
                    throw_fatal("an attempt to infer type of an invalid number literal");
                }
            }

            Expr::StringLiteral(..) => {
                Type {
                    name: "String".to_string(),
                    expr: None,
                    symbol_id: None,
                    is_array: false,
                }
            }

            Expr::Identifier { token, decl } => {
                fn throw_type_as_expr(token: &Token, file: &File) {
                    let err = SemanticError {
                        src: &file.source,
                        file_path: file.path.clone(),
                        line: token.pos.line,
                        char: token.pos.char,
                        length: token.original_slice(&file.source).chars().count(),
                        kind: SemanticErrorKind::TypeUsedAsExpression(token.original_slice(&file.source)),
                    };

                    err.throw();
                };

                match decl {
                    None => {
                        match token.original_slice(&file.source) {
                            "true" | "false" => {
                                return Type {
                                    name: "bool".to_string(),
                                    expr: Some(expr.clone()),
                                    symbol_id: None,
                                    is_array: false,
                                };
                            }

                            "null" => {
                                return Type {
                                    name: "null".to_string(),
                                    expr: Some(expr.clone()),
                                    symbol_id: None,
                                    is_array: false
                                };
                            }

                            _ => {}
                        }

                        if BUILT_IN_TYPES.contains(&token.original_slice(&file.source)) {
                            throw_type_as_expr(&token, file);
                        }

                        throw_fatal("caught invalid identifier")
                    },

                    Some(symbol_id) => {
                        match Ast::find_symbol(&file.ast.as_ref().unwrap().nodes, *symbol_id) {
                            None => {
                                throw_fatal("caught invalid identifier")
                            },

                            Some(symbol_decl) => {
                                let symbol_type = match symbol_decl {
                                    Node::Function(d) => &d.return_type,
                                    Node::Variable(d) => &d.data_type,
                                    Node::StaticVariable(d) => &d.data_type,

                                    Node::Structure(_) => {
                                        let err = SemanticError {
                                            src: &file.source,
                                            file_path: file.path.clone(),
                                            line: token.pos.line,
                                            char: token.pos.char,
                                            length: token.original_slice(&file.source).chars().count(),
                                            kind: SemanticErrorKind::TypeUsedAsExpression(token.original_slice(&file.source)),
                                        };

                                        err.throw();
                                    }

                                    _ => unreachable!()
                                };

                                symbol_type.clone()
                            }
                        }
                    }
                }
            }

            Expr::Unary { operand, operator, span } => {
                let base_type = Self::infer_expr_type(file, operand);

                match &operator.kind {
                    TokenKind::Minus => {
                        if base_type.name != "int" && base_type.name != "float" {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorUnary(
                                    operator.original_slice(&file.source),
                                    &base_type.name
                                ),
                            };

                            err.throw();
                        }

                        base_type
                    },

                    TokenKind::Ampersand => {
                        let base_type = Self::infer_expr_type(file, operand);

                        Type {
                            name: format!("*{}", base_type.name),
                            expr: Some(expr.clone()),
                            symbol_id: base_type.symbol_id,
                            is_array: base_type.is_array,
                        }
                    }

                    TokenKind::Bang => {
                        let base_type = Self::infer_expr_type(file, operand);

                        if base_type.name != "bool" {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorUnary(
                                    operator.original_slice(&file.source),
                                    &base_type.name
                                ),
                            };

                            err.throw();
                        }

                        base_type
                    }

                    TokenKind::Star => {
                        let base_type = Self::infer_expr_type(file, operand);

                        if !base_type.name.starts_with("*") {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorUnary(
                                    operator.original_slice(&file.source),
                                    &base_type.name
                                ),
                            };

                            err.throw();
                        }

                        Type {
                            name: base_type.name.chars().skip(1).collect(),
                            expr: Some(expr.clone()),
                            symbol_id: base_type.symbol_id,
                            is_array: base_type.is_array,
                        }
                    }

                    TokenKind::Tilde => {
                        if base_type.name != "int" {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorUnary(
                                    operator.original_slice(&file.source),
                                    &base_type.name
                                ),
                            };

                            err.throw();
                        }

                        base_type
                    }

                    _ => unreachable!()
                }
            }

            Expr::Binary { left, right, operator, span } => {
                let left_type = Self::infer_expr_type(file, left);
                let right_type = Self::infer_expr_type(file, right);

                match operator.kind {
                    TokenKind::Plus |
                    TokenKind::Minus |
                    TokenKind::Star |
                    TokenKind::Slash |
                    TokenKind::PlusEquals |
                    TokenKind::MinusEquals |
                    TokenKind::StarEquals |
                    TokenKind::SlashEquals => {
                        if !["int", "float"].contains(&&*left_type.name) || !["int", "float"].contains(&&*right_type.name) {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorBinary(
                                    operator.original_slice(&file.source),
                                    &left_type.name,
                                    &right_type.name
                                ),
                            };

                            err.throw();
                        }

                        Type {
                            name: (if [left_type.name, right_type.name].contains(&"float".to_string()) { "float" } else { "int" }).to_string(),
                            expr: Some(expr.clone()),
                            symbol_id: None,
                            is_array: false,
                        }
                    }

                    TokenKind::Ampersand |
                    TokenKind::Pipe |
                    TokenKind::Percent |
                    TokenKind::DoubleGreaterThan |
                    TokenKind::DoubleLessThan |
                    TokenKind::AmpersandEquals |
                    TokenKind::PipeEquals |
                    TokenKind::PercentEquals |
                    TokenKind::CaretEquals |
                    TokenKind::TildeEquals |
                    TokenKind::Caret => {
                        if left_type.name != "int" || right_type.name != "int" {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorBinary(
                                    operator.original_slice(&file.source),
                                    &left_type.name,
                                    &right_type.name
                                ),
                            };

                            err.throw();
                        }

                        Type {
                            name: "int".to_string(),
                            expr: Some(expr.clone()),
                            symbol_id: None,
                            is_array: false,
                        }
                    }

                    TokenKind::LessThan |
                    TokenKind::LessThanEquals |
                    TokenKind::GreaterThan |
                    TokenKind::GreaterThanEquals => {
                        if !["int", "float"].contains(&&*left_type.name) || !["int", "float"].contains(&&*right_type.name) {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorBinary(
                                    operator.original_slice(&file.source),
                                    &left_type.name,
                                    &right_type.name
                                ),
                            };

                            err.throw();
                        }

                        Type {
                            name: "bool".to_string(),
                            expr: Some(expr.clone()),
                            symbol_id: None,
                            is_array: false,
                        }
                    }

                    TokenKind::DoublePipe |
                    TokenKind::DoubleAmpersand => {
                        if left_type.name != "bool" || right_type.name != "bool" {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::NoMatchForOperatorBinary(
                                    operator.original_slice(&file.source),
                                    &left_type.name,
                                    &right_type.name
                                ),
                            };

                            err.throw();
                        }

                        Type {
                            name: "bool".to_string(),
                            expr: Some(expr.clone()),
                            symbol_id: None,
                            is_array: false,
                        }
                    }

                    TokenKind::DoubleEquals |
                    TokenKind::NotEquals |
                    TokenKind::Equals => {
                        let left_is_builtin = BUILT_IN_TYPES.contains(&&*left_type.name.chars().skip_while(|c| *c == '*').collect::<String>());
                        let right_in_builtin = BUILT_IN_TYPES.contains(&&*right_type.name.chars().skip_while(|c| *c == '*').collect::<String>());

                        let compatible = if left_is_builtin && right_in_builtin {
                            left_type.name == right_type.name
                        } else if !left_is_builtin && !right_in_builtin {
                            left_type.symbol_id == right_type.symbol_id
                        } else {
                            false
                        };

                        if !compatible {
                            let pos = Position::from_span(&file.source, span);

                            let err = SemanticError {
                                src: &file.source,
                                file_path: file.path.clone(),
                                line: pos.line,
                                char: pos.char,
                                length: file.source[span.start..span.end].chars().count(),
                                kind: SemanticErrorKind::IncompatibleType(
                                    &left_type.name, &right_type.name
                                )
                            };

                            err.throw();
                        }

                        Type {
                            name: "bool".to_string(),
                            expr: Some(expr.clone()),
                            symbol_id: None,
                            is_array: false,
                        }
                    }

                    _ => unreachable!()
                }
            }

            // Expr::FunctionCall { .. } => {}
            // Expr::Index { .. } => {}
            // Expr::Property { .. } => {}
            // Expr::ConstructorCall { .. } => {}
            // Expr::Typeof { .. } => {}
            // Expr::ArrayLiteral { .. } => {}
            _ => todo!()

        }
    }
}
use crate::wargc_ast::node::{Expr, Node, SymbolId, Type};
use crate::wargc_driver::{File, Project};
use crate::wargc_errors::fatal::throw_fatal;

impl Project {
    pub fn resolve_types(&self) {
        for module in &self.modules {
            if let Some(ast) = &module.ast {
                for node in &ast.nodes {
                    match node {
                        Node::Expression(_) => {}
                        Node::Block(_) => {}
                        Node::For(_) => {}
                        Node::Function(_) => {}
                        Node::If(_) => {}
                        Node::Return(_) => {}
                        Node::Import(_) => {}
                        Node::Variable(_) => {}
                        Node::StaticVariable(_) => {}
                        Node::Structure(_) => {}
                        Node::Interface(_) => {}
                    }
                }
            } else {
                throw_fatal("an attempt to resolve types of an unready file")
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

            // Expr::Identifier { .. } => {}
            // Expr::Binary { .. } => {}
            // Expr::Unary { .. } => {}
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
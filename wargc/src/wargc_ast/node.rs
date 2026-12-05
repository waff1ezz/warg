use std::iter::Peekable;
use std::mem::discriminant;
use std::ops::Range;
use std::vec::IntoIter;
use crate::wargc_driver::File;
use crate::wargc_ast::lexer::{Token, TokenKind};
use crate::wargc_errors::error::Error;
use crate::wargc_errors::parse::{ParseError, ParseErrorKind};
use crate::wargc_util::expect_token;

#[derive(Debug)]
pub enum Node {
    Expression(Expr),
    Block(BlockStmt),
    For(ForStmt),
    Function(FuncDecl),
    If(IfStmt),
    Return(ReturnStmt),
    Import(ImportStmt),
    Variable(VarDecl),
    StaticVariable(StaticVarDecl),
    Structure(StructDecl),
    Interface(InterfaceDecl),
}

impl Node {
    pub fn parse(file: &File, iter: &mut Peekable<IntoIter<Token>>, export_flag: bool, allowed_token_kinds: Option<Vec<TokenKind>>) -> Self {
        if let Some(token) = iter.peek() {
            if let Some(allowed_token_kinds) = allowed_token_kinds {
                let is_allowed = allowed_token_kinds
                    .iter()
                    .any(|kind| discriminant(&token.kind) == discriminant(kind));

                if !is_allowed {
                    let err = ParseError {
                        src: &file.source,
                        file_path: file.path.clone(),
                        line: token.pos.line,
                        char: token.pos.char,
                        length: token.original_slice(&file.source).chars().count(),
                        kind: ParseErrorKind::UnexpectedToken(token),
                    };

                    err.throw();
                }
            }

            match token.kind {
                TokenKind::Func => {
                    Node::Function(
                        FuncDecl::parse(file, iter, export_flag)
                    )
                },

                TokenKind::Const |
                TokenKind::Let => {
                    Node::Variable(
                        VarDecl::parse(file, iter, false)
                    )
                }

                TokenKind::If => {
                    Node::If(
                        IfStmt::parse(file, iter)
                    )
                }

                TokenKind::Import => {
                    Node::Import(
                        ImportStmt::parse(file, iter)
                    )
                }

                TokenKind::Export => {
                    expect_token(file, iter, TokenKind::Export, "export");

                    Self::parse(file, iter, true, Some(vec![
                        TokenKind::Func,
                        TokenKind::Struct,
                        TokenKind::Interface,
                        TokenKind::Static,
                    ]))
                }

                TokenKind::Return => {
                    Node::Return(
                        ReturnStmt::parse(file, iter)
                    )
                }

                TokenKind::For => {
                    Node::For(
                        ForStmt::parse(file, iter)
                    )
                }

                TokenKind::LeftBrace => {
                    Node::Block(
                        BlockStmt::parse(file, iter, false)
                    )
                }

                TokenKind::Static => {
                    Node::StaticVariable(
                        StaticVarDecl::parse(file, iter, export_flag)
                    )
                }

                TokenKind::Struct => {
                    Node::Structure(
                        StructDecl::parse(file, iter, export_flag)
                    )
                }

                TokenKind::Interface => {
                    Node::Interface(
                        InterfaceDecl::parse(file, iter, export_flag)
                    )
                }

                _ => {
                    let expr = Expr::parse(file, iter, 1, None);
                    expect_token(file, iter, TokenKind::Semicolon, ";");

                    Node::Expression(expr)
                }
            }
        } else {
            unreachable!();
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Type {
    pub name: String,
    pub expr: Option<Expr>,
    pub symbol_id: Option<SymbolId>,
    pub is_array: bool,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Hash)]
pub struct SymbolId(pub usize);

#[derive(Debug, Eq, PartialEq)]
pub enum Expr {
    NumberLiteral(Token),
    StringLiteral(Token),
    ArrayLiteral {
        span: Range<usize>,
        items: Vec<Expr>
    },

    Identifier {
        token: Token,
        decl: Option<SymbolId>
    },

    Binary {
        left: Box<Expr>,
        right: Box<Expr>,
        operator: Token,
        span: Range<usize>
    },

    Unary {
        operand: Box<Expr>,
        operator: Token,
        span: Range<usize>
    },

    FunctionCall {
        callee: Box<Expr>,
        args: Vec<Expr>,
        span: Range<usize>
    },

    Index {
        base: Box<Expr>,
        index: Option<Box<Expr>>,
        span: Range<usize>
    },

    Property {
        base: Box<Expr>,
        prop_name: Box<Expr>,
        span: Range<usize>
    },

    ConstructorCall {
        struct_name: Box<Expr>,
        args: Vec<Expr>,
        span: Range<usize>
    },
    
    Typeof {
        expr: Box<Expr>,
        span: Range<usize>
    }
}

#[derive(Debug)]
pub struct BlockStmt {
    pub members: Vec<Node>
}

#[derive(Debug)]
pub struct ForStmt {
    pub var: VarDecl,
    pub range: Expr,
    pub body: BlockStmt,
}

#[derive(Debug)]
pub struct FuncDecl {
    pub symbol_id: SymbolId,
    pub name: Token,
    pub return_type: Type,
    pub exported: bool,
    pub args: Vec<FuncParamDecl>,
    pub body: BlockStmt,
}

#[derive(Debug)]
pub struct FuncParamDecl {
    pub symbol_id: SymbolId,
    pub name: Token,
    pub data_type: Type,
}

#[derive(Debug)]
pub struct IfStmt {
    pub condition: Expr,
    pub then_body: BlockStmt,
    pub else_body: Option<BlockStmt>,
}

#[derive(Debug)]
pub struct ImportStmt {
    pub members: Vec<Token>,
    pub module: Vec<Token>
}

#[derive(Debug)]
pub struct ReturnStmt {
    pub value: Expr
}

#[derive(Debug)]
pub struct VarDecl {
    pub symbol_id: SymbolId,
    pub name: Token,
    pub data_type: Type,
    pub value: Option<Expr>,
    pub mutable: bool
}

#[derive(Debug)]
pub struct StaticVarDecl {
    pub symbol_id: SymbolId,
    pub name: Token,
    pub data_type: Type,
    pub value: Expr,
    pub exported: bool
}

#[derive(Debug)]
pub struct StructDecl {
    pub symbol_id: SymbolId,
    pub name: Token,
    pub fields: Vec<StructFieldDecl>,
    pub methods: Vec<FuncDecl>,
    pub constructors: Vec<ConstructorDecl>,
    pub interfaces: Vec<Expr>,
    pub exported: bool
}

#[derive(Debug)]
pub struct StructFieldDecl {
    pub symbol_id: SymbolId,
    pub name: Token,
    pub data_type: Type,
}

#[derive(Debug)]
pub struct ConstructorDecl {
    pub args: Vec<FuncParamDecl>,
    pub body: BlockStmt,
}

#[derive(Debug)]
pub struct InterfaceDecl {
    pub symbol_id: SymbolId,
    pub name: Token,
    pub methods: Vec<FuncSignatureDecl>,
    pub fields: Vec<StructFieldDecl>,
    pub exported: bool
}

#[derive(Debug)]
pub struct FuncSignatureDecl {
    pub name: Token,
    pub return_type: Type,
    pub args: Vec<FuncParamDecl>,
}
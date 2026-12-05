use std::collections::HashMap;
use std::path::PathBuf;
use std::slice::IterMut;
use crate::wargc_ast::ast::Ast;
use crate::wargc_ast::lexer::Token;
use crate::wargc_ast::make::BUILT_IN_SYMBOLS;
use crate::wargc_ast::node::{Expr, Node, StructDecl, SymbolId};
use crate::wargc_driver::{File, Project};
use crate::wargc_errors::error::Error;
use crate::wargc_errors::fatal::throw_fatal;
use crate::wargc_errors::semantic::{SemanticError, SemanticErrorKind};

impl Project {
    pub fn resolve_symbols(&mut self) {
        let mut resolved_symbols: HashMap<PathBuf, Vec<(String, SymbolId)>> = HashMap::new();

        for module in &mut self.modules {
            if let Some(ast) = &mut module.ast {
                resolved_symbols.insert(module.path.clone(), vec![]);

                Self::resolve_scope_symbols(
                    &module.path,
                    &module.source,
                    ast.nodes.iter_mut(),
                    &mut resolved_symbols,
                    true
                );

            } else {
                throw_fatal("an attempt to resolve symbols of an unready file")
            }
        }

        Self::resolve_imported_symbols(
            &self.dir,
            &mut resolved_symbols,
            &mut self.modules
        );

        for module in &mut self.modules {
            if let Some(ast) = &mut module.ast {
                Self::resolve_scope_symbols(
                    &module.path,
                    &module.source,
                    ast.nodes.iter_mut(),
                    &mut resolved_symbols,
                    false
                );
            }

            dbg!(&module);
        }
    }

    fn check_name_usage(token: &Token, resolved_symbols: &Vec<(String, SymbolId)>, source: &str, path: &PathBuf) {
        let symbol_name = token.original_slice(source);

        let is_used = resolved_symbols
            .iter()
            .rev()
            .find(|symbol| { symbol.0 == symbol_name })
            .is_some();

        if is_used {
            let err = SemanticError {
                src: source,
                file_path: path.clone(),
                line: token.pos.line,
                char: token.pos.char,
                length: symbol_name.chars().count(),
                kind: SemanticErrorKind::ForbiddenSymbolRedeclaration(symbol_name),
            };

            err.throw();
        }
    }

    fn resolve_imported_symbols(
        dir: &PathBuf,
        resolved_symbols: &mut HashMap<PathBuf, Vec<(String, SymbolId)>>,
        modules: &Vec<File>
    ) {
        for module in modules {
            if let Some(ast) = &module.ast {
                for node in &ast.nodes {
                    match node {
                        Node::Import(import_stmt) => {
                            let mut mod_path = PathBuf::from(dir);
                            for mod_part in &import_stmt.module {
                                mod_path.push(mod_part.original_slice(&module.source));
                            }

                            mod_path.set_extension("wg");

                            for member in &import_stmt.members {
                                let mut throw_not_exported = false;

                                // inside a block because borrow check is hallucinating
                                let maybe_imported_symbol_decl = {
                                    resolved_symbols
                                        .get(&mod_path)
                                        .unwrap()
                                        .iter()
                                        .find(|s| s.0 == member.original_slice(&module.source))
                                        .cloned()
                                };

                                if let Some(imported_symbol_decl) = maybe_imported_symbol_decl {
                                    // we unwrap because paths are already checked by parser
                                    let exporting_module = modules
                                        .iter()
                                        .find(|m| m.path == mod_path)
                                        .unwrap();

                                    if let Some(exp_mod_ast) = &exporting_module.ast {
                                        let is_exported = match Ast::find_symbol(&exp_mod_ast.nodes, imported_symbol_decl.1).unwrap() {
                                            Node::Function(d) => d.exported,
                                            Node::StaticVariable(d) => d.exported,
                                            Node::Structure(d) => d.exported,
                                            Node::Interface(d) => d.exported,

                                            _ => unreachable!()
                                        };

                                        if is_exported {
                                            resolved_symbols.get_mut(&module.path).unwrap().push((
                                                imported_symbol_decl.0.clone(),
                                                imported_symbol_decl.1,
                                            ));
                                        } else {
                                            throw_not_exported = true;
                                        }
                                    }

                                } else {
                                    throw_not_exported = true;
                                }

                                if throw_not_exported {
                                    let err = SemanticError {
                                        src: &module.source,
                                        file_path: module.path.clone(),
                                        line: member.pos.line,
                                        char: member.pos.char,
                                        length: member.original_slice(&module.source).chars().count(),
                                        kind: SemanticErrorKind::SymbolNotExported(
                                            &mod_path.to_string_lossy().to_string(),
                                            member.original_slice(&module.source)
                                        ),
                                    };

                                    err.throw();
                                }
                            }
                        }

                        _ => {}
                    }
                }
            }
        }
    }

    fn resolve_expr_symbols(path: &PathBuf, source: &str, resolved_symbols: &mut HashMap<PathBuf, Vec<(String, SymbolId)>>, expr: &mut Expr, ctx: Option<&StructDecl>) {
        match expr {
            Expr::Identifier { token, decl } => {
                let used_symbol_name = token.original_slice(source);
                let maybe_symbol_decl = resolved_symbols[path]
                    .iter()
                    .rev()
                    .find(|symbol| { symbol.0 == used_symbol_name });

                if let Some(symbol_decl) = maybe_symbol_decl {
                    *decl = Some(symbol_decl.1);
                } else {
                    if !BUILT_IN_SYMBOLS.contains(&used_symbol_name) {
                        let err = SemanticError {
                            src: source,
                            file_path: path.clone(),
                            line: token.pos.line,
                            char: token.pos.char,
                            length: token.original_slice(source).chars().count(),
                            kind: SemanticErrorKind::UnresolvedSymbol(token.original_slice(source)),
                        };

                        err.throw();
                    }
                }
            },

            Expr::Binary { left, right, .. } => {
                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    left,
                    ctx
                );

                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    right,
                    ctx
                );
            }

            Expr::Unary { operand, .. } => {
                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    operand,
                    ctx
                );
            }

            Expr::FunctionCall { callee, args } => {
                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    callee,
                    ctx
                );

                for func_param in args {
                    Self::resolve_expr_symbols(
                        path,
                        source,
                        resolved_symbols,
                        func_param,
                        ctx
                    );
                }
            }

            Expr::Index { base, index } => {
                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    base,
                    ctx
                );

                if let Some(index) = index {
                    Self::resolve_expr_symbols(
                        path,
                        source,
                        resolved_symbols,
                        index,
                        ctx
                    );
                }
            }

            Expr::Property { base, .. } => {
                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    base,
                    ctx
                );
            }

            Expr::ConstructorCall { struct_type, args } => {
                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    struct_type,
                    ctx
                );

                for constructor_args in args {
                    Self::resolve_expr_symbols(
                        path,
                        source,
                        resolved_symbols,
                        constructor_args,
                        ctx
                    );
                }
            }

            Expr::Typeof { expr } => {
                Self::resolve_expr_symbols(
                    path,
                    source,
                    resolved_symbols,
                    expr,
                    ctx
                );
            }

            Expr::ArrayLiteral(items) => {
                for item in items {
                    Self::resolve_expr_symbols(
                        path,
                        source,
                        resolved_symbols,
                        item,
                        ctx
                    );
                }
            }

            Expr::NumberLiteral(_) |
            Expr::StringLiteral(_) => {}
        }
    }

    fn resolve_scope_symbols<'a>(
        path: &PathBuf,
        source: &'a str,
        mut nodes_iter: IterMut<Node>,
        resolved_symbols: &mut HashMap<PathBuf, Vec<(String, SymbolId)>>,
        global_scope: bool
    ) {
        // this doesn't refer to child scopes
        let mut scope_symbols_counter = 0;

        while let Some(node) = nodes_iter.next() {
            match node {
                Node::Expression(expr) => {
                    Self::resolve_expr_symbols(
                        path,
                        source,
                        resolved_symbols,
                        expr,
                        None
                    );
                }

                Node::Function(func_stmt) => {
                    if global_scope {
                        Self::check_name_usage(&func_stmt.name, &resolved_symbols[path], source, path);

                        resolved_symbols.get_mut(path).unwrap().push((
                            func_stmt.name.original_slice(source).to_owned(),
                            func_stmt.symbol_id
                        ));

                        continue;
                    }

                    // this has to stay outside the if statement above because if we moved it inside at the end of the function
                    // the truncate function would remove all the symbols that we collected

                    scope_symbols_counter += 1;

                    if let Some(return_type) = &mut func_stmt.return_type {
                        Self::resolve_expr_symbols(
                            path,
                            source,
                            resolved_symbols,
                            return_type,
                            None
                        );
                    }

                    /*  all functions are in one scope so folding doesn't occur after function declaration,
                     *  but it's params are being added to resolved_symbols that's why there's an additional counter to remove them.
                     *  it doesn't collide with variables declared inside the function because they are removed by a new resolved_scope_symbols() call
                     */

                    let mut func_params_counter = 0;

                    for func_param in &mut func_stmt.args {
                        Self::check_name_usage(&func_param.name, &resolved_symbols[path], source, path);

                        resolved_symbols.get_mut(path).unwrap().push((
                            func_param.name.original_slice(source).to_owned(),
                            func_param.symbol_id
                        ));

                        Self::resolve_expr_symbols(
                            path,
                            source,
                            resolved_symbols,
                            &mut func_param.data_type,
                            None
                        );

                        func_params_counter += 1;
                    }


                    Self::resolve_scope_symbols(
                        path,
                        source,
                        func_stmt.body.members.iter_mut(),
                        resolved_symbols,
                        false
                    );

                    let new_len = resolved_symbols[path].len() - func_params_counter;
                    resolved_symbols
                        .get_mut(path)
                        .unwrap()
                        .truncate(new_len);
                }

                Node::Variable(var_decl) => {
                    Self::check_name_usage(&var_decl.name, &resolved_symbols[path], source, path);

                    resolved_symbols.get_mut(path).unwrap().push((
                        var_decl.name.original_slice(source).to_owned(),
                        var_decl.symbol_id
                    ));

                    if let Some(data_type) = &mut var_decl.data_type {
                        Self::resolve_expr_symbols(
                            path,
                            source,
                            resolved_symbols,
                            data_type,
                            None
                        );
                    }

                    if let Some(value) = &mut var_decl.value {
                        Self::resolve_expr_symbols(
                            path,
                            source,
                            resolved_symbols,
                            value,
                            None
                        );
                    }

                    scope_symbols_counter += 1;
                }

                Node::Structure(struct_decl) => {
                    if global_scope {
                        Self::check_name_usage(&struct_decl.name, &resolved_symbols[path], source, path);

                        resolved_symbols.get_mut(path).unwrap().push((
                            struct_decl.name.original_slice(source).to_owned(),
                            struct_decl.symbol_id
                        ));

                        continue;
                    }

                    scope_symbols_counter += 1;

                    for interface in &mut struct_decl.interfaces {
                        Self::resolve_expr_symbols(
                            path,
                            source,
                            resolved_symbols,
                            interface,
                            None
                        );
                    }

                    resolved_symbols.get_mut(path).unwrap().push((
                        String::from("this"),
                        struct_decl.symbol_id
                    ));

                    scope_symbols_counter += 1;

                    for field_decl in &struct_decl.fields {
                        let is_unique_name = {
                            let fields_amount = struct_decl.fields
                                .iter()
                                .filter(|field| field.name.original_slice(source) == field_decl.name.original_slice(source))
                                .count();

                            let methods_amount = struct_decl.methods
                                .iter()
                                .filter(|method| method.name.original_slice(source) == field_decl.name.original_slice(source))
                                .count();

                            fields_amount + methods_amount < 2
                        };

                        if !is_unique_name {
                            let err = SemanticError {
                                src: source,
                                file_path: path.clone(),
                                line: field_decl.name.pos.line,
                                char: field_decl.name.pos.char,
                                length: field_decl.name.original_slice(source).chars().count(),
                                kind: SemanticErrorKind::ForbiddenSymbolRedeclaration(field_decl.name.original_slice(source)),
                            };

                            err.throw();
                        }
                    }

                    // can't be together due to mutable borrow in the second loop
                    for method_decl in &struct_decl.methods {
                        let is_unique_name = struct_decl.methods
                            .iter()
                            .filter(|method| method.name.original_slice(source) == method_decl.name.original_slice(source))
                            .count()
                            .lt(&2);

                        if !is_unique_name {
                            let err = SemanticError {
                                src: source,
                                file_path: path.clone(),
                                line: method_decl.name.pos.line,
                                char: method_decl.name.pos.char,
                                length: method_decl.name.original_slice(source).chars().count(),
                                kind: SemanticErrorKind::ForbiddenSymbolRedeclaration(method_decl.name.original_slice(source)),
                            };

                            err.throw();
                        }
                    }

                    for method_decl in &mut struct_decl.methods {
                        if let Some(return_type) = &mut method_decl.return_type {
                            Self::resolve_expr_symbols(
                                path,
                                source,
                                resolved_symbols,
                                return_type,
                                None
                            );
                        }

                        let mut func_params_counter = 0;
                        for func_param in &mut method_decl.args {
                            Self::check_name_usage(&func_param.name, &resolved_symbols[path], source, path);

                            resolved_symbols.get_mut(path).unwrap().push((
                                func_param.name.original_slice(source).to_owned(),
                                func_param.symbol_id
                            ));

                            Self::resolve_expr_symbols(
                                path,
                                source,
                                resolved_symbols,
                                &mut func_param.data_type,
                                None
                            );

                            func_params_counter += 1;
                        }


                        Self::resolve_scope_symbols(
                            path,
                            source,
                            method_decl.body.members.iter_mut(),
                            resolved_symbols,
                            false
                        );

                        let new_len = resolved_symbols[path].len() - func_params_counter;
                        resolved_symbols
                            .get_mut(path)
                            .unwrap()
                            .truncate(new_len);
                    }
                }

                Node::Block(block_stmt) => {
                    Self::resolve_scope_symbols(
                        path,
                        source,
                        block_stmt.members.iter_mut(),
                        resolved_symbols,
                        false
                    );
                }

                Node::For(for_stmt) => {
                    Self::check_name_usage(&for_stmt.var.name, &resolved_symbols[path], source, path);

                    resolved_symbols.get_mut(path).unwrap().push((
                        for_stmt.var.name.original_slice(source).to_owned(),
                        for_stmt.var.symbol_id
                    ));

                    Self::resolve_scope_symbols(
                        path,
                        source,
                        for_stmt.body.members.iter_mut(),
                        resolved_symbols,
                        false
                    );

                    // this so we remove this additional for-variable

                    let new_len = resolved_symbols[path].len() - 1;
                    resolved_symbols
                        .get_mut(path)
                        .unwrap()
                        .truncate(new_len);
                }

                Node::StaticVariable(var_decl) => {
                    if global_scope {
                        Self::check_name_usage(&var_decl.name, &resolved_symbols[path], source, path);

                        resolved_symbols.get_mut(path).unwrap().push((
                            var_decl.name.original_slice(source).to_owned(),
                            var_decl.symbol_id
                        ));

                        continue;
                    }

                    scope_symbols_counter += 1;
                }

                Node::Interface(interface_decl) => {
                    if global_scope {
                        Self::check_name_usage(&interface_decl.name, &resolved_symbols[path], source, path);

                        resolved_symbols.get_mut(path).unwrap().push((
                            interface_decl.name.original_slice(source).to_owned(),
                            interface_decl.symbol_id
                        ));

                        continue;
                    }

                    scope_symbols_counter += 1;
                }

                Node::If(if_stmt) => {
                    Self::resolve_expr_symbols(
                        path,
                        source,
                        resolved_symbols,
                        &mut if_stmt.condition,
                        None
                    );

                    Self::resolve_scope_symbols(
                        path,
                        source,
                        if_stmt.then_body.members.iter_mut(),
                        resolved_symbols,
                        false
                    );

                    if if_stmt.else_body.is_some() {
                        Self::resolve_scope_symbols(
                            path,
                            source,
                            if_stmt.else_body.as_mut().unwrap().members.iter_mut(),
                            resolved_symbols,
                            false
                        );
                    }
                }

                Node::Return(return_stmt) => {
                    Self::resolve_expr_symbols(
                        path,
                        source,
                        resolved_symbols,
                        &mut return_stmt.value,
                        None
                    );
                }

                Node::Import(..) => {}
            }
        }

        let new_len = resolved_symbols[path].len() - scope_symbols_counter;
        resolved_symbols
            .get_mut(path)
            .unwrap()
            .truncate(new_len);
    }
}
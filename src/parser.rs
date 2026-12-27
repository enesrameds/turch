use std::mem::discriminant;

use crate::ast::{
    BinaryOp, Block, EnumDecl, Expr, FieldDecl, FunctionDecl, Import, Item, MatchArm, Param,
    Pattern, Program, Stmt, StructDecl, TypeExpr, UnaryOp,
};
use crate::diagnostics::Diagnostic;
use crate::token::{Span, Token, TokenKind};

/// Maximum recursive descent depth. Beyond this, the parser would exhaust the
/// native stack before producing a diagnostic.
const MAX_PARSER_DEPTH: usize = 32;

pub fn parse(tokens: &[Token]) -> Result<Program, Vec<Diagnostic>> {
    Parser::new(tokens)
        .parse_program()
        .map_err(|error| vec![error])
}

/// Parse and recover from errors at item/statement boundaries.
///
/// Returns the items parsed so far plus every diagnostic collected (at most
/// [`MAX_RECOVERED_ERRORS`]). The resulting program may be incomplete and must
/// not be executed when diagnostics are returned.
pub fn parse_recovering(tokens: &[Token]) -> (Program, Vec<Diagnostic>) {
    Parser::new(tokens).parse_program_recovering()
}

/// Cap on parser diagnostics per file, to avoid cascades.
pub const MAX_RECOVERED_ERRORS: usize = 20;

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
    allow_struct_literal: bool,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            index: 0,
            allow_struct_literal: true,
            depth: 0,
        }
    }

    fn parse_program(&mut self) -> Result<Program, Diagnostic> {
        let mut items = Vec::new();
        while !self.check(&TokenKind::Eof) {
            items.push(self.parse_item()?);
        }
        Ok(Program {
            items,
            modules: Vec::new(),
            stdlib: Vec::new(),
        })
    }

    fn parse_item(&mut self) -> Result<Item, Diagnostic> {
        if self.check(&TokenKind::Import) {
            Ok(Item::Import(self.parse_import()?))
        } else if self.check(&TokenKind::Fn) {
            Ok(Item::Function(self.parse_function()?))
        } else if self.check(&TokenKind::Struct) {
            Ok(Item::Struct(self.parse_struct()?))
        } else if self.check(&TokenKind::Enum) {
            Ok(Item::Enum(self.parse_enum()?))
        } else if self.check(&TokenKind::Trait) {
            Ok(Item::Trait(self.parse_trait()?))
        } else if self.check(&TokenKind::Impl) {
            Ok(Item::Impl(self.parse_impl()?))
        } else if matches!(&self.current().kind, TokenKind::Identifier(name) if name == "type")
            && matches!(self.peek_kind(), Some(TokenKind::Identifier(_)))
        {
            Ok(Item::TypeAlias(self.parse_type_alias()?))
        } else {
            let statement = self.parse_statement()?;
            self.reject_semicolon()?;
            Ok(Item::Statement(statement))
        }
    }

    fn parse_program_recovering(&mut self) -> (Program, Vec<Diagnostic>) {
        let mut items = Vec::new();
        let mut diagnostics = Vec::new();
        while !self.check(&TokenKind::Eof) {
            if diagnostics.len() >= MAX_RECOVERED_ERRORS {
                break;
            }
            let before = self.index;
            match self.parse_item() {
                Ok(item) => items.push(item),
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    if self.index == before {
                        self.advance();
                    }
                    self.synchronize();
                }
            }
        }
        (
            Program {
                items,
                modules: Vec::new(),
                stdlib: Vec::new(),
            },
            diagnostics,
        )
    }

    /// Skip tokens until something that can start a new item or statement.
    fn synchronize(&mut self) {
        while !self.check(&TokenKind::Eof) {
            match &self.current().kind {
                TokenKind::Let
                | TokenKind::If
                | TokenKind::For
                | TokenKind::While
                | TokenKind::Fn
                | TokenKind::Struct
                | TokenKind::Enum
                | TokenKind::Trait
                | TokenKind::Impl
                | TokenKind::Import
                | TokenKind::Return => return,
                TokenKind::RightBrace => {
                    self.advance();
                    return;
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn parse_import(&mut self) -> Result<Import, Diagnostic> {
        self.expect(&TokenKind::Import, "`import`")?;
        let (module, path_span) = self.expect_identifier("a module name")?;
        let alias = if self.eat(&TokenKind::As) {
            self.expect_identifier("an import alias")?.0
        } else {
            module.clone()
        };
        Ok(Import {
            module,
            alias,
            path_span,
        })
    }

    fn parse_struct(&mut self) -> Result<StructDecl, Diagnostic> {
        let start = self.expect(&TokenKind::Struct, "`struct`")?.span;
        let (name, name_span) = self.expect_identifier("a structure name")?;
        let mut type_params = Vec::new();
        if self.eat(&TokenKind::LeftBracket) {
            loop {
                let (param_name, param_span) = self.expect_identifier("a type parameter name")?;
                let mut bounds = Vec::new();
                if self.eat(&TokenKind::Colon) {
                    loop {
                        bounds.push(self.expect_identifier("a trait name")?.0);
                        if !self.eat(&TokenKind::Plus) {
                            break;
                        }
                    }
                }
                type_params.push(crate::ast::TypeParam {
                    name: param_name,
                    span: param_span,
                    bounds,
                });
                if self.eat(&TokenKind::Comma) {
                    continue;
                }
                self.expect(&TokenKind::RightBracket, "`]` after the type parameters")?;
                break;
            }
        }
        self.expect(&TokenKind::LeftBrace, "`{` after the structure name")?;
        let mut fields = Vec::new();
        while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
            let (field_name, field_name_span) = self.expect_identifier("a field name")?;
            self.expect(&TokenKind::Colon, "`:` after the field name")?;
            let ty = self.parse_type_expr()?;
            fields.push(FieldDecl {
                name: field_name,
                name_span: field_name_span,
                ty,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self
            .expect(&TokenKind::RightBrace, "`}` after the structure fields")?
            .span;
        Ok(StructDecl {
            name,
            type_params,
            name_span,
            fields,
            span: start.merge(end),
        })
    }

    fn parse_enum(&mut self) -> Result<EnumDecl, Diagnostic> {
        let start = self.expect(&TokenKind::Enum, "`enum`")?.span;
        let (name, name_span) = self.expect_identifier("an enum name")?;
        self.expect(&TokenKind::LeftBrace, "`{` after the enum name")?;
        let mut variants = Vec::new();
        while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
            let (variant, variant_span) = self.expect_identifier("a variant name")?;
            let mut payload = Vec::new();
            if self.eat(&TokenKind::LeftParen) {
                if !self.check(&TokenKind::RightParen) {
                    loop {
                        payload.push(self.parse_type_ref()?);
                        if self.eat(&TokenKind::Comma) {
                            continue;
                        }
                        break;
                    }
                }
                self.expect(&TokenKind::RightParen, "`)` after the variant payload")?;
            }
            variants.push(crate::ast::EnumVariantDecl {
                name: variant,
                name_span: variant_span,
                payload,
            });
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self
            .expect(&TokenKind::RightBrace, "`}` after the enum variants")?
            .span;
        Ok(EnumDecl {
            name,
            name_span,
            variants,
            span: start.merge(end),
        })
    }

    fn parse_function(&mut self) -> Result<FunctionDecl, Diagnostic> {
        let start = self.expect(&TokenKind::Fn, "a function declaration")?.span;
        let (name, name_span) = self.expect_identifier("a function name")?;

        let mut type_params = Vec::new();
        if self.eat(&TokenKind::LeftBracket) {
            loop {
                let (param_name, param_span) = self.expect_identifier("a type parameter name")?;
                let mut bounds = Vec::new();
                if self.eat(&TokenKind::Colon) {
                    loop {
                        bounds.push(self.expect_identifier("a trait name")?.0);
                        if !self.eat(&TokenKind::Plus) {
                            break;
                        }
                    }
                }
                type_params.push(crate::ast::TypeParam {
                    name: param_name,
                    span: param_span,
                    bounds,
                });
                if self.eat(&TokenKind::Comma) {
                    continue;
                }
                self.expect(&TokenKind::RightBracket, "`]` after the type parameters")?;
                break;
            }
        }

        self.expect(&TokenKind::LeftParen, "`(` after the function name")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RightParen) {
            loop {
                let (param_name, param_name_span) = self.expect_identifier("a parameter name")?;
                self.expect(&TokenKind::Colon, "`:` after the parameter name")?;
                let ty = self.parse_type_ref()?;
                params.push(Param {
                    name: param_name,
                    name_span: param_name_span,
                    ty,
                });

                if self.eat(&TokenKind::Comma) {
                    if self.check(&TokenKind::RightParen) {
                        break;
                    }
                    continue;
                }
                break;
            }
        }
        self.expect(&TokenKind::RightParen, "`)` after the parameter list")?;
        self.expect(
            &TokenKind::Arrow,
            "`->` followed by the function's return type",
        )?;
        let return_type = self.parse_type_ref()?;
        let body = self.parse_block()?;
        let span = start.merge(body.span);

        Ok(FunctionDecl {
            name,
            name_span,
            type_params,
            params,
            return_type,
            body,
            span,
        })
    }

    fn parse_type_ref(&mut self) -> Result<TypeExpr, Diagnostic> {
        self.parse_type_expr()
    }

    fn too_deep(&self) -> Diagnostic {
        Diagnostic::new(
            "E0106",
            format!("Nesting exceeds the parser limit of {MAX_PARSER_DEPTH} levels"),
            Some(self.current().span),
        )
        .with_help("Break the construct into smaller expressions, blocks, or type aliases.")
    }

    fn parse_type_expr(&mut self) -> Result<TypeExpr, Diagnostic> {
        if self.depth >= MAX_PARSER_DEPTH {
            return Err(self.too_deep());
        }
        self.depth += 1;
        let result = self.parse_type_expr_inner();
        self.depth -= 1;
        result
    }

    fn parse_type_expr_inner(&mut self) -> Result<TypeExpr, Diagnostic> {
        if self.eat(&TokenKind::Fn) {
            let start = self.tokens[self.index - 1].span;
            self.expect(&TokenKind::LeftParen, "`(` after `fn` in a type")?;
            let mut params = Vec::new();
            if !self.check(&TokenKind::RightParen) {
                loop {
                    params.push(self.parse_type_expr()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                    if self.check(&TokenKind::RightParen) {
                        break;
                    }
                }
            }
            self.expect(&TokenKind::RightParen, "`)` after function type parameters")?;
            self.expect(&TokenKind::Arrow, "`->` in a function type")?;
            let return_type = self.parse_type_expr()?;
            let span = start.merge(return_type.span());
            return Ok(TypeExpr::Function {
                params,
                return_type: Box::new(return_type),
                span,
            });
        }

        if self.eat(&TokenKind::LeftBracket) {
            let element = self.parse_type_expr()?;
            let end = self
                .expect(&TokenKind::RightBracket, "`]` after the element type")?
                .span;
            let start = element.span();
            return Ok(TypeExpr::Array {
                element: Box::new(element),
                span: start.merge(end),
            });
        }

        if self.eat(&TokenKind::LeftParen) {
            let start = self.tokens[self.index - 1].span;
            let mut elements = Vec::new();
            if !self.check(&TokenKind::RightParen) {
                loop {
                    elements.push(self.parse_type_expr()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                    if self.check(&TokenKind::RightParen) {
                        break;
                    }
                }
            }
            let end = self
                .expect(&TokenKind::RightParen, "`)` after the tuple type")?
                .span;
            return Ok(TypeExpr::Tuple {
                elements,
                span: start.merge(end),
            });
        }

        let (name, span) = self.expect_identifier("a type name")?;
        if name == "dyn" {
            let (trait_name, trait_span) = self.expect_identifier("a trait name")?;
            return Ok(TypeExpr::TraitObject {
                name: trait_name,
                span: span.merge(trait_span),
            });
        }
        if name == "Result" && self.check(&TokenKind::LeftBracket) {
            self.advance();
            let ok = self.parse_type_expr()?;
            self.expect(&TokenKind::Comma, "`,` between Result ok and error types")?;
            let error = self.parse_type_expr()?;
            let end = self
                .expect(&TokenKind::RightBracket, "`]` after Result type parameters")?
                .span;
            return Ok(TypeExpr::Result {
                ok: Box::new(ok),
                error: Box::new(error),
                span: span.merge(end),
            });
        }
        if name == "Option" && self.check(&TokenKind::LeftBracket) {
            self.advance();
            let inner = self.parse_type_expr()?;
            let end = self
                .expect(
                    &TokenKind::RightBracket,
                    "`]` after the Option type parameter",
                )?
                .span;
            return Ok(TypeExpr::Option {
                inner: Box::new(inner),
                span: span.merge(end),
            });
        }
        if name == "Map" && self.check(&TokenKind::LeftBracket) {
            self.advance();
            let key = self.parse_type_expr()?;
            self.expect(&TokenKind::Comma, "`,` between map key and value types")?;
            let value = self.parse_type_expr()?;
            let end = self
                .expect(&TokenKind::RightBracket, "`]` after map type parameters")?
                .span;
            return Ok(TypeExpr::Map {
                key: Box::new(key),
                value: Box::new(value),
                span: span.merge(end),
            });
        }
        if self.check(&TokenKind::LeftBracket) {
            self.advance();
            let mut args = Vec::new();
            if !self.check(&TokenKind::RightBracket) {
                loop {
                    args.push(self.parse_type_expr()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                    if self.check(&TokenKind::RightBracket) {
                        break;
                    }
                }
            }
            let end = self
                .expect(&TokenKind::RightBracket, "`]` after the type arguments")?
                .span;
            return Ok(TypeExpr::Generic {
                name,
                args,
                span: span.merge(end),
            });
        }
        Ok(TypeExpr::Named { name, span })
    }

    fn parse_type_alias(&mut self) -> Result<crate::ast::TypeAliasDecl, Diagnostic> {
        let start = self.advance().span; // `type`
        let (name, name_span) = self.expect_identifier("a type alias name")?;
        self.expect(&TokenKind::Equal, "`=` after the alias name")?;
        let ty = self.parse_type_ref()?;
        let span = start.merge(ty.span());
        Ok(crate::ast::TypeAliasDecl {
            name,
            name_span,
            ty,
            span,
        })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, Diagnostic> {
        if matches!(&self.current().kind, TokenKind::Identifier(name) if name == "_") {
            self.advance();
            return Ok(Pattern::Wildcard);
        }
        if self.eat(&TokenKind::LeftParen) {
            let mut elements = Vec::new();
            if !self.check(&TokenKind::RightParen) {
                loop {
                    elements.push(self.parse_pattern()?);
                    if self.eat(&TokenKind::Comma) {
                        continue;
                    }
                    break;
                }
            }
            self.expect(&TokenKind::RightParen, "`)` after the tuple pattern")?;
            return Ok(Pattern::Tuple(elements));
        }
        let (name, _) = self.expect_identifier("a pattern variant, binding, or `_`")?;
        if self.eat(&TokenKind::LeftBrace) {
            let mut fields = Vec::new();
            while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
                let (field, _) = self.expect_identifier("a field name")?;
                let pattern = if self.eat(&TokenKind::Colon) {
                    self.parse_pattern()?
                } else {
                    Pattern::Binding(field.clone())
                };
                fields.push((field, pattern));
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
            }
            self.expect(&TokenKind::RightBrace, "`}` after the structure pattern")?;
            return Ok(Pattern::Struct { name, fields });
        }
        if self.eat(&TokenKind::LeftParen) {
            let mut fields = Vec::new();
            if !self.check(&TokenKind::RightParen) {
                loop {
                    fields.push(self.parse_pattern()?);
                    if self.eat(&TokenKind::Comma) {
                        continue;
                    }
                    break;
                }
            }
            self.expect(&TokenKind::RightParen, "`)` after the pattern fields")?;
            return Ok(Pattern::Variant {
                variant: name,
                fields,
            });
        }
        Ok(Pattern::Binding(name))
    }

    fn parse_trait(&mut self) -> Result<crate::ast::TraitDecl, Diagnostic> {
        let start = self.expect(&TokenKind::Trait, "`trait`")?.span;
        let (name, name_span) = self.expect_identifier("a trait name")?;
        self.expect(&TokenKind::LeftBrace, "`{` after the trait name")?;
        let mut associated = Vec::new();
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
            if matches!(&self.current().kind, TokenKind::Identifier(name) if name == "type") {
                self.advance();
                let (type_name, type_span) = self.expect_identifier("an associated type name")?;
                associated.push((type_name, type_span));
                continue;
            }
            let start = self.expect(&TokenKind::Fn, "a method signature")?.span;
            let (method_name, method_name_span) = self.expect_identifier("a method name")?;
            let params = self.parse_method_params(None)?;
            self.expect(&TokenKind::Arrow, "`->` followed by the return type")?;
            let return_type = self.parse_type_ref()?;
            let body = if self.check(&TokenKind::LeftBrace) {
                Some(self.parse_block()?)
            } else {
                None
            };
            let span = match &body {
                Some(body) => start.merge(body.span),
                None => start.merge(return_type.span()),
            };
            methods.push(crate::ast::TraitMethod {
                name: method_name,
                name_span: method_name_span,
                params,
                return_type,
                body,
                span,
            });
        }
        let end = self.expect(&TokenKind::RightBrace, "`}` after the trait methods")?;
        Ok(crate::ast::TraitDecl {
            name,
            name_span,
            associated,
            methods,
            span: start.merge(end.span),
        })
    }

    fn parse_impl(&mut self) -> Result<crate::ast::ImplDecl, Diagnostic> {
        let start = self.expect(&TokenKind::Impl, "`impl`")?.span;
        let (first_name, first_span) = self.expect_identifier("a trait or structure name")?;
        // `impl Trait for Struct` or the inherent form `impl Struct`.
        let (trait_name, trait_span, struct_name, struct_span) = if self.eat(&TokenKind::For) {
            let (struct_name, struct_span) = self.expect_identifier("a structure name")?;
            (first_name, first_span, struct_name, struct_span)
        } else {
            (String::new(), first_span, first_name, first_span)
        };
        self.expect(&TokenKind::LeftBrace, "`{` after the structure name")?;
        let mut associated = Vec::new();
        let mut methods = Vec::new();
        while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
            if matches!(&self.current().kind, TokenKind::Identifier(name) if name == "type") {
                self.advance();
                let (type_name, type_span) = self.expect_identifier("an associated type name")?;
                self.expect(&TokenKind::Equal, "`=` after the associated type name")?;
                let ty = self.parse_type_ref()?;
                associated.push((type_name, ty, type_span));
                continue;
            }
            methods.push(self.parse_impl_method(&struct_name)?);
        }
        let end = self.expect(&TokenKind::RightBrace, "`}` after the methods")?;
        Ok(crate::ast::ImplDecl {
            trait_name,
            trait_span,
            struct_name,
            struct_span,
            associated,
            methods,
            span: start.merge(end.span),
        })
    }

    fn parse_impl_method(&mut self, struct_name: &str) -> Result<FunctionDecl, Diagnostic> {
        let start = self.expect(&TokenKind::Fn, "a method")?.span;
        let (name, name_span) = self.expect_identifier("a method name")?;
        let params = self.parse_method_params(Some(struct_name))?;
        self.expect(&TokenKind::Arrow, "`->` followed by the return type")?;
        let return_type = self.parse_type_ref()?;
        let body = self.parse_block()?;
        let span = start.merge(body.span);
        Ok(FunctionDecl {
            name,
            name_span,
            type_params: Vec::new(),
            params,
            return_type,
            body,
            span,
        })
    }

    /// Parameters of a method: optional `self`, then `name: Type` pairs.
    fn parse_method_params(&mut self, self_type: Option<&str>) -> Result<Vec<Param>, Diagnostic> {
        self.expect(&TokenKind::LeftParen, "`(` after the method name")?;
        let mut params = Vec::new();
        if self.check(&TokenKind::SelfKw) {
            let token = self.expect(&TokenKind::SelfKw, "`self`")?;
            params.push(Param {
                name: "self".to_owned(),
                name_span: token.span,
                ty: crate::ast::TypeExpr::Named {
                    name: self_type.unwrap_or("Self").to_owned(),
                    span: token.span,
                },
            });
            if !self.eat(&TokenKind::Comma) {
                self.expect(&TokenKind::RightParen, "`)` after `self`")?;
                return Ok(params);
            }
        }
        if !self.check(&TokenKind::RightParen) {
            loop {
                let (param_name, param_span) = self.expect_identifier("a parameter name")?;
                self.expect(&TokenKind::Colon, "`:` after the parameter name")?;
                let ty = self.parse_type_ref()?;
                params.push(Param {
                    name: param_name,
                    name_span: param_span,
                    ty,
                });
                if self.eat(&TokenKind::Comma) {
                    continue;
                }
                break;
            }
        }
        self.expect(&TokenKind::RightParen, "`)` after the parameter list")?;
        Ok(params)
    }

    fn parse_block(&mut self) -> Result<Block, Diagnostic> {
        if self.depth >= MAX_PARSER_DEPTH {
            return Err(self.too_deep());
        }
        self.depth += 1;
        let result = self.parse_block_inner();
        self.depth -= 1;
        result
    }

    fn parse_block_inner(&mut self) -> Result<Block, Diagnostic> {
        let start = self.expect(&TokenKind::LeftBrace, "`{`")?.span;
        let mut statements = Vec::new();
        while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
            if self.check(&TokenKind::Fn) {
                return Err(self.error_at_current(
                    "Functions can only be declared at the top level",
                    Some("Move this function outside the block."),
                ));
            }
            let statement = self.parse_statement()?;
            self.reject_semicolon()?;
            statements.push(statement);
        }
        let end = self
            .expect(&TokenKind::RightBrace, "`}` to close the block")?
            .span;
        Ok(Block {
            statements,
            span: start.merge(end),
        })
    }

    fn parse_statement(&mut self) -> Result<Stmt, Diagnostic> {
        if self.check(&TokenKind::Let) {
            self.parse_let()
        } else if self.check(&TokenKind::If) {
            self.parse_if()
        } else if self.check(&TokenKind::While) {
            self.parse_while()
        } else if self.check(&TokenKind::For) {
            self.parse_for()
        } else if self.check(&TokenKind::Return) {
            self.parse_return()
        } else if self.check(&TokenKind::Break) {
            let span = self.advance().span;
            Ok(Stmt::Break { span })
        } else if self.check(&TokenKind::Continue) {
            let span = self.advance().span;
            Ok(Stmt::Continue { span })
        } else if self.check(&TokenKind::Struct) {
            Err(self.error_at_current(
                "Structures can only be declared at the top level",
                Some("Move this structure declaration outside the block."),
            ))
        } else {
            self.parse_expression_statement()
        }
    }

    fn parse_let(&mut self) -> Result<Stmt, Diagnostic> {
        let start = self.advance().span;
        let (name, name_span) = self.expect_identifier("a variable name")?;
        let ty = if self.eat(&TokenKind::Colon) {
            Some(self.parse_type_ref()?)
        } else {
            None
        };
        self.expect(
            &TokenKind::Equal,
            "`=` followed by the variable's initial value",
        )?;
        let value = self.parse_expression()?;
        let span = start.merge(value.span());

        Ok(Stmt::Let {
            name,
            name_span,
            ty,
            value,
            span,
        })
    }

    fn parse_if(&mut self) -> Result<Stmt, Diagnostic> {
        let start = self.advance().span;
        let condition = self.parse_expression()?;
        let then_block = self.parse_block()?;
        let else_block = if self.eat(&TokenKind::Else) {
            if self.check(&TokenKind::If) {
                let nested = self.parse_if()?;
                let span = nested.span();
                Some(Block {
                    statements: vec![nested],
                    span,
                })
            } else {
                Some(self.parse_block()?)
            }
        } else {
            None
        };
        let end = else_block
            .as_ref()
            .map(|block| block.span)
            .unwrap_or(then_block.span);
        let span = start.merge(end);

        Ok(Stmt::If {
            condition,
            then_block,
            else_block,
            span,
        })
    }

    fn parse_while(&mut self) -> Result<Stmt, Diagnostic> {
        let start = self.advance().span;
        let condition = self.parse_expression()?;
        let body = self.parse_block()?;
        let span = start.merge(body.span);
        Ok(Stmt::While {
            condition,
            body,
            span,
        })
    }

    fn parse_for(&mut self) -> Result<Stmt, Diagnostic> {
        let start = self.advance().span;
        let (variable, variable_span) = self.expect_identifier("a loop variable name")?;
        self.expect(&TokenKind::In, "`in` after the loop variable")?;
        let first = self.parse_expression()?;
        if self.check(&TokenKind::DotDot) {
            self.advance();
            let range_end = self.parse_expression()?;
            let body = self.parse_block()?;
            let span = start.merge(body.span);
            return Ok(Stmt::For {
                variable,
                variable_span,
                start: first,
                end: range_end,
                body,
                span,
            });
        }
        let body = self.parse_block()?;
        let span = start.merge(body.span);
        Ok(Stmt::ForEach {
            variable,
            variable_span,
            iterable: first,
            body,
            span,
        })
    }

    fn parse_return(&mut self) -> Result<Stmt, Diagnostic> {
        let start = self.advance().span;
        // A bare `return` is recognized when the function or block ends next.
        // Because newlines are not significant, a following expression token is
        // always treated as the return value.
        let value = if self.check(&TokenKind::RightBrace)
            || self.check(&TokenKind::Eof)
            || self.check(&TokenKind::Semicolon)
        {
            None
        } else {
            Some(self.parse_expression()?)
        };
        let span = value
            .as_ref()
            .map(|expr| start.merge(expr.span()))
            .unwrap_or(start);
        Ok(Stmt::Return { value, span })
    }

    fn parse_expression_statement(&mut self) -> Result<Stmt, Diagnostic> {
        let expr = self.parse_expression()?;
        if self.eat(&TokenKind::Equal) {
            let value = self.parse_expression()?;
            let span = expr.span().merge(value.span());
            if let Expr::Var {
                name,
                span: name_span,
            } = expr
            {
                Ok(Stmt::Assign {
                    name,
                    name_span,
                    value,
                    span,
                })
            } else if matches!(expr, Expr::FieldAccess { .. } | Expr::Index { .. }) {
                Ok(Stmt::Expr {
                    expr: Expr::Binary {
                        left: Box::new(expr),
                        op: BinaryOp::Assign,
                        right: Box::new(value),
                        span,
                    },
                    span,
                })
            } else {
                Err(
                    Diagnostic::new("E0103", "Invalid assignment target", Some(expr.span()))
                        .with_help(
                            "Only a variable, field, or indexed element can be assigned with `=`.",
                        ),
                )
            }
        } else {
            let span = expr.span();
            Ok(Stmt::Expr { expr, span })
        }
    }

    fn parse_expression(&mut self) -> Result<Expr, Diagnostic> {
        if self.depth >= MAX_PARSER_DEPTH {
            return Err(self.too_deep());
        }
        self.depth += 1;
        let result = self.parse_or();
        self.depth -= 1;
        result
    }

    fn parse_or(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_and()?;
        while self.check(&TokenKind::PipePipe) {
            let op_span = self.advance().span;
            let right = self.parse_and()?;
            let span = expr.span().merge(right.span()).merge(op_span);
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::Or,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_and(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_equality()?;
        while self.check(&TokenKind::AmpAmp) {
            let op_span = self.advance().span;
            let right = self.parse_equality()?;
            let span = expr.span().merge(right.span()).merge(op_span);
            expr = Expr::Binary {
                left: Box::new(expr),
                op: BinaryOp::And,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_equality(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_comparison()?;
        loop {
            let op = if self.check(&TokenKind::EqualEqual) {
                BinaryOp::Equal
            } else if self.check(&TokenKind::BangEqual) {
                BinaryOp::NotEqual
            } else {
                break;
            };
            let op_span = self.advance().span;
            let right = self.parse_comparison()?;
            let span = expr.span().merge(right.span()).merge(op_span);
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_comparison(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_term()?;
        loop {
            let op = if self.check(&TokenKind::Less) {
                BinaryOp::Less
            } else if self.check(&TokenKind::LessEqual) {
                BinaryOp::LessEqual
            } else if self.check(&TokenKind::Greater) {
                BinaryOp::Greater
            } else if self.check(&TokenKind::GreaterEqual) {
                BinaryOp::GreaterEqual
            } else {
                break;
            };
            let op_span = self.advance().span;
            let right = self.parse_term()?;
            let span = expr.span().merge(right.span()).merge(op_span);
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_term(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_factor()?;
        loop {
            let op = if self.check(&TokenKind::Plus) {
                BinaryOp::Add
            } else if self.check(&TokenKind::Minus) {
                BinaryOp::Subtract
            } else {
                break;
            };
            let op_span = self.advance().span;
            let right = self.parse_factor()?;
            let span = expr.span().merge(right.span()).merge(op_span);
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_factor(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_unary()?;
        loop {
            let op = if self.check(&TokenKind::Star) {
                BinaryOp::Multiply
            } else if self.check(&TokenKind::Slash) {
                BinaryOp::Divide
            } else if self.check(&TokenKind::Percent) {
                BinaryOp::Remainder
            } else {
                break;
            };
            let op_span = self.advance().span;
            let right = self.parse_unary()?;
            let span = expr.span().merge(right.span()).merge(op_span);
            expr = Expr::Binary {
                left: Box::new(expr),
                op,
                right: Box::new(right),
                span,
            };
        }
        Ok(expr)
    }

    fn parse_unary(&mut self) -> Result<Expr, Diagnostic> {
        if self.check(&TokenKind::Minus) || self.check(&TokenKind::Bang) {
            let token = self.advance();
            let op = if token.kind == TokenKind::Minus {
                UnaryOp::Negate
            } else {
                UnaryOp::Not
            };
            let operand = self.parse_unary()?;
            let span = token.span.merge(operand.span());
            return Ok(Expr::Unary {
                op,
                operand: Box::new(operand),
                span,
            });
        }
        let mut expr = self.parse_postfix()?;
        while self.eat(&TokenKind::As) {
            let ty = self.parse_type_expr()?;
            let span = expr.span().merge(ty.span());
            expr = Expr::Cast {
                expr: Box::new(expr),
                ty,
                span,
            };
        }
        Ok(expr)
    }

    fn parse_postfix(&mut self) -> Result<Expr, Diagnostic> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.eat(&TokenKind::Question) {
                let span = expr.span();
                expr = Expr::Try {
                    expr: Box::new(expr),
                    span,
                };
            } else if self.check(&TokenKind::LeftBracket) {
                self.advance();
                let index = self.parse_expression()?;
                let end = self
                    .expect(&TokenKind::RightBracket, "`]` after the index")?
                    .span;
                let span = expr.span().merge(end);
                expr = Expr::Index {
                    collection: Box::new(expr),
                    index: Box::new(index),
                    span,
                };
            } else if self.eat(&TokenKind::Dot) {
                let enum_like = matches!(
                    &expr,
                    Expr::Var { name, .. }
                        if name.chars().next().is_some_and(|ch| ch.is_uppercase())
                );
                if !enum_like
                    && matches!(self.current().kind, TokenKind::Identifier(_))
                    && matches!(self.peek_kind(), Some(TokenKind::LeftParen))
                {
                    let token = self.advance();
                    let TokenKind::Identifier(method) = token.kind else {
                        unreachable!("checked identifier");
                    };
                    self.expect(&TokenKind::LeftParen, "`(` after the method name")?;
                    let mut args = Vec::new();
                    if !self.check(&TokenKind::RightParen) {
                        loop {
                            args.push(self.parse_expression()?);
                            if self.eat(&TokenKind::Comma) {
                                continue;
                            }
                            break;
                        }
                    }
                    let end = self
                        .expect(&TokenKind::RightParen, "`)` after the call arguments")?
                        .span;
                    let span = expr.span().merge(end);
                    expr = Expr::MethodCall {
                        receiver: Box::new(expr),
                        method,
                        method_span: token.span,
                        args,
                        span,
                    };
                } else if let TokenKind::Int(value) = self.current().kind {
                    let token = self.advance();
                    let span = expr.span().merge(token.span);
                    expr = Expr::Index {
                        collection: Box::new(expr),
                        index: Box::new(Expr::Int {
                            value,
                            span: token.span,
                        }),
                        span,
                    };
                } else {
                    let enum_name = match &expr {
                        Expr::Var { name, .. } => Some(name.clone()),
                        _ => None,
                    };
                    if enum_name
                        .as_deref()
                        .and_then(|name| name.chars().next())
                        .is_some_and(|ch| ch.is_uppercase())
                    {
                        let enum_name = enum_name.unwrap();
                        let (variant, variant_span) = self.expect_identifier("a variant name")?;
                        let mut args = Vec::new();
                        let mut end = variant_span;
                        if self.check(&TokenKind::LeftParen) {
                            self.advance();
                            if !self.check(&TokenKind::RightParen) {
                                loop {
                                    args.push(self.parse_expression()?);
                                    if self.eat(&TokenKind::Comma) {
                                        continue;
                                    }
                                    break;
                                }
                            }
                            end = self
                                .expect(&TokenKind::RightParen, "`)` after the variant payload")?
                                .span;
                        }
                        let span = expr.span().merge(end);
                        expr = Expr::EnumVariant {
                            enum_name,
                            variant,
                            args,
                            span,
                        };
                    } else {
                        let (field, field_span) = self.expect_identifier("a field name")?;
                        let span = expr.span().merge(field_span);
                        expr = Expr::FieldAccess {
                            object: Box::new(expr),
                            field,
                            field_span,
                            span,
                        };
                    }
                }
            } else {
                break;
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, Diagnostic> {
        let token = self.current().clone();
        match token.kind {
            TokenKind::Int(value) => {
                self.advance();
                Ok(Expr::Int {
                    value,
                    span: token.span,
                })
            }
            TokenKind::Float(value) => {
                self.advance();
                Ok(Expr::Float {
                    value,
                    span: token.span,
                })
            }
            TokenKind::String(value) => {
                self.advance();
                Ok(Expr::String {
                    value,
                    span: token.span,
                })
            }
            TokenKind::True | TokenKind::False => {
                self.advance();
                Ok(Expr::Bool {
                    value: token.kind == TokenKind::True,
                    span: token.span,
                })
            }
            TokenKind::Identifier(ref name) => {
                let name = name.clone();
                self.advance();
                if self.check(&TokenKind::Dot)
                    && name.chars().next().is_some_and(|ch| ch.is_lowercase())
                    && matches!(
                        self.tokens.get(self.index + 1),
                        Some(Token {
                            kind: TokenKind::Identifier(_),
                            ..
                        })
                    )
                    && matches!(
                        self.tokens.get(self.index + 2),
                        Some(Token {
                            kind: TokenKind::LeftParen,
                            ..
                        })
                    )
                {
                    self.advance();
                    let (member, _) = self.expect_identifier("a module member")?;
                    return self.parse_call(format!("{name}.{member}"), token.span);
                }
                if name == "Map" && self.check(&TokenKind::LeftBracket) {
                    self.advance();
                    let mut entries = Vec::new();
                    if !self.check(&TokenKind::RightBracket) {
                        loop {
                            let key = self.parse_expression()?;
                            self.expect(&TokenKind::Colon, "`:` between map key and value")?;
                            let value = self.parse_expression()?;
                            entries.push((key, value));
                            if !self.eat(&TokenKind::Comma) {
                                break;
                            }
                            if self.check(&TokenKind::RightBracket) {
                                break;
                            }
                        }
                    }
                    let end = self
                        .expect(&TokenKind::RightBracket, "`]` after the map entries")?
                        .span;
                    Ok(Expr::Map {
                        entries,
                        span: token.span.merge(end),
                    })
                } else if self.check(&TokenKind::LeftBrace)
                    && self.allow_struct_literal
                    && name.chars().next().is_some_and(|ch| ch.is_uppercase())
                {
                    self.parse_struct_literal(name, token.span, token.span)
                } else if self.check(&TokenKind::LeftParen) {
                    self.parse_call(name, token.span)
                } else {
                    Ok(Expr::Var {
                        name,
                        span: token.span,
                    })
                }
            }
            TokenKind::SelfKw => {
                self.advance();
                Ok(Expr::Var {
                    name: "self".to_owned(),
                    span: token.span,
                })
            }
            TokenKind::Struct if self.allow_struct_literal => {
                self.advance();
                let (name, name_span) = self.expect_identifier("a structure name")?;
                self.parse_struct_literal(name, name_span, token.span)
            }
            TokenKind::LeftBracket => {
                self.advance();
                let mut elements = Vec::new();
                if !self.check(&TokenKind::RightBracket) {
                    loop {
                        elements.push(self.parse_expression()?);
                        if !self.eat(&TokenKind::Comma) {
                            break;
                        }
                        if self.check(&TokenKind::RightBracket) {
                            break;
                        }
                    }
                }
                let end = self
                    .expect(&TokenKind::RightBracket, "`]` after the array elements")?
                    .span;
                Ok(Expr::Array {
                    elements,
                    span: token.span.merge(end),
                })
            }
            TokenKind::LeftParen => {
                self.advance();
                if self.check(&TokenKind::RightParen) {
                    let end = self.advance().span;
                    return Ok(Expr::Tuple {
                        elements: Vec::new(),
                        span: token.span.merge(end),
                    });
                }
                let first = self.parse_expression()?;
                if self.check(&TokenKind::Comma) {
                    let mut elements = vec![first];
                    while self.eat(&TokenKind::Comma) {
                        if self.check(&TokenKind::RightParen) {
                            break;
                        }
                        elements.push(self.parse_expression()?);
                    }
                    let end = self
                        .expect(&TokenKind::RightParen, "`)` after the tuple elements")?
                        .span;
                    return Ok(Expr::Tuple {
                        elements,
                        span: token.span.merge(end),
                    });
                }
                self.expect(&TokenKind::RightParen, "`)` after the expression")?;
                Ok(first)
            }
            TokenKind::Fn => {
                self.advance();
                self.parse_closure(token.span)
            }
            TokenKind::Match => {
                self.advance();
                let value = self.parse_expression()?;
                self.expect(&TokenKind::LeftBrace, "`{` after `match`")?;
                let mut arms = Vec::new();
                while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
                    let pattern_token = self.current().clone();
                    let pattern = self.parse_pattern()?;
                    let guard = if self.eat(&TokenKind::If) {
                        Some(self.parse_expression()?)
                    } else {
                        None
                    };
                    self.expect(&TokenKind::EqualGreater, "`=>` after the pattern")?;
                    let body = self.parse_expression()?;
                    arms.push(MatchArm {
                        pattern,
                        pattern_span: pattern_token.span,
                        guard,
                        body,
                    });
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                let end = self
                    .expect(&TokenKind::RightBrace, "`}` after the match arms")?
                    .span;
                Ok(Expr::Match {
                    value: Box::new(value),
                    arms,
                    span: token.span.merge(end),
                })
            }
            TokenKind::Eof => Err(Diagnostic::new(
                "E0102",
                "Unexpected end of file while parsing an expression",
                Some(token.span),
            )
            .with_help("Complete the expression before the end of the file.")),
            _ => Err(self.error_at_current("Expected an expression", None)),
        }
    }

    fn parse_struct_literal(
        &mut self,
        name: String,
        name_span: Span,
        start: Span,
    ) -> Result<Expr, Diagnostic> {
        self.expect(&TokenKind::LeftBrace, "`{` after the structure name")?;
        let mut fields = Vec::new();
        while !self.check(&TokenKind::RightBrace) && !self.check(&TokenKind::Eof) {
            let (field_name, field_span) = self.expect_identifier("a field name")?;
            self.expect(&TokenKind::Colon, "`:` after the field name")?;
            let value = self.parse_expression()?;
            fields.push((field_name, field_span, value));
            if !self.eat(&TokenKind::Comma) {
                break;
            }
        }
        let end = self
            .expect(&TokenKind::RightBrace, "`}` after the structure fields")?
            .span;
        Ok(Expr::StructLiteral {
            name,
            name_span,
            fields,
            span: start.merge(end),
        })
    }

    fn parse_closure(&mut self, start: Span) -> Result<Expr, Diagnostic> {
        self.expect(&TokenKind::LeftParen, "`(` after `fn`")?;
        let mut params = Vec::new();
        if !self.check(&TokenKind::RightParen) {
            loop {
                let (name, name_span) = self.expect_identifier("a parameter name")?;
                self.expect(&TokenKind::Colon, "`:` after the parameter name")?;
                let ty = self.parse_type_expr()?;
                params.push(Param {
                    name,
                    name_span,
                    ty,
                });
                if !self.eat(&TokenKind::Comma) {
                    break;
                }
                if self.check(&TokenKind::RightParen) {
                    break;
                }
            }
        }
        self.expect(&TokenKind::RightParen, "`)` after the parameter list")?;
        self.expect(&TokenKind::Arrow, "`->` followed by the return type")?;
        let return_type = self.parse_type_expr()?;
        let body = self.parse_block()?;
        let span = start.merge(body.span);
        Ok(Expr::Closure {
            params,
            return_type,
            body,
            span,
        })
    }

    fn parse_call(&mut self, name: String, name_span: Span) -> Result<Expr, Diagnostic> {
        self.expect(&TokenKind::LeftParen, "`(` after the function name")?;
        let mut args = Vec::new();
        if !self.check(&TokenKind::RightParen) {
            loop {
                args.push(self.parse_expression()?);
                if self.eat(&TokenKind::Comma) {
                    if self.check(&TokenKind::RightParen) {
                        break;
                    }
                    continue;
                }
                break;
            }
        }
        let end = self
            .expect(&TokenKind::RightParen, "`)` after the call arguments")?
            .span;
        Ok(Expr::Call {
            name,
            name_span,
            args,
            span: name_span.merge(end),
        })
    }

    fn current(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.tokens.get(self.index + 1).map(|token| &token.kind)
    }

    fn check(&self, kind: &TokenKind) -> bool {
        discriminant(&self.current().kind) == discriminant(kind)
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, TokenKind::Eof) {
            self.index += 1;
        }
        token
    }

    fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.check(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: &TokenKind, description: &str) -> Result<Token, Diagnostic> {
        if self.check(kind) {
            Ok(self.advance())
        } else {
            Err(self.expected_error(kind, description))
        }
    }

    fn expect_identifier(&mut self, description: &str) -> Result<(String, Span), Diagnostic> {
        if let TokenKind::Identifier(name) = &self.current().kind {
            let name = name.clone();
            let span = self.current().span;
            self.advance();
            Ok((name, span))
        } else {
            Err(self.error_at_current(
                format!(
                    "Expected {description}, found {}",
                    self.current().kind.label()
                ),
                Some("Use letters, digits, and underscores, starting with a letter or underscore."),
            ))
        }
    }

    fn expected_error(&self, _kind: &TokenKind, description: &str) -> Diagnostic {
        let token = self.current();
        if matches!(token.kind, TokenKind::Eof) {
            Diagnostic::new(
                "E0102",
                format!("Unexpected end of file: expected {description}"),
                Some(token.span),
            )
            .with_help("The file ends before this construct is complete.")
        } else {
            Diagnostic::new(
                "E0101",
                format!("Expected {description}, found {}", token.kind.label()),
                Some(token.span),
            )
        }
    }

    fn error_at_current(&self, message: impl Into<String>, help: Option<&str>) -> Diagnostic {
        let mut diagnostic = Diagnostic::new("E0101", message, Some(self.current().span));
        if let Some(help) = help {
            diagnostic = diagnostic.with_help(help);
        }
        diagnostic
    }

    fn reject_semicolon(&self) -> Result<(), Diagnostic> {
        if self.check(&TokenKind::Semicolon) {
            return Err(Diagnostic::new(
                "E0105",
                "Semicolons are not part of TURCH syntax",
                Some(self.current().span),
            )
            .with_help(
                "Remove the `;`. TURCH statements are separated by line breaks and braces.",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn parse_source(source: &str) -> Result<Program, Vec<Diagnostic>> {
        parse(&lex(source).unwrap())
    }

    #[test]
    fn parses_language_shape() {
        let program = parse_source(
            r#"
            fn add(a: Int, b: Int) -> Int {
                return a + b
            }
            let result: Int = add(2, 3)
            if result > 0 {
                print(result)
            } else {
                print("no")
            }
            for n in 1..3 {
                print(n)
            }
            "#,
        )
        .unwrap();
        assert_eq!(program.items.len(), 4);
        assert!(matches!(program.items[0], Item::Function(_)));
    }

    #[test]
    fn applies_operator_precedence() {
        let program = parse_source("let x = 1 + 2 * 3 == 7 && true").unwrap();
        let Item::Statement(Stmt::Let { value, .. }) = &program.items[0] else {
            panic!("expected let statement");
        };
        let Expr::Binary { op, .. } = value else {
            panic!("expected binary expression");
        };
        assert_eq!(*op, BinaryOp::And);
    }

    #[test]
    fn parses_else_if_chain() {
        let program = parse_source("if true { } else if false { } else { }").unwrap();
        let Item::Statement(Stmt::If { else_block, .. }) = &program.items[0] else {
            panic!("expected if");
        };
        assert_eq!(else_block.as_ref().unwrap().statements.len(), 1);
    }

    #[test]
    fn rejects_invalid_assignment_target() {
        let errors = parse_source("1 = 2").unwrap_err();
        assert_eq!(errors[0].code, "E0103");
    }

    #[test]
    fn rejects_semicolons_with_help() {
        let errors = parse_source("let x = 1;").unwrap_err();
        assert_eq!(errors[0].code, "E0105");
    }

    #[test]
    fn reports_unclosed_block_at_eof() {
        let errors = parse_source("if true { print(1)").unwrap_err();
        assert_eq!(errors[0].code, "E0102");
        assert!(errors[0].message.contains("expected `}`"));
    }

    #[test]
    fn rejects_nested_functions() {
        let errors = parse_source("fn outer() -> Void { fn inner() -> Void { } }").unwrap_err();
        assert!(errors[0].message.contains("top level"));
    }

    #[test]
    fn parses_structures_and_collections() {
        let program = parse_source(
            r#"
            struct User { name: String, age: Int, }
            let user = User { name: "Enes", age: 17 }
            let numbers = [1, 2, 3]
            let pair = ("a", 1)
            print(user.name)
            print(numbers[0])
            print(pair.1)
            "#,
        )
        .unwrap();
        assert!(matches!(program.items[0], Item::Struct(_)));
    }
}

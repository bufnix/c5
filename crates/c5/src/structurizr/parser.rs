use std::collections::HashMap;

use crate::error::{Error, ErrorKind};
use crate::ir::{
    Archetype, ArchetypeKind, AutoLayout, ComponentsDirective, Directives, DocsDirective,
    DynamicStep, DynamicStepTarget, Element, ElementKind, FilterMode, HealthCheck, IdentifierScope,
    ImageSource, ImpliedRelationships, LayoutDirection, Perspective, PluginDirective, Relationship,
    RemovedRelationship, ScriptDirective, Selector, SelectorKind, StyleRule, StyleRuleKind,
    UserPermission, UserRole, View, ViewKind, ViewScope, ViewSelector, Visibility, Workspace,
    WorkspaceScope, normalize_style_attribute, normalize_terminology_key,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenKind {
    Word(String),
    Quoted(String),
    LBrace,
    RBrace,
    Equals,
    Arrow,
    RemoveArrow,
    ArchetypeArrow(String),
    ScriptBody(Vec<String>),
    Newline,
    Semicolon,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    line: usize,
    start: usize,
    end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockContext {
    Model,
    Person,
    SoftwareSystem,
    Container,
    Component,
    CustomElement,
    Environment,
    Node,
    Infra,
    Instance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StyleBucket {
    Default,
    Light,
    Dark,
}

pub fn parse_official(input: &str) -> Result<Workspace, Error> {
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        source: input,
        tokens,
        pos: 0,
        saw_instance_of: false,
    };
    let mut workspace = parser.parse_document()?;
    if parser.saw_instance_of {
        resolve_instance_of_kinds(&mut workspace);
    }
    Ok(workspace)
}

fn tokenize(input: &str) -> Result<Vec<Token>, Error> {
    let mut tokens = Vec::new();
    let bytes = input.as_bytes();
    let mut i = if input.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    let mut line = 1usize;
    let mut at_line_start = true;

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b' ' | b'\t' => {
                i += 1;
            }
            b'\r' => {
                let start = i;
                i += 1;
                if i < bytes.len() && bytes[i] == b'\n' {
                    i += 1;
                }
                tokens.push(Token {
                    kind: TokenKind::Newline,
                    line,
                    start,
                    end: i,
                });
                line += 1;
                at_line_start = true;
            }
            b'\n' => {
                tokens.push(Token {
                    kind: TokenKind::Newline,
                    line,
                    start: i,
                    end: i + 1,
                });
                i += 1;
                line += 1;
                at_line_start = true;
            }
            b'\\' if i + 1 < bytes.len() && matches!(bytes[i + 1], b'\n' | b'\r') => {
                i += 1;
                if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 2;
                } else {
                    i += 1;
                }
                line += 1;
            }
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'/' => {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
            }
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'*' => {
                let start_line = line;
                i += 2;
                let mut closed = false;
                while i + 1 < bytes.len() {
                    if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        i += 2;
                        closed = true;
                        break;
                    }
                    if bytes[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
                if !closed {
                    return Err(Error::new(
                        ErrorKind::UnexpectedEof,
                        start_line,
                        "/*",
                        "unterminated block comment",
                    ));
                }
            }
            b'#' if at_line_start
                || i + 1 >= bytes.len()
                || matches!(bytes[i + 1], b' ' | b'\t' | b'\r' | b'\n') =>
            {
                i += 1;
                while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
            }
            b'{' => {
                if follows_script_header(&tokens) {
                    let start = i;
                    let start_line = line;
                    let body = lex_script_body(input, &mut i, &mut line)?;
                    tokens.push(Token {
                        kind: TokenKind::ScriptBody(body),
                        line: start_line,
                        start,
                        end: i,
                    });
                } else {
                    tokens.push(Token {
                        kind: TokenKind::LBrace,
                        line,
                        start: i,
                        end: i + 1,
                    });
                    i += 1;
                }
                at_line_start = false;
            }
            b'}' => {
                tokens.push(Token {
                    kind: TokenKind::RBrace,
                    line,
                    start: i,
                    end: i + 1,
                });
                i += 1;
                at_line_start = false;
            }
            b';' => {
                tokens.push(Token {
                    kind: TokenKind::Semicolon,
                    line,
                    start: i,
                    end: i + 1,
                });
                i += 1;
                at_line_start = false;
            }
            b'"' => {
                let start = i;
                let (value, next_pos) = lex_quoted(input, i, line)?;
                tokens.push(Token {
                    kind: TokenKind::Quoted(value),
                    line,
                    start,
                    end: next_pos,
                });
                i = next_pos;
                at_line_start = false;
            }
            _ => {
                let start = i;
                while i < bytes.len() {
                    let c = bytes[i];
                    if matches!(c, b' ' | b'\t' | b'\r' | b'\n' | b'{' | b'}' | b';' | b'"') {
                        break;
                    }
                    i += 1;
                }
                let raw = &input[start..i];
                let kind = classify_word(raw);
                tokens.push(Token {
                    kind,
                    line,
                    start,
                    end: i,
                });
                at_line_start = false;
            }
        }
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        line,
        start: input.len(),
        end: input.len(),
    });
    Ok(tokens)
}

fn follows_script_header(tokens: &[Token]) -> bool {
    let len = tokens.len();
    if len < 2 {
        return false;
    }
    let has_target = matches!(
        tokens[len - 1].kind,
        TokenKind::Word(_) | TokenKind::Quoted(_)
    );
    let has_script = matches!(
        &tokens[len - 2].kind,
        TokenKind::Word(w) if w.eq_ignore_ascii_case("!script")
    );
    if !has_target || !has_script {
        return false;
    }
    len == 2
        || matches!(
            tokens[len - 3].kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::LBrace | TokenKind::RBrace
        )
}

fn lex_script_body(input: &str, pos: &mut usize, line: &mut usize) -> Result<Vec<String>, Error> {
    let bytes = input.as_bytes();
    let start_line = *line;
    *pos += 1;
    let body_start = *pos;
    let mut depth = 1usize;

    while *pos < bytes.len() && depth > 0 {
        let b = bytes[*pos];
        match b {
            b'{' => {
                depth += 1;
                *pos += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    let body_end = *pos;
                    *pos += 1;
                    let raw = &input[body_start..body_end];
                    let lines = raw
                        .split('\n')
                        .map(|l| l.strip_suffix('\r').unwrap_or(l).trim())
                        .filter(|l| !l.is_empty())
                        .map(str::to_owned)
                        .collect();
                    return Ok(lines);
                }
                *pos += 1;
            }
            b'\n' => {
                *line += 1;
                *pos += 1;
            }
            b'"' | b'\'' => {
                let quote = b;
                *pos += 1;
                while *pos < bytes.len() {
                    let c = bytes[*pos];
                    if c == b'\\' && *pos + 1 < bytes.len() {
                        if bytes[*pos + 1] == b'\n' {
                            *line += 1;
                        }
                        *pos += 2;
                    } else if c == quote {
                        *pos += 1;
                        break;
                    } else {
                        if c == b'\n' {
                            *line += 1;
                        }
                        *pos += 1;
                    }
                }
            }
            b'/' if *pos + 1 < bytes.len() && bytes[*pos + 1] == b'/' => {
                *pos += 2;
                while *pos < bytes.len() && bytes[*pos] != b'\n' {
                    *pos += 1;
                }
            }
            b'/' if *pos + 1 < bytes.len() && bytes[*pos + 1] == b'*' => {
                *pos += 2;
                while *pos + 1 < bytes.len() {
                    if bytes[*pos] == b'*' && bytes[*pos + 1] == b'/' {
                        *pos += 2;
                        break;
                    }
                    if bytes[*pos] == b'\n' {
                        *line += 1;
                    }
                    *pos += 1;
                }
            }
            _ => {
                *pos += 1;
            }
        }
    }

    Err(Error::new(
        ErrorKind::UnexpectedEof,
        start_line,
        "{",
        "unterminated `!script` block",
    ))
}

fn lex_quoted(input: &str, start: usize, line: usize) -> Result<(String, usize), Error> {
    let mut out = String::new();
    let rest = &input[start + 1..];
    let mut chars = rest.char_indices();

    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => return Ok((out, start + 1 + idx + 1)),
            '\n' | '\r' => {
                return Err(Error::new(
                    ErrorKind::UnterminatedString,
                    line,
                    &input[start..start + 1 + idx],
                    "unterminated string literal",
                ));
            }
            '\\' => {
                let Some((_, escaped)) = chars.next() else {
                    return Err(Error::new(
                        ErrorKind::UnterminatedString,
                        line,
                        &input[start..],
                        "unterminated escape sequence in string",
                    ));
                };
                match escaped {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }

    Err(Error::new(
        ErrorKind::UnterminatedString,
        line,
        &input[start..],
        "unterminated string literal",
    ))
}

fn classify_word(raw: &str) -> TokenKind {
    match raw {
        "=" => TokenKind::Equals,
        "->" => TokenKind::Arrow,
        "-/>" => TokenKind::RemoveArrow,
        _ => {
            if let Some(inner) = raw.strip_prefix("--").and_then(|s| s.strip_suffix("->"))
                && !inner.is_empty()
                && inner
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
            {
                TokenKind::ArchetypeArrow(inner.to_owned())
            } else {
                TokenKind::Word(raw.to_owned())
            }
        }
    }
}

fn non_empty(value: String) -> Option<String> {
    if value.is_empty() { None } else { Some(value) }
}

fn parse_u32(value: &str, line: usize) -> Result<u32, Error> {
    value.parse::<u32>().map_err(|_| {
        Error::new(
            ErrorKind::InvalidValue,
            line,
            value,
            "expected unsigned integer",
        )
    })
}

fn split_csv(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    pos: usize,
    saw_instance_of: bool,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("lexer always emits Eof"))
    }

    fn peek_at(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset)
    }

    fn advance(&mut self) -> Token {
        let tok = self.peek().clone();
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
        tok
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn is_stmt_end(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::Newline | TokenKind::Semicolon | TokenKind::RBrace | TokenKind::Eof
        )
    }

    fn is_arg_end(&self) -> bool {
        matches!(
            self.peek().kind,
            TokenKind::LBrace
                | TokenKind::RBrace
                | TokenKind::Newline
                | TokenKind::Semicolon
                | TokenKind::Eof
        )
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek().kind, TokenKind::Newline | TokenKind::Semicolon) {
            self.advance();
        }
    }

    fn consume_stmt_end(&mut self) -> Result<(), Error> {
        match self.peek().kind {
            TokenKind::Newline | TokenKind::Semicolon => {
                self.advance();
                Ok(())
            }
            TokenKind::RBrace | TokenKind::Eof => Ok(()),
            _ => Err(self.err_here(ErrorKind::UnexpectedToken, "expected end of statement")),
        }
    }

    fn eat_lbrace(&mut self) -> bool {
        if matches!(self.peek().kind, TokenKind::LBrace) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_lbrace(&mut self) -> Result<(), Error> {
        if matches!(self.peek().kind, TokenKind::LBrace) {
            self.advance();
            Ok(())
        } else {
            Err(self.err_here(ErrorKind::UnexpectedToken, "expected `{`"))
        }
    }

    fn expect_rbrace(&mut self) -> Result<(), Error> {
        if matches!(self.peek().kind, TokenKind::RBrace) {
            self.advance();
            Ok(())
        } else {
            Err(self.err_here(ErrorKind::UnexpectedToken, "expected `}`"))
        }
    }

    fn token_text(&self, tok: &Token) -> &'a str {
        &self.source[tok.start..tok.end]
    }

    fn err_here(&self, kind: ErrorKind, message: impl Into<String>) -> Error {
        let tok = self.peek();
        Error::new(kind, tok.line, self.token_text(tok), message)
    }

    fn is_keyword(&self, expected: &str) -> bool {
        matches!(
            &self.peek().kind,
            TokenKind::Word(w) if w.eq_ignore_ascii_case(expected)
        )
    }

    fn parse_word(&mut self) -> Result<String, Error> {
        match self.peek().kind.clone() {
            TokenKind::Word(w) => {
                self.advance();
                Ok(w)
            }
            _ => Err(self.err_here(ErrorKind::UnexpectedToken, "expected identifier")),
        }
    }

    fn parse_value(&mut self) -> Result<String, Error> {
        match self.peek().kind.clone() {
            TokenKind::Quoted(s) | TokenKind::Word(s) => {
                self.advance();
                Ok(s)
            }
            _ => Err(self.err_here(ErrorKind::UnexpectedToken, "expected value")),
        }
    }

    fn parse_args(&mut self) -> Result<Vec<String>, Error> {
        let mut args = Vec::new();
        while !self.is_arg_end() {
            args.push(self.parse_value()?);
        }
        Ok(args)
    }

    fn take_assignment(&mut self) -> Option<String> {
        if let TokenKind::Word(id) = self.peek().kind.clone()
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Equals))
        {
            self.advance();
            self.advance();
            Some(id)
        } else {
            None
        }
    }

    fn is_relationship_stmt(&self) -> bool {
        let offset = if matches!(self.peek().kind, TokenKind::Word(_))
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Equals))
        {
            2
        } else {
            0
        };
        if matches!(
            self.peek_at(offset).map(|t| &t.kind),
            Some(TokenKind::Arrow | TokenKind::ArchetypeArrow(_))
        ) {
            return true;
        }
        matches!(
            self.peek_at(offset).map(|t| &t.kind),
            Some(TokenKind::Word(_) | TokenKind::Quoted(_))
        ) && matches!(
            self.peek_at(offset + 1).map(|t| &t.kind),
            Some(TokenKind::Arrow | TokenKind::ArchetypeArrow(_) | TokenKind::RemoveArrow)
        )
    }

    fn is_remove_relationship_stmt(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Word(_) | TokenKind::Quoted(_))
            && matches!(
                self.peek_at(1).map(|t| &t.kind),
                Some(TokenKind::RemoveArrow)
            )
    }

    fn is_directive_here(&self) -> bool {
        matches!(
            &self.peek().kind,
            TokenKind::Word(w) if matches!(
                w.to_ascii_lowercase().as_str(),
                "!include"
                    | "!identifiers"
                    | "!impliedrelationships"
                    | "!docs"
                    | "!adrs"
                    | "!script"
                    | "!plugin"
            )
        )
    }

    fn parse_document(&mut self) -> Result<Workspace, Error> {
        let mut ws = Workspace::default();
        self.skip_separators();
        if self.is_eof() {
            return Ok(ws);
        }

        if !self.is_keyword("workspace") {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected `workspace`"));
        }
        self.advance();

        if self.is_keyword("extends") {
            self.advance();
            ws.extends = non_empty(self.parse_value()?);
        } else {
            let args = self.parse_args()?;
            if args.len() > 2 {
                return Err(self.err_here(
                    ErrorKind::UnexpectedToken,
                    "too many arguments to `workspace`",
                ));
            }
            let mut iter = args.into_iter();
            ws.name = iter.next().and_then(non_empty);
            ws.description = iter.next().and_then(non_empty);
        }

        if self.eat_lbrace() {
            self.parse_workspace_body(&mut ws)?;
            self.expect_rbrace()?;
        }

        self.skip_separators();
        if !self.is_eof() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "unexpected trailing tokens after workspace",
            ));
        }

        Ok(ws)
    }

    fn parse_workspace_body(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            if self.is_directive_here() {
                self.parse_workspace_directive(&mut ws.directives)?;
                continue;
            }
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "name" => {
                    ws.name = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "description" => {
                    ws.description = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "properties" => {
                    ws.properties.extend(self.parse_properties_block()?);
                }
                "model" => {
                    self.expect_lbrace()?;
                    self.parse_model_body(ws)?;
                    self.expect_rbrace()?;
                }
                "views" => {
                    self.expect_lbrace()?;
                    self.parse_views_body(ws)?;
                    self.expect_rbrace()?;
                }
                "configuration" => {
                    self.expect_lbrace()?;
                    self.parse_configuration_body(ws)?;
                    self.expect_rbrace()?;
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        self.peek().line,
                        kw,
                        "unexpected statement inside workspace",
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_model_body(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }

            if self.is_directive_here() {
                self.parse_workspace_directive(&mut ws.directives)?;
                continue;
            }

            if self.is_remove_relationship_stmt() {
                ws.removed_relationships
                    .push(self.parse_remove_relationship()?);
                continue;
            }

            if self.is_relationship_stmt() {
                ws.relationships.push(self.parse_relationship()?);
                continue;
            }

            if self.is_selector_stmt() {
                ws.selectors.push(self.parse_selector_stmt()?);
                continue;
            }

            let id = self.take_assignment();
            let kw_tok = self.peek().clone();
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "archetypes" => {
                    if id.is_some() {
                        return Err(Error::new(
                            ErrorKind::UnexpectedToken,
                            kw_tok.line,
                            kw,
                            "`archetypes` cannot be assigned to an identifier",
                        ));
                    }
                    self.expect_lbrace()?;
                    ws.archetypes.extend(self.parse_archetypes_body()?);
                    self.expect_rbrace()?;
                }
                "group" => {
                    let group = self.parse_group_block(BlockContext::Model, &mut ws.directives)?;
                    ws.elements.push(group);
                }
                "person" => {
                    ws.elements
                        .push(self.parse_person(id.unwrap_or_default(), &mut ws.directives)?);
                }
                "softwaresystem" => {
                    ws.elements.push(
                        self.parse_software_system(id.unwrap_or_default(), &mut ws.directives)?,
                    );
                }
                "element" => {
                    ws.elements.push(
                        self.parse_custom_element(id.unwrap_or_default(), &mut ws.directives)?,
                    );
                }
                "deploymentenvironment" => {
                    ws.elements.push(self.parse_deployment_environment(
                        id.unwrap_or_default(),
                        &mut ws.directives,
                    )?);
                }
                "properties" => {
                    ws.properties.extend(self.parse_properties_block()?);
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kw_tok.line,
                        kw,
                        "unexpected statement inside model",
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_archetypes_body(&mut self) -> Result<Vec<Archetype>, Error> {
        let mut out = Vec::new();
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let Some(id) = self.take_assignment() else {
                return Err(self.err_here(
                    ErrorKind::UnexpectedToken,
                    "expected `<id> = <kind>` inside archetypes",
                ));
            };
            let kind_tok = self.peek().clone();
            let kind = match self.advance().kind {
                TokenKind::Arrow => ArchetypeKind::Relationship,
                TokenKind::Word(w) => match w.to_ascii_lowercase().as_str() {
                    "person" => ArchetypeKind::Person,
                    "softwaresystem" => ArchetypeKind::SoftwareSystem,
                    "container" => ArchetypeKind::Container,
                    "component" => ArchetypeKind::Component,
                    "deploymentnode" => ArchetypeKind::DeploymentNode,
                    "infrastructurenode" => ArchetypeKind::InfrastructureNode,
                    "element" => ArchetypeKind::CustomElement,
                    _ => {
                        return Err(Error::new(
                            ErrorKind::UnexpectedToken,
                            kind_tok.line,
                            w,
                            "unknown archetype kind",
                        ));
                    }
                },
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kind_tok.line,
                        self.token_text(&kind_tok),
                        "expected archetype kind",
                    ));
                }
            };

            let mut arch = Archetype {
                id,
                kind,
                name: None,
                description: None,
                technology: None,
                tags: Vec::new(),
                url: None,
                properties: Vec::new(),
                perspectives: Vec::new(),
            };

            let args = self.parse_args()?;
            apply_archetype_args(&mut arch, args);

            if self.eat_lbrace() {
                loop {
                    self.skip_separators();
                    if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                        break;
                    }
                    let kw_tok = self.peek().clone();
                    let kw = self.parse_word()?;
                    match kw.to_ascii_lowercase().as_str() {
                        "name" => {
                            arch.name = non_empty(self.parse_value()?);
                            self.consume_stmt_end()?;
                        }
                        "description" => {
                            arch.description = non_empty(self.parse_value()?);
                            self.consume_stmt_end()?;
                        }
                        "technology" | "metadata" => {
                            arch.technology = non_empty(self.parse_value()?);
                            self.consume_stmt_end()?;
                        }
                        "tag" | "tags" => {
                            let tag_args = self.parse_args()?;
                            for arg in tag_args {
                                arch.tags.extend(split_csv(&arg));
                            }
                            self.consume_stmt_end()?;
                        }
                        "url" => {
                            arch.url = non_empty(self.parse_value()?);
                            self.consume_stmt_end()?;
                        }
                        "properties" => {
                            arch.properties.extend(self.parse_properties_block()?);
                        }
                        "perspectives" => {
                            arch.perspectives.extend(self.parse_perspectives_block()?);
                        }
                        _ => {
                            return Err(Error::new(
                                ErrorKind::UnexpectedToken,
                                kw_tok.line,
                                kw,
                                "unexpected statement inside archetype block",
                            ));
                        }
                    }
                }
                self.expect_rbrace()?;
            } else {
                self.consume_stmt_end()?;
            }

            out.push(arch);
        }
        Ok(out)
    }

    fn parse_group_block(
        &mut self,
        ctx: BlockContext,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let name = self.parse_value()?;
        let mut group = Element::new(ElementKind::Group, String::new(), name);
        self.expect_lbrace()?;
        self.parse_element_children(&mut group, ctx, directives)?;
        self.expect_rbrace()?;
        Ok(group)
    }

    fn parse_person(&mut self, id: String, directives: &mut Directives) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected person name"));
        };
        let mut el = Element::new(ElementKind::Person, id, name);
        el.description = iter.next().and_then(non_empty);
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "too many arguments to `person`"));
        }
        self.parse_optional_element_block(&mut el, BlockContext::Person, directives)?;
        Ok(el)
    }

    fn parse_software_system(
        &mut self,
        id: String,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected softwareSystem name"));
        };
        let mut el = Element::new(ElementKind::SoftwareSystem, id, name);
        el.description = iter.next().and_then(non_empty);
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `softwareSystem`",
            ));
        }
        self.parse_optional_element_block(&mut el, BlockContext::SoftwareSystem, directives)?;
        Ok(el)
    }

    fn parse_container(
        &mut self,
        id: String,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected container name"));
        };
        let mut el = Element::new(ElementKind::Container, id, name);
        el.description = iter.next().and_then(non_empty);
        el.technology = iter.next().and_then(non_empty);
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `container`",
            ));
        }
        self.parse_optional_element_block(&mut el, BlockContext::Container, directives)?;
        Ok(el)
    }

    fn parse_component(
        &mut self,
        id: String,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected component name"));
        };
        let mut el = Element::new(ElementKind::Component, id, name);
        el.description = iter.next().and_then(non_empty);
        el.technology = iter.next().and_then(non_empty);
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `component`",
            ));
        }
        self.parse_optional_element_block(&mut el, BlockContext::Component, directives)?;
        Ok(el)
    }

    fn parse_custom_element(
        &mut self,
        id: String,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected element name"));
        };
        let mut el = Element::new(ElementKind::CustomElement, id, name);
        el.technology = iter.next().and_then(non_empty);
        el.description = iter.next().and_then(non_empty);
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `element`",
            ));
        }
        self.parse_optional_element_block(&mut el, BlockContext::CustomElement, directives)?;
        Ok(el)
    }

    fn parse_deployment_environment(
        &mut self,
        id: String,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let name = self.parse_value()?;
        let mut el = Element::new(ElementKind::DeploymentEnvironment, id, name);
        self.parse_optional_element_block(&mut el, BlockContext::Environment, directives)?;
        Ok(el)
    }

    fn parse_deployment_group(&mut self, id: String) -> Result<Element, Error> {
        let name = self.parse_value()?;
        if self.eat_lbrace() {
            self.skip_separators();
            self.expect_rbrace()?;
        } else {
            self.consume_stmt_end()?;
        }
        Ok(Element::new(ElementKind::DeploymentGroup, id, name))
    }

    fn parse_deployment_node(
        &mut self,
        id: String,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected deploymentNode name"));
        };
        let mut el = Element::new(ElementKind::DeploymentNode, id, name);
        el.description = iter.next().and_then(non_empty);
        el.technology = iter.next().and_then(non_empty);
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.instances = iter.next().and_then(non_empty);
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `deploymentNode`",
            ));
        }
        self.parse_optional_element_block(&mut el, BlockContext::Node, directives)?;
        Ok(el)
    }

    fn parse_infrastructure_node(
        &mut self,
        id: String,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "expected infrastructureNode name",
            ));
        };
        let mut el = Element::new(ElementKind::InfrastructureNode, id, name);
        el.description = iter.next().and_then(non_empty);
        el.technology = iter.next().and_then(non_empty);
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `infrastructureNode`",
            ));
        }
        self.parse_optional_element_block(&mut el, BlockContext::Infra, directives)?;
        Ok(el)
    }

    fn parse_instance(
        &mut self,
        id: String,
        kind: ElementKind,
        directives: &mut Directives,
    ) -> Result<Element, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(target) = iter.next() else {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "expected element identifier for deployment instance",
            ));
        };
        let mut el = Element::new(kind, id, String::new());
        el.instance_of = Some(target);
        if let Some(groups) = iter.next() {
            el.deployment_groups.extend(split_csv(&groups));
        }
        if let Some(tags) = iter.next() {
            el.tags.extend(split_csv(&tags));
        }
        el.url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to deployment instance",
            ));
        }
        self.parse_optional_element_block(&mut el, BlockContext::Instance, directives)?;
        Ok(el)
    }

    fn parse_health_check(&mut self) -> Result<HealthCheck, Error> {
        let line = self.peek().line;
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(name) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected healthCheck name"));
        };
        let Some(url) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected healthCheck url"));
        };
        let interval = match iter.next() {
            Some(v) => Some(parse_u32(&v, line)?),
            None => None,
        };
        let timeout = match iter.next() {
            Some(v) => Some(parse_u32(&v, line)?),
            None => None,
        };
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `healthCheck`",
            ));
        }
        self.consume_stmt_end()?;
        Ok(HealthCheck {
            name,
            url,
            interval,
            timeout,
        })
    }

    fn parse_optional_element_block(
        &mut self,
        el: &mut Element,
        ctx: BlockContext,
        directives: &mut Directives,
    ) -> Result<(), Error> {
        if self.eat_lbrace() {
            self.parse_element_children(el, ctx, directives)?;
            self.expect_rbrace()?;
        } else {
            self.consume_stmt_end()?;
        }
        Ok(())
    }

    fn parse_element_children(
        &mut self,
        el: &mut Element,
        ctx: BlockContext,
        directives: &mut Directives,
    ) -> Result<(), Error> {
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }

            if self.is_remove_relationship_stmt() {
                el.removed_relationships
                    .push(self.parse_remove_relationship()?);
                continue;
            }

            if self.is_relationship_stmt() {
                el.relationships.push(self.parse_relationship()?);
                continue;
            }

            let id = self.take_assignment();
            let kw_tok = self.peek().clone();
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "tag" | "tags" => {
                    let args = self.parse_args()?;
                    for arg in args {
                        el.tags.extend(split_csv(&arg));
                    }
                    self.consume_stmt_end()?;
                }
                "description" => {
                    el.description = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "technology" | "metadata" => {
                    el.technology = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "instances" => {
                    el.instances = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "url" => {
                    el.url = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "properties" => {
                    el.properties.extend(self.parse_properties_block()?);
                }
                "perspectives" => {
                    el.perspectives.extend(self.parse_perspectives_block()?);
                }
                "!docs" => {
                    el.docs.push(self.parse_docs_args()?);
                }
                "!adrs" => {
                    el.adrs.push(self.parse_docs_args()?);
                }
                "!components" => {
                    el.components.push(self.parse_components_block()?);
                }
                "!include" => {
                    directives.includes.push(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "!script" => {
                    directives.scripts.push(self.parse_script_directive()?);
                }
                "!plugin" => {
                    directives.plugins.push(self.parse_plugin_directive()?);
                }
                "group" => {
                    if ctx == BlockContext::Component {
                        el.group = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    } else {
                        el.children.push(self.parse_group_block(ctx, directives)?);
                    }
                }
                "person" if ctx == BlockContext::Model => {
                    el.children
                        .push(self.parse_person(id.unwrap_or_default(), directives)?);
                }
                "softwaresystem" if ctx == BlockContext::Model => {
                    el.children
                        .push(self.parse_software_system(id.unwrap_or_default(), directives)?);
                }
                "element" if ctx == BlockContext::Model => {
                    el.children
                        .push(self.parse_custom_element(id.unwrap_or_default(), directives)?);
                }
                "deploymentenvironment" if ctx == BlockContext::Model => {
                    el.children.push(
                        self.parse_deployment_environment(id.unwrap_or_default(), directives)?,
                    );
                }
                "container" if ctx == BlockContext::SoftwareSystem => {
                    el.children
                        .push(self.parse_container(id.unwrap_or_default(), directives)?);
                }
                "component" if ctx == BlockContext::Container => {
                    el.children
                        .push(self.parse_component(id.unwrap_or_default(), directives)?);
                }
                "deploymentgroup" if ctx == BlockContext::Environment => {
                    el.children
                        .push(self.parse_deployment_group(id.unwrap_or_default())?);
                }
                "deploymentnode"
                    if matches!(ctx, BlockContext::Environment | BlockContext::Node) =>
                {
                    el.children
                        .push(self.parse_deployment_node(id.unwrap_or_default(), directives)?);
                }
                "infrastructurenode" if ctx == BlockContext::Node => {
                    el.children
                        .push(self.parse_infrastructure_node(id.unwrap_or_default(), directives)?);
                }
                "softwaresysteminstance" if ctx == BlockContext::Node => {
                    el.children.push(self.parse_instance(
                        id.unwrap_or_default(),
                        ElementKind::SoftwareSystemInstance,
                        directives,
                    )?);
                }
                "containerinstance" if ctx == BlockContext::Node => {
                    el.children.push(self.parse_instance(
                        id.unwrap_or_default(),
                        ElementKind::ContainerInstance,
                        directives,
                    )?);
                }
                "instanceof" if ctx == BlockContext::Node => {
                    self.saw_instance_of = true;
                    el.children.push(self.parse_instance(
                        id.unwrap_or_default(),
                        ElementKind::ContainerInstance,
                        directives,
                    )?);
                }
                "healthcheck" if ctx == BlockContext::Instance => {
                    el.health_check = Some(self.parse_health_check()?);
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kw_tok.line,
                        kw,
                        "unexpected child statement inside element block",
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_relationship(&mut self) -> Result<Relationship, Error> {
        let id = self.take_assignment();
        let source = if matches!(
            self.peek().kind,
            TokenKind::Arrow | TokenKind::ArchetypeArrow(_)
        ) {
            None
        } else {
            let src = self.parse_value()?;
            if src.eq_ignore_ascii_case("this") {
                None
            } else {
                Some(src)
            }
        };

        let archetype = match self.advance().kind {
            TokenKind::Arrow => None,
            TokenKind::ArchetypeArrow(arch) => Some(arch),
            _ => {
                return Err(
                    self.err_here(ErrorKind::UnexpectedToken, "expected relationship arrow")
                );
            }
        };

        let destination = self.parse_value()?;
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let mut description = iter.next().and_then(non_empty);
        let mut technology = iter.next().and_then(non_empty);
        let mut tags = iter.next().map_or_else(Vec::new, |raw| split_csv(&raw));
        let mut url = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to relationship",
            ));
        }

        let mut properties = Vec::new();
        let mut perspectives = Vec::new();

        if self.eat_lbrace() {
            loop {
                self.skip_separators();
                if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                    break;
                }
                let kw_tok = self.peek().clone();
                let kw = self.parse_word()?;
                match kw.to_ascii_lowercase().as_str() {
                    "tag" | "tags" => {
                        let tag_args = self.parse_args()?;
                        for arg in tag_args {
                            tags.extend(split_csv(&arg));
                        }
                        self.consume_stmt_end()?;
                    }
                    "description" => {
                        description = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "technology" => {
                        technology = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "url" => {
                        url = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "properties" => {
                        properties.extend(self.parse_properties_block()?);
                    }
                    "perspectives" => {
                        perspectives.extend(self.parse_perspectives_block()?);
                    }
                    _ => {
                        return Err(Error::new(
                            ErrorKind::UnexpectedToken,
                            kw_tok.line,
                            kw,
                            "unexpected statement inside relationship block",
                        ));
                    }
                }
            }
            self.expect_rbrace()?;
        } else {
            self.consume_stmt_end()?;
        }

        Ok(Relationship {
            id,
            source,
            destination,
            archetype,
            description,
            technology,
            tags,
            url,
            properties,
            perspectives,
        })
    }

    fn parse_remove_relationship(&mut self) -> Result<RemovedRelationship, Error> {
        let source = self.parse_value()?;
        if !matches!(self.peek().kind, TokenKind::RemoveArrow) {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected `-/>`"));
        }
        self.advance();
        let destination = self.parse_value()?;
        self.consume_stmt_end()?;
        Ok(RemovedRelationship {
            source,
            destination,
        })
    }

    fn parse_properties_block(&mut self) -> Result<Vec<(String, String)>, Error> {
        self.expect_lbrace()?;
        let mut props = Vec::new();
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let key = self.parse_value()?;
            let rest = self.parse_args()?;
            if rest.is_empty() {
                return Err(self.err_here(ErrorKind::UnexpectedToken, "expected property value"));
            }
            let value = if rest.len() == 1 {
                rest.into_iter().next().unwrap_or_default()
            } else {
                rest.join(" ")
            };
            self.consume_stmt_end()?;
            props.push((key, value));
        }
        self.expect_rbrace()?;
        Ok(props)
    }

    fn parse_perspectives_block(&mut self) -> Result<Vec<Perspective>, Error> {
        self.expect_lbrace()?;
        let mut items = Vec::new();
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            if self.is_keyword("perspective")
                && matches!(
                    self.peek_at(1).map(|t| &t.kind),
                    Some(TokenKind::Word(_) | TokenKind::Quoted(_))
                )
                && matches!(self.peek_at(2).map(|t| &t.kind), Some(TokenKind::LBrace))
            {
                self.advance();
                let name = self.parse_value()?;
                self.expect_lbrace()?;
                let mut description = None;
                let mut value = None;
                let mut url = None;
                loop {
                    self.skip_separators();
                    if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                        break;
                    }
                    let kw_tok = self.peek().clone();
                    let kw = self.parse_word()?;
                    match kw.to_ascii_lowercase().as_str() {
                        "description" => {
                            description = non_empty(self.parse_value()?);
                            self.consume_stmt_end()?;
                        }
                        "value" => {
                            value = non_empty(self.parse_value()?);
                            self.consume_stmt_end()?;
                        }
                        "url" => {
                            url = non_empty(self.parse_value()?);
                            self.consume_stmt_end()?;
                        }
                        _ => {
                            return Err(Error::new(
                                ErrorKind::UnexpectedToken,
                                kw_tok.line,
                                kw,
                                "unexpected statement inside perspective block",
                            ));
                        }
                    }
                }
                self.expect_rbrace()?;
                items.push(Perspective {
                    name,
                    description,
                    value,
                    url,
                });
            } else {
                let name = self.parse_value()?;
                let args = self.parse_args()?;
                let mut iter = args.into_iter();
                let description = iter.next().and_then(non_empty);
                let value = iter.next().and_then(non_empty);
                if iter.next().is_some() {
                    return Err(self.err_here(
                        ErrorKind::UnexpectedToken,
                        "too many arguments to perspective",
                    ));
                }
                self.consume_stmt_end()?;
                items.push(Perspective {
                    name,
                    description,
                    value,
                    url: None,
                });
            }
        }
        self.expect_rbrace()?;
        Ok(items)
    }

    fn is_selector_stmt(&self) -> bool {
        let offset = if matches!(self.peek().kind, TokenKind::Word(_))
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Equals))
        {
            2
        } else {
            0
        };
        matches!(
            self.peek_at(offset).map(|t| &t.kind),
            Some(TokenKind::Word(w)) if matches!(
                w.to_ascii_lowercase().as_str(),
                "!element" | "!elements" | "!relationship" | "!relationships" | "!extend" | "!ref"
            )
        )
    }

    fn parse_selector_stmt(&mut self) -> Result<Selector, Error> {
        let alias = self.take_assignment();
        let kw_tok = self.peek().clone();
        let kw = self.parse_word()?;
        let kind = match kw.to_ascii_lowercase().as_str() {
            "!element" | "!extend" | "!ref" => SelectorKind::Element,
            "!elements" => SelectorKind::Elements,
            "!relationship" => SelectorKind::Relationship,
            "!relationships" => SelectorKind::Relationships,
            _ => {
                return Err(Error::new(
                    ErrorKind::UnexpectedToken,
                    kw_tok.line,
                    kw,
                    "unknown selector keyword",
                ));
            }
        };

        let expression = self.parse_value()?;
        let mut selector = Selector {
            kind,
            alias,
            expression,
            tags: Vec::new(),
            description: None,
            technology: None,
            instances: None,
            url: None,
            properties: Vec::new(),
            perspectives: Vec::new(),
            relationships: Vec::new(),
        };

        if self.eat_lbrace() {
            loop {
                self.skip_separators();
                if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                    break;
                }
                if self.is_relationship_stmt() {
                    selector.relationships.push(self.parse_relationship()?);
                    continue;
                }
                let child_tok = self.peek().clone();
                let child_kw = self.parse_word()?;
                match child_kw.to_ascii_lowercase().as_str() {
                    "tag" | "tags" => {
                        let args = self.parse_args()?;
                        for arg in args {
                            selector.tags.extend(split_csv(&arg));
                        }
                        self.consume_stmt_end()?;
                    }
                    "description" => {
                        selector.description = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "technology" | "metadata" => {
                        selector.technology = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "instances" => {
                        selector.instances = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "url" => {
                        selector.url = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "properties" => {
                        selector.properties.extend(self.parse_properties_block()?);
                    }
                    "perspectives" => {
                        selector
                            .perspectives
                            .extend(self.parse_perspectives_block()?);
                    }
                    _ => {
                        return Err(Error::new(
                            ErrorKind::UnexpectedToken,
                            child_tok.line,
                            child_kw,
                            "unexpected statement inside selector block",
                        ));
                    }
                }
            }
            self.expect_rbrace()?;
        } else {
            self.consume_stmt_end()?;
        }

        Ok(selector)
    }

    fn parse_views_body(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            if self.is_directive_here() {
                self.parse_workspace_directive(&mut ws.directives)?;
                continue;
            }
            let kw_tok = self.peek().clone();
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "systemlandscape" => {
                    ws.views.push(self.parse_system_landscape_view()?);
                }
                "systemcontext" => {
                    ws.views.push(
                        self.parse_scoped_static_view(|scope| ViewKind::SystemContext { scope })?,
                    );
                }
                "container" => {
                    ws.views.push(
                        self.parse_scoped_static_view(|scope| ViewKind::Container { scope })?,
                    );
                }
                "component" => {
                    ws.views.push(
                        self.parse_scoped_static_view(|scope| ViewKind::Component { scope })?,
                    );
                }
                "filtered" => {
                    ws.views.push(self.parse_filtered_view()?);
                }
                "dynamic" => {
                    ws.views.push(self.parse_dynamic_view()?);
                }
                "deployment" => {
                    ws.views.push(self.parse_deployment_view()?);
                }
                "custom" => {
                    ws.views.push(self.parse_custom_view()?);
                }
                "image" => {
                    ws.views.push(self.parse_image_view()?);
                }
                "styles" => {
                    self.expect_lbrace()?;
                    self.parse_styles_body(ws, StyleBucket::Default)?;
                    self.expect_rbrace()?;
                }
                "theme" | "themes" => {
                    let refs = self.parse_args()?;
                    if refs.is_empty() {
                        return Err(
                            self.err_here(ErrorKind::UnexpectedToken, "expected theme reference")
                        );
                    }
                    ws.themes.extend(refs);
                    self.consume_stmt_end()?;
                }
                "terminology" => {
                    ws.terminology.extend(self.parse_terminology_block()?);
                }
                "properties" => {
                    ws.view_properties.extend(self.parse_properties_block()?);
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kw_tok.line,
                        kw,
                        "unexpected statement inside views",
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_system_landscape_view(&mut self) -> Result<View, Error> {
        let args = self.parse_args()?;
        if args.len() > 2 {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `systemLandscape`",
            ));
        }
        let mut iter = args.into_iter();
        let mut view = View::new(ViewKind::SystemLandscape);
        view.key = iter.next().and_then(non_empty);
        view.description = iter.next().and_then(non_empty);
        self.parse_optional_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_scoped_static_view(
        &mut self,
        build_kind: impl FnOnce(String) -> ViewKind,
    ) -> Result<View, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(scope) = iter.next() else {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "expected element identifier for view scope",
            ));
        };
        let mut view = View::new(build_kind(scope));
        view.key = iter.next().and_then(non_empty);
        view.description = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "too many arguments to view"));
        }
        self.parse_optional_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_filtered_view(&mut self) -> Result<View, Error> {
        let line = self.peek().line;
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(base_key) = iter.next() else {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "expected filtered base view key",
            ));
        };
        let Some(mode_raw) = iter.next() else {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "expected `include` or `exclude` in filtered view",
            ));
        };
        let mode = match mode_raw.to_ascii_lowercase().as_str() {
            "include" => FilterMode::Include,
            "exclude" => FilterMode::Exclude,
            _ => {
                return Err(Error::new(
                    ErrorKind::InvalidValue,
                    line,
                    mode_raw,
                    "expected `include` or `exclude`",
                ));
            }
        };
        let Some(tags_raw) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected filter tags"));
        };
        let tags = split_csv(&tags_raw);
        let key = iter.next().and_then(non_empty);
        let description = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `filtered` view",
            ));
        }

        let mut view = View::new(ViewKind::Filtered {
            base_key,
            mode,
            tags,
        });
        view.key = key;
        view.description = description;
        self.parse_optional_view_meta_block(&mut view)?;
        Ok(view)
    }

    fn parse_view_scope_arg(raw: String) -> ViewScope {
        if raw == "*" {
            ViewScope::Wildcard
        } else {
            ViewScope::Element(raw)
        }
    }

    fn parse_dynamic_view(&mut self) -> Result<View, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(scope_raw) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected dynamic view scope"));
        };
        let scope = Self::parse_view_scope_arg(scope_raw);
        let key = iter.next().and_then(non_empty);
        let mut description = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `dynamic` view",
            ));
        }

        let mut steps = Vec::new();
        let mut title = None;
        let mut auto_layout = None;
        let mut default = false;
        let mut properties = Vec::new();

        if self.eat_lbrace() {
            self.parse_dynamic_block_items(
                &mut steps,
                &mut title,
                &mut description,
                &mut auto_layout,
                &mut default,
                &mut properties,
            )?;
            self.expect_rbrace()?;
        } else {
            self.consume_stmt_end()?;
        }

        let mut view = View::new(ViewKind::Dynamic { scope, steps });
        view.key = key;
        view.title = title;
        view.description = description;
        view.auto_layout = auto_layout;
        view.default = default;
        view.properties = properties;
        Ok(view)
    }

    fn parse_dynamic_block_items(
        &mut self,
        steps: &mut Vec<DynamicStep>,
        title: &mut Option<String>,
        description: &mut Option<String>,
        auto_layout: &mut Option<AutoLayout>,
        default: &mut bool,
        properties: &mut Vec<(String, String)>,
    ) -> Result<(), Error> {
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            if self.eat_lbrace() {
                self.parse_dynamic_block_items(
                    steps,
                    title,
                    description,
                    auto_layout,
                    default,
                    properties,
                )?;
                self.expect_rbrace()?;
                continue;
            }

            let next_is_arrow = matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Arrow));
            if !next_is_arrow {
                if self.is_keyword("title") {
                    self.advance();
                    *title = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                    continue;
                }
                if self.is_keyword("description") {
                    self.advance();
                    *description = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                    continue;
                }
                if self.is_keyword("autolayout") {
                    self.advance();
                    *auto_layout = Some(self.parse_autolayout_args()?);
                    self.consume_stmt_end()?;
                    continue;
                }
                if self.is_keyword("default")
                    && matches!(
                        self.peek_at(1).map(|t| &t.kind),
                        Some(
                            TokenKind::Newline
                                | TokenKind::Semicolon
                                | TokenKind::RBrace
                                | TokenKind::Eof
                        ) | None
                    )
                {
                    self.advance();
                    *default = true;
                    self.consume_stmt_end()?;
                    continue;
                }
                if self.is_keyword("properties")
                    && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::LBrace))
                {
                    self.advance();
                    properties.extend(self.parse_properties_block()?);
                    continue;
                }
            }

            let order = self.try_take_dynamic_order();
            let first = self.parse_value()?;
            if matches!(self.peek().kind, TokenKind::Arrow) {
                self.advance();
                let destination = self.parse_value()?;
                let args = self.parse_args()?;
                let mut iter = args.into_iter();
                let step_desc = iter.next().and_then(non_empty);
                let technology = iter.next().and_then(non_empty);
                if iter.next().is_some() {
                    return Err(self.err_here(
                        ErrorKind::UnexpectedToken,
                        "too many arguments to dynamic interaction step",
                    ));
                }
                self.consume_stmt_end()?;
                steps.push(DynamicStep {
                    order,
                    target: DynamicStepTarget::Interaction {
                        source: first,
                        destination,
                        technology,
                    },
                    description: step_desc,
                });
            } else {
                let args = self.parse_args()?;
                let mut iter = args.into_iter();
                let step_desc = iter.next().and_then(non_empty);
                if iter.next().is_some() {
                    return Err(self.err_here(
                        ErrorKind::UnexpectedToken,
                        "too many arguments to dynamic relationship step",
                    ));
                }
                self.consume_stmt_end()?;
                steps.push(DynamicStep {
                    order,
                    target: DynamicStepTarget::Relationship(first),
                    description: step_desc,
                });
            }
        }
        Ok(())
    }

    fn try_take_dynamic_order(&mut self) -> Option<String> {
        if let TokenKind::Word(w) = &self.peek().kind {
            if let Some(prefix) = w.strip_suffix(':')
                && !prefix.is_empty()
                && !matches!(
                    self.peek_at(1).map(|t| &t.kind),
                    Some(
                        TokenKind::Newline
                            | TokenKind::Semicolon
                            | TokenKind::RBrace
                            | TokenKind::Eof
                    ) | None
                )
            {
                let ord = prefix.to_owned();
                self.advance();
                return Some(ord);
            }
            if matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Word(c)) if c == ":") {
                let ord = w.clone();
                self.advance();
                self.advance();
                return Some(ord);
            }
        }
        None
    }

    fn parse_deployment_view(&mut self) -> Result<View, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(scope_raw) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected deployment view scope"));
        };
        let scope = Self::parse_view_scope_arg(scope_raw);
        let Some(environment) = iter.next() else {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "expected environment name in deployment view",
            ));
        };
        let mut view = View::new(ViewKind::Deployment { scope, environment });
        view.key = iter.next().and_then(non_empty);
        view.description = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `deployment` view",
            ));
        }
        self.parse_optional_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_custom_view(&mut self) -> Result<View, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let mut view = View::new(ViewKind::Custom);
        view.key = iter.next().and_then(non_empty);
        view.title = iter.next().and_then(non_empty);
        view.description = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `custom` view",
            ));
        }
        self.parse_optional_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_image_view(&mut self) -> Result<View, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(scope_raw) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected image view scope"));
        };
        let scope = Self::parse_view_scope_arg(scope_raw);
        let key = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to `image` view",
            ));
        }

        let mut source = None;
        let mut view = View::new(ViewKind::Image {
            scope,
            source: None,
        });
        view.key = key;

        if self.eat_lbrace() {
            loop {
                self.skip_separators();
                if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                    break;
                }
                let kw_tok = self.peek().clone();
                let kw = self.parse_word()?;
                match kw.to_ascii_lowercase().as_str() {
                    "plantuml" => {
                        source = Some(ImageSource::PlantUml(self.parse_value()?));
                        self.consume_stmt_end()?;
                    }
                    "mermaid" => {
                        source = Some(ImageSource::Mermaid(self.parse_value()?));
                        self.consume_stmt_end()?;
                    }
                    "image" => {
                        source = Some(ImageSource::Image(self.parse_value()?));
                        self.consume_stmt_end()?;
                    }
                    "kroki" => {
                        let format = self.parse_value()?;
                        let src = self.parse_value()?;
                        source = Some(ImageSource::Kroki {
                            format,
                            source: src,
                        });
                        self.consume_stmt_end()?;
                    }
                    "title" => {
                        view.title = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "description" => {
                        view.description = non_empty(self.parse_value()?);
                        self.consume_stmt_end()?;
                    }
                    "default" => {
                        view.default = true;
                        self.consume_stmt_end()?;
                    }
                    "properties" => {
                        view.properties.extend(self.parse_properties_block()?);
                    }
                    _ => {
                        return Err(Error::new(
                            ErrorKind::UnexpectedToken,
                            kw_tok.line,
                            kw,
                            "unexpected statement inside image view",
                        ));
                    }
                }
            }
            self.expect_rbrace()?;
        } else {
            self.consume_stmt_end()?;
        }

        if let ViewKind::Image {
            source: ref mut slot,
            ..
        } = view.kind
        {
            *slot = source;
        }
        Ok(view)
    }

    fn parse_optional_view_block(&mut self, view: &mut View) -> Result<(), Error> {
        if !self.eat_lbrace() {
            return self.consume_stmt_end();
        }
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let kw_tok = self.peek().clone();
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "include" => {
                    let mut count = 0usize;
                    while !self.is_arg_end() {
                        let tok = self.advance();
                        count += 1;
                        match tok.kind {
                            TokenKind::Word(w) if w == "*" => {
                                view.includes.push(ViewSelector::Wildcard);
                            }
                            TokenKind::Word(w) if w == "*?" => {
                                view.includes.push(ViewSelector::ReluctantWildcard);
                            }
                            TokenKind::Word(s) | TokenKind::Quoted(s) => {
                                view.includes.push(ViewSelector::Item(s));
                            }
                            _ => {
                                return Err(Error::new(
                                    ErrorKind::UnexpectedToken,
                                    tok.line,
                                    self.token_text(&tok),
                                    "expected selector in `include`",
                                ));
                            }
                        }
                    }
                    if count == 0 {
                        return Err(Error::new(
                            ErrorKind::UnexpectedToken,
                            kw_tok.line,
                            kw,
                            "expected at least one target for `include`",
                        ));
                    }
                    self.consume_stmt_end()?;
                }
                "exclude" => {
                    let items = self.parse_args()?;
                    if items.is_empty() {
                        return Err(Error::new(
                            ErrorKind::UnexpectedToken,
                            kw_tok.line,
                            kw,
                            "expected at least one target for `exclude`",
                        ));
                    }
                    for item in items {
                        view.excludes.push(ViewSelector::Item(item));
                    }
                    self.consume_stmt_end()?;
                }
                "autolayout" => {
                    view.auto_layout = Some(self.parse_autolayout_args()?);
                    self.consume_stmt_end()?;
                }
                "default" => {
                    view.default = true;
                    self.consume_stmt_end()?;
                }
                "title" => {
                    view.title = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "description" => {
                    view.description = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "properties" => {
                    view.properties.extend(self.parse_properties_block()?);
                }
                "animation" => {
                    self.expect_lbrace()?;
                    loop {
                        self.skip_separators();
                        if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                            break;
                        }
                        let frame = self.parse_args()?;
                        if !frame.is_empty() {
                            view.animations.push(frame);
                        }
                        self.consume_stmt_end()?;
                    }
                    self.expect_rbrace()?;
                }
                "animationstep" => {
                    let frame = self.parse_args()?;
                    if !frame.is_empty() {
                        view.animations.push(frame);
                    }
                    self.consume_stmt_end()?;
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kw_tok.line,
                        kw,
                        "unexpected statement inside view block",
                    ));
                }
            }
        }
        self.expect_rbrace()
    }

    fn parse_optional_view_meta_block(&mut self, view: &mut View) -> Result<(), Error> {
        if !self.eat_lbrace() {
            return self.consume_stmt_end();
        }
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let kw_tok = self.peek().clone();
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "title" => {
                    view.title = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "description" => {
                    view.description = non_empty(self.parse_value()?);
                    self.consume_stmt_end()?;
                }
                "default" => {
                    view.default = true;
                    self.consume_stmt_end()?;
                }
                "properties" => {
                    view.properties.extend(self.parse_properties_block()?);
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kw_tok.line,
                        kw,
                        "unexpected statement inside filtered view block",
                    ));
                }
            }
        }
        self.expect_rbrace()
    }

    fn parse_autolayout_args(&mut self) -> Result<AutoLayout, Error> {
        let line = self.peek().line;
        let args = self.parse_args()?;
        let mut iter = args.into_iter().peekable();

        let direction = match iter.peek().map(|s| s.to_ascii_lowercase()) {
            Some(ref d) if d == "tb" => {
                iter.next();
                Some(LayoutDirection::Tb)
            }
            Some(ref d) if d == "bt" => {
                iter.next();
                Some(LayoutDirection::Bt)
            }
            Some(ref d) if d == "lr" => {
                iter.next();
                Some(LayoutDirection::Lr)
            }
            Some(ref d) if d == "rl" => {
                iter.next();
                Some(LayoutDirection::Rl)
            }
            _ => None,
        };

        let rank_separation = match iter.next() {
            Some(v) => Some(parse_u32(&v, line)?),
            None => None,
        };
        let node_separation = match iter.next() {
            Some(v) => Some(parse_u32(&v, line)?),
            None => None,
        };
        if let Some(extra) = iter.next() {
            return Err(Error::new(
                ErrorKind::UnexpectedToken,
                line,
                extra,
                "too many arguments to `autoLayout`",
            ));
        }

        Ok(AutoLayout {
            direction,
            rank_separation,
            node_separation,
        })
    }

    fn parse_styles_body(&mut self, ws: &mut Workspace, bucket: StyleBucket) -> Result<(), Error> {
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let kw_tok = self.peek().clone();
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "light" => {
                    self.expect_lbrace()?;
                    self.parse_styles_body(ws, StyleBucket::Light)?;
                    self.expect_rbrace()?;
                }
                "dark" => {
                    self.expect_lbrace()?;
                    self.parse_styles_body(ws, StyleBucket::Dark)?;
                    self.expect_rbrace()?;
                }
                "element" => {
                    let rule = self.parse_style_rule(StyleRuleKind::Element)?;
                    push_style_rule(ws, bucket, rule);
                }
                "relationship" => {
                    let rule = self.parse_style_rule(StyleRuleKind::Relationship)?;
                    push_style_rule(ws, bucket, rule);
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kw_tok.line,
                        kw,
                        "expected `element`, `relationship`, `light`, or `dark` inside styles",
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_style_rule(&mut self, kind: StyleRuleKind) -> Result<StyleRule, Error> {
        let tag = self.parse_value()?;
        self.expect_lbrace()?;
        let mut attributes = Vec::new();
        let mut properties = Vec::new();

        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let key = self.parse_word()?;
            if key.eq_ignore_ascii_case("properties")
                && matches!(self.peek().kind, TokenKind::LBrace)
            {
                properties.extend(self.parse_properties_block()?);
                continue;
            }
            let value = if self.is_stmt_end() {
                None
            } else {
                Some(self.parse_value()?)
            };
            self.consume_stmt_end()?;
            attributes.push(normalize_style_attribute(&key, value.as_deref()));
        }
        self.expect_rbrace()?;

        Ok(StyleRule {
            kind,
            tag,
            attributes,
            properties,
        })
    }

    fn parse_terminology_block(&mut self) -> Result<Vec<(String, String)>, Error> {
        self.expect_lbrace()?;
        let mut terms = Vec::new();
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let key = normalize_terminology_key(&self.parse_word()?);
            let value = self.parse_value()?;
            self.consume_stmt_end()?;
            terms.push((key, value));
        }
        self.expect_rbrace()?;
        Ok(terms)
    }

    fn parse_configuration_body(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        loop {
            self.skip_separators();
            if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                break;
            }
            let kw_tok = self.peek().clone();
            let kw = self.parse_word()?;
            match kw.to_ascii_lowercase().as_str() {
                "scope" => {
                    let val_tok = self.peek().clone();
                    let val = self.parse_value()?;
                    ws.configuration.scope = Some(match val.to_ascii_lowercase().as_str() {
                        "landscape" => WorkspaceScope::Landscape,
                        "softwaresystem" => WorkspaceScope::SoftwareSystem,
                        "none" => WorkspaceScope::None,
                        _ => {
                            return Err(Error::new(
                                ErrorKind::InvalidValue,
                                val_tok.line,
                                val,
                                "expected `landscape`, `softwaresystem`, or `none`",
                            ));
                        }
                    });
                    self.consume_stmt_end()?;
                }
                "visibility" => {
                    let val_tok = self.peek().clone();
                    let val = self.parse_value()?;
                    ws.configuration.visibility = Some(match val.to_ascii_lowercase().as_str() {
                        "private" => Visibility::Private,
                        "public" => Visibility::Public,
                        _ => {
                            return Err(Error::new(
                                ErrorKind::InvalidValue,
                                val_tok.line,
                                val,
                                "expected `private` or `public`",
                            ));
                        }
                    });
                    self.consume_stmt_end()?;
                }
                "users" => {
                    self.expect_lbrace()?;
                    loop {
                        self.skip_separators();
                        if matches!(self.peek().kind, TokenKind::RBrace | TokenKind::Eof) {
                            break;
                        }
                        let username = self.parse_value()?;
                        let role_tok = self.peek().clone();
                        let role_str = self.parse_value()?;
                        let role = match role_str.to_ascii_lowercase().as_str() {
                            "read" => UserRole::Read,
                            "write" => UserRole::Write,
                            _ => {
                                return Err(Error::new(
                                    ErrorKind::InvalidValue,
                                    role_tok.line,
                                    role_str,
                                    "expected `read` or `write`",
                                ));
                            }
                        };
                        self.consume_stmt_end()?;
                        ws.configuration
                            .users
                            .push(UserPermission { username, role });
                    }
                    self.expect_rbrace()?;
                }
                "properties" => {
                    ws.configuration
                        .properties
                        .extend(self.parse_properties_block()?);
                }
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        kw_tok.line,
                        kw,
                        "unexpected statement inside configuration",
                    ));
                }
            }
        }
        Ok(())
    }

    fn parse_workspace_directive(&mut self, directives: &mut Directives) -> Result<(), Error> {
        let kw_tok = self.peek().clone();
        let kw = self.parse_word()?;
        match kw.to_ascii_lowercase().as_str() {
            "!include" => {
                directives.includes.push(self.parse_value()?);
                self.consume_stmt_end()
            }
            "!identifiers" => {
                let val_tok = self.peek().clone();
                let val = self.parse_value()?;
                directives.identifiers = Some(match val.to_ascii_lowercase().as_str() {
                    "hierarchical" => IdentifierScope::Hierarchical,
                    "flat" => IdentifierScope::Flat,
                    _ => {
                        return Err(Error::new(
                            ErrorKind::InvalidValue,
                            val_tok.line,
                            val,
                            "expected `hierarchical` or `flat`",
                        ));
                    }
                });
                self.consume_stmt_end()
            }
            "!impliedrelationships" => {
                let val = self.parse_value()?;
                directives.implied_relationships = Some(match val.to_ascii_lowercase().as_str() {
                    "true" => ImpliedRelationships::Enabled,
                    "false" => ImpliedRelationships::Disabled,
                    _ => ImpliedRelationships::Custom(val),
                });
                self.consume_stmt_end()
            }
            "!docs" => {
                directives.docs.push(self.parse_docs_args()?);
                Ok(())
            }
            "!adrs" => {
                directives.adrs.push(self.parse_docs_args()?);
                Ok(())
            }
            "!script" => {
                directives.scripts.push(self.parse_script_directive()?);
                Ok(())
            }
            "!plugin" => {
                directives.plugins.push(self.parse_plugin_directive()?);
                Ok(())
            }
            _ => Err(Error::new(
                ErrorKind::UnexpectedToken,
                kw_tok.line,
                kw,
                "unexpected directive",
            )),
        }
    }

    fn parse_docs_args(&mut self) -> Result<DocsDirective, Error> {
        let args = self.parse_args()?;
        let mut iter = args.into_iter();
        let Some(path) = iter.next() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected path for directive"));
        };
        let fqcn = iter.next().and_then(non_empty);
        if iter.next().is_some() {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "too many arguments to directive",
            ));
        }
        self.consume_stmt_end()?;
        Ok(DocsDirective { path, fqcn })
    }

    fn parse_components_block(&mut self) -> Result<ComponentsDirective, Error> {
        let parameters = self.parse_properties_block()?;
        Ok(ComponentsDirective { parameters })
    }

    fn parse_script_directive(&mut self) -> Result<ScriptDirective, Error> {
        let target = self.parse_value()?;
        let body = if let TokenKind::ScriptBody(lines) = self.peek().kind.clone() {
            self.advance();
            lines
        } else {
            self.consume_stmt_end()?;
            Vec::new()
        };
        Ok(ScriptDirective { target, body })
    }

    fn parse_plugin_directive(&mut self) -> Result<PluginDirective, Error> {
        let fqcn = self.parse_value()?;
        let parameters = if matches!(self.peek().kind, TokenKind::LBrace) {
            self.parse_properties_block()?
        } else {
            self.consume_stmt_end()?;
            Vec::new()
        };
        Ok(PluginDirective { fqcn, parameters })
    }
}

fn push_style_rule(ws: &mut Workspace, bucket: StyleBucket, rule: StyleRule) {
    match bucket {
        StyleBucket::Default => ws.styles.rules.push(rule),
        StyleBucket::Light => ws.styles.light.push(rule),
        StyleBucket::Dark => ws.styles.dark.push(rule),
    }
}

fn apply_archetype_args(arch: &mut Archetype, args: Vec<String>) {
    let mut iter = args.into_iter();
    match arch.kind {
        ArchetypeKind::Person | ArchetypeKind::SoftwareSystem => {
            arch.description = iter.next().and_then(non_empty);
            if let Some(tags) = iter.next() {
                arch.tags.extend(split_csv(&tags));
            }
            arch.url = iter.next().and_then(non_empty);
        }
        ArchetypeKind::Container
        | ArchetypeKind::Component
        | ArchetypeKind::DeploymentNode
        | ArchetypeKind::InfrastructureNode
        | ArchetypeKind::Relationship => {
            arch.description = iter.next().and_then(non_empty);
            arch.technology = iter.next().and_then(non_empty);
            if let Some(tags) = iter.next() {
                arch.tags.extend(split_csv(&tags));
            }
            arch.url = iter.next().and_then(non_empty);
        }
        ArchetypeKind::CustomElement => {
            arch.technology = iter.next().and_then(non_empty);
            arch.description = iter.next().and_then(non_empty);
            if let Some(tags) = iter.next() {
                arch.tags.extend(split_csv(&tags));
            }
            arch.url = iter.next().and_then(non_empty);
        }
    }
}

fn resolve_instance_of_kinds(workspace: &mut Workspace) {
    let mut path_kinds: HashMap<String, ElementKind> = HashMap::new();
    let mut flat_kinds: HashMap<String, ElementKind> = HashMap::new();
    let mut path_stack = Vec::new();
    for el in &workspace.elements {
        collect_element_kinds(el, &mut path_stack, &mut path_kinds, &mut flat_kinds);
    }
    for el in &mut workspace.elements {
        promote_software_system_instances(el, &path_kinds, &flat_kinds);
    }
}

fn collect_element_kinds(
    el: &Element,
    path_stack: &mut Vec<String>,
    path_kinds: &mut HashMap<String, ElementKind>,
    flat_kinds: &mut HashMap<String, ElementKind>,
) {
    let contributes = el.kind != ElementKind::Group && !el.id.is_empty();
    if contributes {
        path_stack.push(el.id.clone());
        path_kinds.insert(path_stack.join("."), el.kind);
        flat_kinds.entry(el.id.clone()).or_insert(el.kind);
    }
    for child in &el.children {
        collect_element_kinds(child, path_stack, path_kinds, flat_kinds);
    }
    if contributes {
        path_stack.pop();
    }
}

fn promote_software_system_instances(
    el: &mut Element,
    path_kinds: &HashMap<String, ElementKind>,
    flat_kinds: &HashMap<String, ElementKind>,
) {
    if el.kind == ElementKind::ContainerInstance
        && let Some(target) = &el.instance_of
    {
        let resolved = path_kinds.get(target).or_else(|| flat_kinds.get(target));
        if resolved == Some(&ElementKind::SoftwareSystem) {
            el.kind = ElementKind::SoftwareSystemInstance;
        }
    }
    for child in &mut el.children {
        promote_software_system_instances(child, path_kinds, flat_kinds);
    }
}

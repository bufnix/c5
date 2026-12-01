use std::collections::HashMap;

use crate::cdsl::lexer::{Token, TokenKind, is_valid_ident, tokenize};
use crate::error::{Error, ErrorKind};
use crate::ir::{
    Archetype, ArchetypeKind, AutoLayout, ComponentsDirective, DocsDirective, DynamicStep,
    DynamicStepTarget, Element, ElementKind, FilterMode, HealthCheck, IdentifierScope, ImageSource,
    ImpliedRelationships, LayoutDirection, Perspective, PluginDirective, Relationship,
    RemovedRelationship, ScriptDirective, Selector, SelectorKind, StyleRule, StyleRuleKind,
    UserPermission, UserRole, View, ViewKind, ViewScope, ViewSelector, Visibility, Workspace,
    WorkspaceScope, normalize_style_attribute, normalize_terminology_key,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Model,
    Views,
    Styles(StyleBucket),
    Cfg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StyleBucket {
    Default,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LineArrow {
    Add,
    Remove,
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

pub fn parse_cdsl(input: &str) -> Result<Workspace, Error> {
    let tokens = tokenize(input)?;
    let mut parser = Parser {
        source: input,
        tokens,
        pos: 0,
    };
    let mut workspace = parser.parse_document()?;
    resolve_instance_kinds(&mut workspace);
    Ok(workspace)
}

struct Parser<'a> {
    source: &'a str,
    tokens: Vec<Token>,
    pos: usize,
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

    fn is_newline(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Newline | TokenKind::Eof)
    }

    fn is_word(&self, expected: &str) -> bool {
        matches!(&self.peek().kind, TokenKind::Word(w) if w == expected)
    }

    fn token_text(&self, tok: &Token) -> &'a str {
        &self.source[tok.start..tok.end]
    }

    fn err_here(&self, kind: ErrorKind, message: impl Into<String>) -> Error {
        let tok = self.peek();
        Error::new(kind, tok.line, self.token_text(tok), message)
    }

    fn expect_newline(&mut self) -> Result<(), Error> {
        match self.peek().kind {
            TokenKind::Newline => {
                self.advance();
                Ok(())
            }
            TokenKind::Eof => Ok(()),
            _ => Err(self.err_here(ErrorKind::UnexpectedToken, "expected end of line")),
        }
    }

    fn eat_indent(&mut self) -> bool {
        if matches!(self.peek().kind, TokenKind::Indent) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_indent(&mut self) -> Result<(), Error> {
        if matches!(self.peek().kind, TokenKind::Indent) {
            self.advance();
            Ok(())
        } else {
            Err(self.err_here(ErrorKind::InvalidIndentation, "expected indented block"))
        }
    }

    fn expect_dedent(&mut self) -> Result<(), Error> {
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
            Ok(())
        } else {
            Err(self.err_here(
                ErrorKind::InvalidIndentation,
                "expected end of indented block",
            ))
        }
    }

    fn expect_colon(&mut self) -> Result<(), Error> {
        if matches!(self.peek().kind, TokenKind::Colon) {
            self.advance();
            Ok(())
        } else {
            Err(self.err_here(ErrorKind::UnexpectedToken, "expected `:`"))
        }
    }

    fn parse_ident(&mut self) -> Result<String, Error> {
        match self.peek().kind.clone() {
            TokenKind::Word(w) => {
                self.advance();
                Ok(w)
            }
            _ => Err(self.err_here(ErrorKind::UnexpectedToken, "expected identifier")),
        }
    }

    fn parse_atom(&mut self) -> Result<String, Error> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Quoted(s) => {
                self.advance();
                Ok(s)
            }
            TokenKind::Word(w) => {
                self.advance();
                Ok(w)
            }
            TokenKind::Hash => {
                self.advance();
                if let TokenKind::Word(w) = self.peek().kind.clone()
                    && self.peek().start == tok.end
                {
                    self.advance();
                    return Ok(format!("#{w}"));
                }
                Ok("#".to_owned())
            }
            TokenKind::Minus => {
                self.advance();
                if let TokenKind::Word(w) = self.peek().kind.clone()
                    && self.peek().start == tok.end
                {
                    self.advance();
                    return Ok(format!("-{w}"));
                }
                Ok("-".to_owned())
            }
            TokenKind::Plus => {
                self.advance();
                if let TokenKind::Word(w) = self.peek().kind.clone()
                    && self.peek().start == tok.end
                {
                    self.advance();
                    return Ok(format!("+{w}"));
                }
                Ok("+".to_owned())
            }
            TokenKind::Star => {
                self.advance();
                Ok("*".to_owned())
            }
            TokenKind::ReluctantStar => {
                self.advance();
                Ok("*?".to_owned())
            }
            _ => Err(self.err_here(ErrorKind::UnexpectedToken, "expected value")),
        }
    }

    fn parse_ref(&mut self) -> Result<String, Error> {
        self.parse_atom()
    }

    fn parse_raw_text(&mut self, stop_at_desc: bool) -> Result<String, Error> {
        let next_ends = match self.peek_at(1).map(|t| &t.kind) {
            Some(TokenKind::Newline | TokenKind::Eof) | None => true,
            Some(TokenKind::Desc(_)) => stop_at_desc,
            _ => false,
        };
        if next_ends && let TokenKind::Quoted(s) = self.peek().kind.clone() {
            self.advance();
            return Ok(s);
        }

        let mut start = None;
        let mut end = 0usize;
        while !self.is_newline() {
            if stop_at_desc && matches!(self.peek().kind, TokenKind::Desc(_)) {
                break;
            }
            let tok = self.advance();
            if start.is_none() {
                start = Some(tok.start);
            }
            end = tok.end;
        }

        let Some(first) = start else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected text"));
        };
        Ok(self.source[first..end].trim().to_owned())
    }

    fn parse_name_text(&mut self) -> Result<(String, bool), Error> {
        if let TokenKind::Quoted(s) = self.peek().kind.clone() {
            self.advance();
            return Ok((s, false));
        }

        let mut start = None;
        let mut end = 0usize;
        let mut count = 0usize;
        let mut single_word = None;

        while !matches!(
            self.peek().kind,
            TokenKind::Newline
                | TokenKind::Eof
                | TokenKind::LBracket
                | TokenKind::LParen
                | TokenKind::Hash
                | TokenKind::Desc(_)
        ) {
            let tok = self.advance();
            if start.is_none() {
                start = Some(tok.start);
            }
            end = tok.end;
            count += 1;
            if count == 1
                && let TokenKind::Word(w) = tok.kind
            {
                single_word = Some(w);
            }
        }

        let Some(first) = start else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected name"));
        };
        if count == 1
            && let Some(w) = single_word
            && is_valid_ident(&w)
        {
            return Ok((w, true));
        }
        Ok((self.source[first..end].trim().to_owned(), false))
    }

    fn parse_elem_head(&mut self) -> Result<(String, String), Error> {
        if let TokenKind::Word(id) = self.peek().kind.clone()
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Colon))
        {
            self.advance();
            self.advance();
            let (name, _) = self.parse_name_text()?;
            return Ok((id, name));
        }

        let (name, is_single_ident) = self.parse_name_text()?;
        if is_single_ident {
            Ok((name.clone(), name))
        } else {
            Ok((String::new(), name))
        }
    }

    fn parse_tech_slot(&mut self) -> Result<Option<String>, Error> {
        if !matches!(self.peek().kind, TokenKind::LBracket) {
            return Ok(None);
        }
        let open = self.advance();
        let content_start = open.end;
        loop {
            match self.peek().kind {
                TokenKind::RBracket => {
                    let close = self.advance();
                    let text = self.source[content_start..close.start].trim().to_owned();
                    return Ok(Some(text));
                }
                TokenKind::Newline | TokenKind::Eof => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        open.line,
                        &self.source[open.start..self.peek().start],
                        "unclosed `[` technology slot",
                    ));
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn parse_inst_slot(&mut self) -> Result<Option<String>, Error> {
        if !matches!(self.peek().kind, TokenKind::LParen) {
            return Ok(None);
        }
        let open = self.advance();
        let content_start = open.end;
        loop {
            match self.peek().kind {
                TokenKind::RParen => {
                    let close = self.advance();
                    let text = self.source[content_start..close.start].trim().to_owned();
                    return Ok(Some(text));
                }
                TokenKind::Newline | TokenKind::Eof => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        open.line,
                        &self.source[open.start..self.peek().start],
                        "unclosed `(` slot",
                    ));
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    fn parse_tags_slot(&mut self) -> Result<Vec<String>, Error> {
        if !matches!(self.peek().kind, TokenKind::Hash) {
            return Ok(Vec::new());
        }
        self.advance();
        self.parse_tag_items()
    }

    fn parse_tag_items(&mut self) -> Result<Vec<String>, Error> {
        let mut tags = Vec::new();
        loop {
            if matches!(
                self.peek().kind,
                TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
            ) {
                break;
            }
            if let TokenKind::Quoted(s) = self.peek().kind.clone()
                && matches!(
                    self.peek_at(1).map(|t| &t.kind),
                    Some(
                        TokenKind::Comma | TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
                    ) | None
                )
            {
                self.advance();
                tags.push(s);
            } else {
                let mut start = None;
                let mut end = 0usize;
                while !matches!(
                    self.peek().kind,
                    TokenKind::Comma | TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
                ) {
                    let tok = self.advance();
                    if start.is_none() {
                        start = Some(tok.start);
                    }
                    end = tok.end;
                }
                if let Some(first) = start {
                    let item = self.source[first..end].trim().to_owned();
                    if !item.is_empty() {
                        tags.push(item);
                    }
                }
            }

            if matches!(self.peek().kind, TokenKind::Comma) {
                self.advance();
            } else {
                break;
            }
        }

        if tags.is_empty() {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected at least one tag"));
        }
        Ok(tags)
    }

    fn parse_desc_tail(&mut self) -> Option<String> {
        if let TokenKind::Desc(s) = self.peek().kind.clone() {
            self.advance();
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        }
    }

    fn parse_u32(&mut self) -> Result<u32, Error> {
        let tok = self.peek().clone();
        match tok.kind {
            TokenKind::Word(ref w) => match w.parse::<u32>() {
                Ok(v) => {
                    self.advance();
                    Ok(v)
                }
                Err(_) => Err(Error::new(
                    ErrorKind::InvalidValue,
                    tok.line,
                    w,
                    "expected integer",
                )),
            },
            _ => Err(self.err_here(ErrorKind::InvalidValue, "expected integer")),
        }
    }

    fn try_parse_u32(&mut self) -> Option<u32> {
        if let TokenKind::Word(w) = &self.peek().kind
            && let Ok(v) = w.parse::<u32>()
        {
            self.advance();
            return Some(v);
        }
        None
    }

    fn line_has_relationship_arrow(&self) -> Option<LineArrow> {
        if let TokenKind::Word(w) = &self.peek().kind
            && w.starts_with('!')
        {
            return None;
        }
        let mut idx = self.pos;
        while let Some(tok) = self.tokens.get(idx) {
            match tok.kind {
                TokenKind::Arrow | TokenKind::ArchetypeArrow(_) => return Some(LineArrow::Add),
                TokenKind::RemoveArrow => return Some(LineArrow::Remove),
                TokenKind::Newline
                | TokenKind::Eof
                | TokenKind::LBracket
                | TokenKind::LParen
                | TokenKind::Hash
                | TokenKind::Desc(_) => return None,
                _ => idx += 1,
            }
        }
        None
    }

    fn parse_document(&mut self) -> Result<Workspace, Error> {
        let mut ws = Workspace::default();

        if self.is_word("ws") {
            self.parse_ws_header(&mut ws)?;
        }

        let mut section = Section::Model;
        while !self.is_eof() {
            if let Some(next_section) = self.try_parse_section_header()? {
                section = next_section;
                continue;
            }

            match section {
                Section::Model => self.parse_model_stmt(&mut ws)?,
                Section::Views => self.parse_view_stmt(&mut ws)?,
                Section::Styles(bucket) => self.parse_style_stmt(&mut ws, bucket)?,
                Section::Cfg => self.parse_cfg_stmt(&mut ws)?,
            }
        }

        Ok(ws)
    }

    fn parse_ws_header(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        self.advance();
        if self.is_word("extends") {
            self.advance();
            ws.extends = Some(self.parse_ref()?);
            self.expect_newline()?;
        } else {
            if !self.is_newline() && !matches!(self.peek().kind, TokenKind::Desc(_)) {
                ws.name = Some(self.parse_raw_text(true)?);
            }
            if let Some(desc) = self.parse_desc_tail() {
                ws.description = Some(desc);
            }
            self.expect_newline()?;
        }

        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                if let Some(desc) = self.parse_desc_tail() {
                    ws.description = Some(desc);
                    self.expect_newline()?;
                } else if self.is_word("props") {
                    let props = self.parse_props_stmt()?;
                    ws.properties.extend(props);
                } else if self.is_directive_word() {
                    self.parse_workspace_directive(&mut ws.directives)?;
                } else {
                    return Err(self.err_here(
                        ErrorKind::UnexpectedToken,
                        "unexpected statement in workspace header",
                    ));
                }
            }
            self.expect_dedent()?;
        }

        Ok(())
    }

    fn try_parse_section_header(&mut self) -> Result<Option<Section>, Error> {
        if self.is_word("model")
            && matches!(
                self.peek_at(1).map(|t| &t.kind),
                Some(TokenKind::Newline | TokenKind::Eof) | None
            )
        {
            self.advance();
            self.expect_newline()?;
            return Ok(Some(Section::Model));
        }

        if self.is_word("views")
            && matches!(
                self.peek_at(1).map(|t| &t.kind),
                Some(TokenKind::Newline | TokenKind::Eof) | None
            )
        {
            self.advance();
            self.expect_newline()?;
            return Ok(Some(Section::Views));
        }

        if self.is_word("styles") {
            match self.peek_at(1).map(|t| &t.kind) {
                Some(TokenKind::Newline | TokenKind::Eof) | None => {
                    self.advance();
                    self.expect_newline()?;
                    return Ok(Some(Section::Styles(StyleBucket::Default)));
                }
                Some(TokenKind::Word(w)) if w == "light" => {
                    self.advance();
                    self.advance();
                    self.expect_newline()?;
                    return Ok(Some(Section::Styles(StyleBucket::Light)));
                }
                Some(TokenKind::Word(w)) if w == "dark" => {
                    self.advance();
                    self.advance();
                    self.expect_newline()?;
                    return Ok(Some(Section::Styles(StyleBucket::Dark)));
                }
                _ => {}
            }
        }

        if self.is_word("cfg")
            && matches!(
                self.peek_at(1).map(|t| &t.kind),
                Some(TokenKind::Newline | TokenKind::Eof) | None
            )
        {
            self.advance();
            self.expect_newline()?;
            return Ok(Some(Section::Cfg));
        }

        Ok(None)
    }

    fn is_directive_word(&self) -> bool {
        matches!(
            &self.peek().kind,
            TokenKind::Word(w)
                if matches!(
                    w.as_str(),
                    "!inc" | "!ids" | "!imp" | "!docs" | "!adrs" | "!comps" | "!script" | "!plugin"
                )
        )
    }

    fn parse_model_stmt(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        if self.is_directive_word() {
            return self.parse_workspace_directive(&mut ws.directives);
        }
        if matches!(
            &self.peek().kind,
            TokenKind::Word(w) if matches!(w.as_str(), "!el" | "!els" | "!rel" | "!rels")
        ) {
            let selector = self.parse_selector_stmt()?;
            ws.selectors.push(selector);
            return Ok(());
        }
        if let Some(arrow_kind) = self.line_has_relationship_arrow() {
            return match arrow_kind {
                LineArrow::Add => {
                    let rels = self.parse_rel_stmt()?;
                    ws.relationships.extend(rels);
                    Ok(())
                }
                LineArrow::Remove => {
                    let removed = self.parse_remove_rel_stmt()?;
                    ws.removed_relationships.extend(removed);
                    Ok(())
                }
            };
        }

        let TokenKind::Word(kw) = self.peek().kind.clone() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected model statement"));
        };

        match kw.as_str() {
            "arch" => {
                let archs = self.parse_arch_stmt()?;
                ws.archetypes.extend(archs);
                Ok(())
            }
            "group" => {
                let group = self.parse_group_stmt(BlockContext::Model)?;
                ws.elements.push(group);
                Ok(())
            }
            "p" => {
                ws.elements.push(self.parse_person_stmt()?);
                Ok(())
            }
            "sys" => {
                ws.elements.push(self.parse_sys_stmt()?);
                Ok(())
            }
            "env" => {
                ws.elements.push(self.parse_env_stmt()?);
                Ok(())
            }
            "el" => {
                ws.elements.push(self.parse_custom_el_stmt()?);
                Ok(())
            }
            "props" => {
                let props = self.parse_props_stmt()?;
                ws.properties.extend(props);
                Ok(())
            }
            _ => Err(self.err_here(
                ErrorKind::UnexpectedToken,
                format!("unexpected model statement `{kw}`"),
            )),
        }
    }

    fn parse_arch_stmt(&mut self) -> Result<Vec<Archetype>, Error> {
        self.advance();
        self.expect_newline()?;
        self.expect_indent()?;
        let mut archetypes = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            let kw = self.parse_ident()?;
            let kind = match kw.as_str() {
                "p" => ArchetypeKind::Person,
                "sys" => ArchetypeKind::SoftwareSystem,
                "ct" => ArchetypeKind::Container,
                "comp" => ArchetypeKind::Component,
                "node" => ArchetypeKind::DeploymentNode,
                "infra" => ArchetypeKind::InfrastructureNode,
                "el" => ArchetypeKind::CustomElement,
                "rel" => ArchetypeKind::Relationship,
                _ => {
                    return Err(Error::new(
                        ErrorKind::UnexpectedToken,
                        self.peek().line,
                        kw,
                        "unknown archetype kind",
                    ));
                }
            };
            let id = self.parse_ident()?;
            self.expect_colon()?;
            let name = if matches!(
                self.peek().kind,
                TokenKind::LBracket
                    | TokenKind::Hash
                    | TokenKind::Desc(_)
                    | TokenKind::Newline
                    | TokenKind::Eof
            ) {
                None
            } else {
                Some(self.parse_name_text()?.0)
            };
            let technology = self.parse_tech_slot()?;
            let tags = self.parse_tags_slot()?;
            let description = self.parse_desc_tail();
            self.expect_newline()?;

            let mut arch = Archetype {
                id,
                kind,
                name,
                description,
                technology,
                tags,
                url: None,
                properties: Vec::new(),
                perspectives: Vec::new(),
            };

            if self.eat_indent() {
                while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                    if matches!(self.peek().kind, TokenKind::Hash) {
                        arch.tags.extend(self.parse_tags_slot()?);
                        self.expect_newline()?;
                    } else if let Some(desc) = self.parse_desc_tail() {
                        arch.description = Some(desc);
                        self.expect_newline()?;
                    } else if matches!(self.peek().kind, TokenKind::LBracket) {
                        arch.technology = self.parse_tech_slot()?;
                        self.expect_newline()?;
                    } else if self.is_word("url") {
                        self.advance();
                        arch.url = Some(self.parse_ref()?);
                        self.expect_newline()?;
                    } else if self.is_word("props") {
                        arch.properties.extend(self.parse_props_stmt()?);
                    } else if self.is_word("persp") {
                        arch.perspectives.extend(self.parse_persp_stmt()?);
                    } else {
                        return Err(self.err_here(
                            ErrorKind::UnexpectedToken,
                            "unexpected statement inside archetype block",
                        ));
                    }
                }
                self.expect_dedent()?;
            }
            archetypes.push(arch);
        }
        self.expect_dedent()?;
        Ok(archetypes)
    }

    fn parse_group_stmt(&mut self, ctx: BlockContext) -> Result<Element, Error> {
        self.advance();
        let name = self.parse_raw_text(false)?;
        self.expect_newline()?;
        let mut group = Element::new(ElementKind::Group, String::new(), name);
        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                self.parse_element_child(&mut group, ctx)?;
            }
            self.expect_dedent()?;
        }
        Ok(group)
    }

    fn parse_person_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::Person, id, name);
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::Person)?;
        Ok(el)
    }

    fn parse_sys_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::SoftwareSystem, id, name);
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::SoftwareSystem)?;
        Ok(el)
    }

    fn parse_ct_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        let technology = self.parse_tech_slot()?;
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::Container, id, name);
        el.technology = technology;
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::Container)?;
        Ok(el)
    }

    fn parse_comp_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        let technology = self.parse_tech_slot()?;
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::Component, id, name);
        el.technology = technology;
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::Component)?;
        Ok(el)
    }

    fn parse_custom_el_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        let technology = self.parse_tech_slot()?;
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::CustomElement, id, name);
        el.technology = technology;
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::CustomElement)?;
        Ok(el)
    }

    fn parse_env_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::DeploymentEnvironment, id, name);
        self.parse_element_block(&mut el, BlockContext::Environment)?;
        Ok(el)
    }

    fn parse_dg_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        self.expect_newline()?;
        Ok(Element::new(ElementKind::DeploymentGroup, id, name))
    }

    fn parse_node_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        let technology = self.parse_tech_slot()?;
        let instances = self.parse_inst_slot()?;
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::DeploymentNode, id, name);
        el.technology = technology;
        el.instances = instances;
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::Node)?;
        Ok(el)
    }

    fn parse_infra_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, name) = self.parse_elem_head()?;
        let technology = self.parse_tech_slot()?;
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;
        let mut el = Element::new(ElementKind::InfrastructureNode, id, name);
        el.technology = technology;
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::Infra)?;
        Ok(el)
    }

    fn parse_inst_stmt(&mut self) -> Result<Element, Error> {
        self.advance();
        let (id, target) = if let TokenKind::Word(alias) = self.peek().kind.clone()
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Colon))
        {
            self.advance();
            self.advance();
            (alias, self.parse_ident()?)
        } else {
            (String::new(), self.parse_ident()?)
        };

        let deployment_groups = self.parse_inst_slot()?.map_or_else(Vec::new, |raw| {
            raw.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        });
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;

        let mut el = Element::new(ElementKind::ContainerInstance, id, String::new());
        el.instance_of = Some(target);
        el.deployment_groups = deployment_groups;
        el.tags = tags;
        el.description = description;
        self.parse_element_block(&mut el, BlockContext::Instance)?;
        Ok(el)
    }

    fn parse_hc_stmt(&mut self) -> Result<HealthCheck, Error> {
        self.advance();
        let name = self.parse_atom()?;
        let url = self.parse_ref()?;
        let interval = if self.is_newline() {
            None
        } else {
            Some(self.parse_u32()?)
        };
        let timeout = if self.is_newline() {
            None
        } else {
            Some(self.parse_u32()?)
        };
        self.expect_newline()?;
        Ok(HealthCheck {
            name,
            url,
            interval,
            timeout,
        })
    }

    fn parse_element_block(&mut self, el: &mut Element, ctx: BlockContext) -> Result<(), Error> {
        if !self.eat_indent() {
            return Ok(());
        }
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            self.parse_element_child(el, ctx)?;
        }
        self.expect_dedent()
    }

    fn parse_element_child(&mut self, el: &mut Element, ctx: BlockContext) -> Result<(), Error> {
        if let Some(arrow_kind) = self.line_has_relationship_arrow() {
            return match arrow_kind {
                LineArrow::Add => {
                    el.relationships.extend(self.parse_rel_stmt()?);
                    Ok(())
                }
                LineArrow::Remove => {
                    el.removed_relationships
                        .extend(self.parse_remove_rel_stmt()?);
                    Ok(())
                }
            };
        }

        if matches!(self.peek().kind, TokenKind::Hash) {
            el.tags.extend(self.parse_tags_slot()?);
            return self.expect_newline();
        }
        if let Some(desc) = self.parse_desc_tail() {
            el.description = Some(desc);
            return self.expect_newline();
        }
        if matches!(self.peek().kind, TokenKind::LBracket) {
            el.technology = self.parse_tech_slot()?;
            return self.expect_newline();
        }
        if matches!(self.peek().kind, TokenKind::LParen) {
            el.instances = self.parse_inst_slot()?;
            return self.expect_newline();
        }

        let TokenKind::Word(kw) = self.peek().kind.clone() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "unexpected child token"));
        };

        match kw.as_str() {
            "url" => {
                self.advance();
                el.url = Some(self.parse_ref()?);
                self.expect_newline()
            }
            "props" => {
                el.properties.extend(self.parse_props_stmt()?);
                Ok(())
            }
            "persp" => {
                el.perspectives.extend(self.parse_persp_stmt()?);
                Ok(())
            }
            "!docs" => {
                el.docs.push(self.parse_docs_stmt()?);
                Ok(())
            }
            "!adrs" => {
                el.adrs.push(self.parse_docs_stmt()?);
                Ok(())
            }
            "!comps" => {
                el.components.push(self.parse_comps_stmt()?);
                Ok(())
            }
            "group" => {
                if ctx == BlockContext::Component {
                    self.advance();
                    el.group = Some(self.parse_raw_text(false)?);
                    self.expect_newline()
                } else {
                    el.children.push(self.parse_group_stmt(ctx)?);
                    Ok(())
                }
            }
            "p" if ctx == BlockContext::Model => {
                el.children.push(self.parse_person_stmt()?);
                Ok(())
            }
            "sys" if ctx == BlockContext::Model => {
                el.children.push(self.parse_sys_stmt()?);
                Ok(())
            }
            "el" if ctx == BlockContext::Model => {
                el.children.push(self.parse_custom_el_stmt()?);
                Ok(())
            }
            "env" if ctx == BlockContext::Model => {
                el.children.push(self.parse_env_stmt()?);
                Ok(())
            }
            "ct" if ctx == BlockContext::SoftwareSystem => {
                el.children.push(self.parse_ct_stmt()?);
                Ok(())
            }
            "comp" if ctx == BlockContext::Container => {
                el.children.push(self.parse_comp_stmt()?);
                Ok(())
            }
            "dg" if ctx == BlockContext::Environment => {
                el.children.push(self.parse_dg_stmt()?);
                Ok(())
            }
            "node" if matches!(ctx, BlockContext::Environment | BlockContext::Node) => {
                el.children.push(self.parse_node_stmt()?);
                Ok(())
            }
            "infra" if ctx == BlockContext::Node => {
                el.children.push(self.parse_infra_stmt()?);
                Ok(())
            }
            "inst" if ctx == BlockContext::Node => {
                el.children.push(self.parse_inst_stmt()?);
                Ok(())
            }
            "hc" if ctx == BlockContext::Instance => {
                el.health_check = Some(self.parse_hc_stmt()?);
                Ok(())
            }
            _ => Err(self.err_here(
                ErrorKind::UnexpectedToken,
                format!("unexpected child statement `{kw}`"),
            )),
        }
    }

    fn parse_id_list(&mut self) -> Result<Vec<String>, Error> {
        let mut ids = vec![self.parse_ident()?];
        while matches!(self.peek().kind, TokenKind::Comma) {
            self.advance();
            ids.push(self.parse_ident()?);
        }
        Ok(ids)
    }

    fn parse_rel_stmt(&mut self) -> Result<Vec<Relationship>, Error> {
        let rel_id = if let TokenKind::Word(id) = self.peek().kind.clone()
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Colon))
        {
            self.advance();
            self.advance();
            Some(id)
        } else {
            None
        };

        let sources = if matches!(
            self.peek().kind,
            TokenKind::Arrow | TokenKind::ArchetypeArrow(_)
        ) {
            vec![None]
        } else {
            self.parse_id_list()?.into_iter().map(Some).collect()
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

        let destinations = self.parse_id_list()?;
        let mut technology = self.parse_tech_slot()?;
        let mut tags = self.parse_tags_slot()?;
        let mut description = self.parse_desc_tail();
        self.expect_newline()?;

        let mut url = None;
        let mut properties = Vec::new();
        let mut perspectives = Vec::new();

        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                if matches!(self.peek().kind, TokenKind::Hash) {
                    tags.extend(self.parse_tags_slot()?);
                    self.expect_newline()?;
                } else if let Some(desc) = self.parse_desc_tail() {
                    description = Some(desc);
                    self.expect_newline()?;
                } else if matches!(self.peek().kind, TokenKind::LBracket) {
                    technology = self.parse_tech_slot()?;
                    self.expect_newline()?;
                } else if self.is_word("url") {
                    self.advance();
                    url = Some(self.parse_ref()?);
                    self.expect_newline()?;
                } else if self.is_word("props") {
                    properties.extend(self.parse_props_stmt()?);
                } else if self.is_word("persp") {
                    perspectives.extend(self.parse_persp_stmt()?);
                } else {
                    return Err(self.err_here(
                        ErrorKind::UnexpectedToken,
                        "unexpected statement inside relationship block",
                    ));
                }
            }
            self.expect_dedent()?;
        }

        let mut out = Vec::with_capacity(sources.len() * destinations.len());
        for src in &sources {
            for dst in &destinations {
                out.push(Relationship {
                    id: rel_id.clone(),
                    source: src.clone(),
                    destination: dst.clone(),
                    archetype: archetype.clone(),
                    description: description.clone(),
                    technology: technology.clone(),
                    tags: tags.clone(),
                    url: url.clone(),
                    properties: properties.clone(),
                    perspectives: perspectives.clone(),
                });
            }
        }
        Ok(out)
    }

    fn parse_remove_rel_stmt(&mut self) -> Result<Vec<RemovedRelationship>, Error> {
        let sources = self.parse_id_list()?;
        if !matches!(self.peek().kind, TokenKind::RemoveArrow) {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected `-/>`"));
        }
        self.advance();
        let destinations = self.parse_id_list()?;
        self.expect_newline()?;

        let mut out = Vec::with_capacity(sources.len() * destinations.len());
        for src in &sources {
            for dst in &destinations {
                out.push(RemovedRelationship {
                    source: src.clone(),
                    destination: dst.clone(),
                });
            }
        }
        Ok(out)
    }

    fn parse_props_stmt(&mut self) -> Result<Vec<(String, String)>, Error> {
        self.advance();
        self.expect_newline()?;
        self.expect_indent()?;
        let mut props = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            let key = self.parse_atom()?;
            let value = self.parse_raw_text(false)?;
            self.expect_newline()?;
            props.push((key, value));
        }
        self.expect_dedent()?;
        Ok(props)
    }

    fn parse_persp_stmt(&mut self) -> Result<Vec<Perspective>, Error> {
        self.advance();
        self.expect_newline()?;
        self.expect_indent()?;
        let mut items = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            let name = self.parse_atom()?;
            if self.is_newline() {
                self.expect_newline()?;
                self.expect_indent()?;
                let mut description = None;
                let mut value = None;
                let mut url = None;
                while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                    if let Some(desc) = self.parse_desc_tail() {
                        description = Some(desc);
                        self.expect_newline()?;
                    } else if self.is_word("val") {
                        self.advance();
                        value = Some(self.parse_raw_text(false)?);
                        self.expect_newline()?;
                    } else if self.is_word("url") {
                        self.advance();
                        url = Some(self.parse_ref()?);
                        self.expect_newline()?;
                    } else {
                        return Err(self.err_here(
                            ErrorKind::UnexpectedToken,
                            "unexpected statement inside perspective block",
                        ));
                    }
                }
                self.expect_dedent()?;
                items.push(Perspective {
                    name,
                    description,
                    value,
                    url,
                });
            } else {
                let value = if matches!(self.peek().kind, TokenKind::Desc(_)) {
                    None
                } else {
                    Some(self.parse_atom()?)
                };
                let description = self.parse_desc_tail();
                self.expect_newline()?;
                items.push(Perspective {
                    name,
                    description,
                    value,
                    url: None,
                });
            }
        }
        self.expect_dedent()?;
        Ok(items)
    }

    fn parse_selector_stmt(&mut self) -> Result<Selector, Error> {
        let kw = self.parse_ident()?;
        let kind = match kw.as_str() {
            "!el" => SelectorKind::Element,
            "!els" => SelectorKind::Elements,
            "!rel" => SelectorKind::Relationship,
            "!rels" => SelectorKind::Relationships,
            _ => {
                return Err(self.err_here(ErrorKind::UnexpectedToken, "unknown selector keyword"));
            }
        };

        let alias = if matches!(kind, SelectorKind::Element | SelectorKind::Relationship)
            && let TokenKind::Word(id) = self.peek().kind.clone()
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Colon))
        {
            self.advance();
            self.advance();
            Some(id)
        } else {
            None
        };

        let expression = self.parse_raw_text(false)?;
        self.expect_newline()?;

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

        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                if let Some(LineArrow::Add) = self.line_has_relationship_arrow() {
                    selector.relationships.extend(self.parse_rel_stmt()?);
                } else if matches!(self.peek().kind, TokenKind::Hash) {
                    selector.tags.extend(self.parse_tags_slot()?);
                    self.expect_newline()?;
                } else if let Some(desc) = self.parse_desc_tail() {
                    selector.description = Some(desc);
                    self.expect_newline()?;
                } else if matches!(self.peek().kind, TokenKind::LBracket) {
                    selector.technology = self.parse_tech_slot()?;
                    self.expect_newline()?;
                } else if matches!(self.peek().kind, TokenKind::LParen) {
                    selector.instances = self.parse_inst_slot()?;
                    self.expect_newline()?;
                } else if self.is_word("url") {
                    self.advance();
                    selector.url = Some(self.parse_ref()?);
                    self.expect_newline()?;
                } else if self.is_word("props") {
                    selector.properties.extend(self.parse_props_stmt()?);
                } else if self.is_word("persp") {
                    selector.perspectives.extend(self.parse_persp_stmt()?);
                } else {
                    return Err(self.err_here(
                        ErrorKind::UnexpectedToken,
                        "unexpected statement inside selector block",
                    ));
                }
            }
            self.expect_dedent()?;
        }

        Ok(selector)
    }

    fn parse_view_stmt(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        if self.is_directive_word() {
            return self.parse_workspace_directive(&mut ws.directives);
        }

        let TokenKind::Word(kw) = self.peek().kind.clone() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected view statement"));
        };

        match kw.as_str() {
            "land" => {
                ws.views.push(self.parse_land_view()?);
                Ok(())
            }
            "ctx" => {
                ws.views.push(
                    self.parse_scoped_static_view(|scope| ViewKind::SystemContext { scope })?,
                );
                Ok(())
            }
            "ct" => {
                ws.views
                    .push(self.parse_scoped_static_view(|scope| ViewKind::Container { scope })?);
                Ok(())
            }
            "comp" => {
                ws.views
                    .push(self.parse_scoped_static_view(|scope| ViewKind::Component { scope })?);
                Ok(())
            }
            "flt" => {
                ws.views.push(self.parse_flt_view()?);
                Ok(())
            }
            "dyn" => {
                ws.views.push(self.parse_dyn_view()?);
                Ok(())
            }
            "dep" => {
                ws.views.push(self.parse_dep_view()?);
                Ok(())
            }
            "cust" => {
                ws.views.push(self.parse_cust_view()?);
                Ok(())
            }
            "img" => {
                ws.views.push(self.parse_img_view()?);
                Ok(())
            }
            "theme" => {
                self.advance();
                while !self.is_newline() {
                    ws.themes.push(self.parse_ref()?);
                }
                self.expect_newline()
            }
            "terms" => {
                let terms = self.parse_terms_stmt()?;
                ws.terminology.extend(terms);
                Ok(())
            }
            "props" => {
                ws.view_properties.extend(self.parse_props_stmt()?);
                Ok(())
            }
            _ => Err(self.err_here(
                ErrorKind::UnexpectedToken,
                format!("unexpected view statement `{kw}`"),
            )),
        }
    }

    fn is_reserved_view_op(&self) -> bool {
        match &self.peek().kind {
            TokenKind::Star
            | TokenKind::ReluctantStar
            | TokenKind::Plus
            | TokenKind::Minus
            | TokenKind::Desc(_)
            | TokenKind::Newline
            | TokenKind::Eof => true,
            TokenKind::Word(w) => {
                matches!(w.as_str(), "tb" | "bt" | "lr" | "rl" | "auto" | "def")
            }
            _ => false,
        }
    }

    fn try_parse_view_key(&mut self) -> Option<String> {
        if self.is_reserved_view_op() {
            return None;
        }
        match self.peek().kind.clone() {
            TokenKind::Quoted(s) | TokenKind::Word(s) => {
                self.advance();
                Some(s)
            }
            _ => None,
        }
    }

    fn parse_layout_op(&mut self) -> Result<AutoLayout, Error> {
        let kw = self.parse_ident()?;
        let direction = match kw.as_str() {
            "tb" => Some(LayoutDirection::Tb),
            "bt" => Some(LayoutDirection::Bt),
            "lr" => Some(LayoutDirection::Lr),
            "rl" => Some(LayoutDirection::Rl),
            "auto" => None,
            _ => {
                return Err(Error::new(
                    ErrorKind::InvalidValue,
                    self.peek().line,
                    kw,
                    "invalid layout direction",
                ));
            }
        };
        let rank_separation = self.try_parse_u32();
        let node_separation = if rank_separation.is_some() {
            self.try_parse_u32()
        } else {
            None
        };
        Ok(AutoLayout {
            direction,
            rank_separation,
            node_separation,
        })
    }

    fn parse_view_ops(&mut self, view: &mut View, inline: bool) -> Result<(), Error> {
        while !matches!(
            self.peek().kind,
            TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
        ) {
            match self.peek().kind.clone() {
                TokenKind::Star => {
                    self.advance();
                    view.includes.push(ViewSelector::Wildcard);
                }
                TokenKind::ReluctantStar => {
                    self.advance();
                    view.includes.push(ViewSelector::ReluctantWildcard);
                }
                TokenKind::Plus => {
                    self.advance();
                    let first = self.parse_atom()?;
                    view.includes.push(ViewSelector::Item(first));
                    while !matches!(
                        self.peek().kind,
                        TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
                    ) && (!inline || !self.is_reserved_view_op())
                    {
                        let item = self.parse_atom()?;
                        view.includes.push(ViewSelector::Item(item));
                    }
                }
                TokenKind::Minus => {
                    self.advance();
                    let first = self.parse_atom()?;
                    view.excludes.push(ViewSelector::Item(first));
                    while !matches!(
                        self.peek().kind,
                        TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
                    ) && (!inline || !self.is_reserved_view_op())
                    {
                        let item = self.parse_atom()?;
                        view.excludes.push(ViewSelector::Item(item));
                    }
                }
                TokenKind::Word(w) if w == "def" => {
                    self.advance();
                    view.default = true;
                }
                TokenKind::Word(w) if matches!(w.as_str(), "tb" | "bt" | "lr" | "rl" | "auto") => {
                    view.auto_layout = Some(self.parse_layout_op()?);
                }
                _ => {
                    return Err(self.err_here(ErrorKind::UnexpectedToken, "unexpected view option"));
                }
            }
        }
        Ok(())
    }

    fn parse_view_block(&mut self, view: &mut View) -> Result<(), Error> {
        if !self.eat_indent() {
            return Ok(());
        }
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            if self.is_word("title") {
                self.advance();
                view.title = Some(self.parse_raw_text(false)?);
                self.expect_newline()?;
            } else if let Some(desc) = self.parse_desc_tail() {
                view.description = Some(desc);
                self.expect_newline()?;
            } else if self.is_word("props") {
                view.properties.extend(self.parse_props_stmt()?);
            } else if self.is_word("anim") {
                self.advance();
                self.expect_newline()?;
                self.expect_indent()?;
                while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                    let mut frame = Vec::new();
                    while !self.is_newline() {
                        frame.push(self.parse_ident()?);
                    }
                    self.expect_newline()?;
                    view.animations.push(frame);
                }
                self.expect_dedent()?;
            } else {
                self.parse_view_ops(view, false)?;
                self.expect_newline()?;
            }
        }
        self.expect_dedent()
    }

    fn parse_view_meta_block(&mut self, view: &mut View) -> Result<(), Error> {
        if !self.eat_indent() {
            return Ok(());
        }
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            if self.is_word("title") {
                self.advance();
                view.title = Some(self.parse_raw_text(false)?);
                self.expect_newline()?;
            } else if let Some(desc) = self.parse_desc_tail() {
                view.description = Some(desc);
                self.expect_newline()?;
            } else if self.is_word("def") {
                self.advance();
                view.default = true;
                self.expect_newline()?;
            } else if self.is_word("props") {
                view.properties.extend(self.parse_props_stmt()?);
            } else {
                return Err(self.err_here(
                    ErrorKind::UnexpectedToken,
                    "unexpected statement inside view block",
                ));
            }
        }
        self.expect_dedent()
    }

    fn parse_land_view(&mut self) -> Result<View, Error> {
        self.advance();
        let mut view = View::new(ViewKind::SystemLandscape);
        view.key = self.try_parse_view_key();
        self.parse_view_ops(&mut view, true)?;
        view.description = self.parse_desc_tail();
        self.expect_newline()?;
        self.parse_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_scoped_static_view(
        &mut self,
        build_kind: impl FnOnce(String) -> ViewKind,
    ) -> Result<View, Error> {
        self.advance();
        let scope = self.parse_ident()?;
        let mut view = View::new(build_kind(scope));
        view.key = self.try_parse_view_key();
        self.parse_view_ops(&mut view, true)?;
        view.description = self.parse_desc_tail();
        self.expect_newline()?;
        self.parse_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_flt_view(&mut self) -> Result<View, Error> {
        self.advance();
        let base_key = self.parse_atom()?;
        let key = if matches!(self.peek().kind, TokenKind::Plus | TokenKind::Minus) {
            None
        } else {
            Some(self.parse_atom()?)
        };
        let mode = match self.advance().kind {
            TokenKind::Plus => FilterMode::Include,
            TokenKind::Minus => FilterMode::Exclude,
            _ => {
                return Err(self.err_here(
                    ErrorKind::UnexpectedToken,
                    "expected `+#tags` or `-#tags` in filtered view",
                ));
            }
        };
        if !matches!(self.peek().kind, TokenKind::Hash) {
            return Err(self.err_here(
                ErrorKind::UnexpectedToken,
                "expected `#tags` after filter sign",
            ));
        }
        let tags = self.parse_tags_slot()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;

        let mut view = View::new(ViewKind::Filtered {
            base_key,
            mode,
            tags,
        });
        view.key = key;
        view.description = description;
        self.parse_view_meta_block(&mut view)?;
        Ok(view)
    }

    fn parse_view_scope(&mut self) -> Result<ViewScope, Error> {
        if matches!(self.peek().kind, TokenKind::Star) {
            self.advance();
            Ok(ViewScope::Wildcard)
        } else {
            Ok(ViewScope::Element(self.parse_ident()?))
        }
    }

    fn parse_dyn_view(&mut self) -> Result<View, Error> {
        self.advance();
        let scope = self.parse_view_scope()?;
        let key = self.try_parse_view_key();
        let mut auto_layout = None;
        let mut default = false;
        while !matches!(
            self.peek().kind,
            TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
        ) {
            if self.is_word("def") {
                self.advance();
                default = true;
            } else if matches!(
                &self.peek().kind,
                TokenKind::Word(w) if matches!(w.as_str(), "tb" | "bt" | "lr" | "rl" | "auto")
            ) {
                auto_layout = Some(self.parse_layout_op()?);
            } else {
                return Err(self.err_here(
                    ErrorKind::UnexpectedToken,
                    "unexpected token in dynamic view header",
                ));
            }
        }
        let description = self.parse_desc_tail();
        self.expect_newline()?;

        let mut steps = Vec::new();
        let mut title = None;
        let mut body_desc = description;
        let mut properties = Vec::new();

        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                if self.is_word("title")
                    && !matches!(
                        self.peek_at(1).map(|t| &t.kind),
                        Some(TokenKind::Arrow | TokenKind::Colon)
                    )
                {
                    self.advance();
                    title = Some(self.parse_raw_text(false)?);
                    self.expect_newline()?;
                } else if let Some(desc) = self.parse_desc_tail() {
                    body_desc = Some(desc);
                    self.expect_newline()?;
                } else if self.is_word("def")
                    && matches!(
                        self.peek_at(1).map(|t| &t.kind),
                        Some(TokenKind::Newline | TokenKind::Eof) | None
                    )
                {
                    self.advance();
                    default = true;
                    self.expect_newline()?;
                } else if self.is_word("props")
                    && matches!(
                        self.peek_at(1).map(|t| &t.kind),
                        Some(TokenKind::Newline | TokenKind::Eof) | None
                    )
                {
                    properties.extend(self.parse_props_stmt()?);
                } else if matches!(
                    &self.peek().kind,
                    TokenKind::Word(w) if matches!(w.as_str(), "tb" | "bt" | "lr" | "rl" | "auto")
                ) && !matches!(
                    self.peek_at(1).map(|t| &t.kind),
                    Some(TokenKind::Arrow | TokenKind::Colon)
                ) {
                    auto_layout = Some(self.parse_layout_op()?);
                    self.expect_newline()?;
                } else {
                    let order = if let TokenKind::Word(ord) = self.peek().kind.clone()
                        && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Colon))
                    {
                        self.advance();
                        self.advance();
                        Some(ord)
                    } else {
                        None
                    };
                    let first = self.parse_ident()?;
                    if matches!(self.peek().kind, TokenKind::Arrow) {
                        self.advance();
                        let destination = self.parse_ident()?;
                        let technology = self.parse_tech_slot()?;
                        let step_desc = self.parse_desc_tail();
                        self.expect_newline()?;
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
                        let step_desc = self.parse_desc_tail();
                        self.expect_newline()?;
                        steps.push(DynamicStep {
                            order,
                            target: DynamicStepTarget::Relationship(first),
                            description: step_desc,
                        });
                    }
                }
            }
            self.expect_dedent()?;
        }

        let mut view = View::new(ViewKind::Dynamic { scope, steps });
        view.key = key;
        view.title = title;
        view.description = body_desc;
        view.auto_layout = auto_layout;
        view.default = default;
        view.properties = properties;
        Ok(view)
    }

    fn parse_dep_view(&mut self) -> Result<View, Error> {
        self.advance();
        let scope = self.parse_view_scope()?;
        let environment = self.parse_atom()?;
        let mut view = View::new(ViewKind::Deployment { scope, environment });
        view.key = self.try_parse_view_key();
        self.parse_view_ops(&mut view, true)?;
        view.description = self.parse_desc_tail();
        self.expect_newline()?;
        self.parse_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_cust_view(&mut self) -> Result<View, Error> {
        self.advance();
        let mut view = View::new(ViewKind::Custom);
        view.key = self.try_parse_view_key();
        if let TokenKind::Quoted(title) = self.peek().kind.clone() {
            self.advance();
            view.title = Some(title);
        }
        self.parse_view_ops(&mut view, true)?;
        view.description = self.parse_desc_tail();
        self.expect_newline()?;
        self.parse_view_block(&mut view)?;
        Ok(view)
    }

    fn parse_img_source(&mut self) -> Result<Option<ImageSource>, Error> {
        let TokenKind::Word(kw) = self.peek().kind.clone() else {
            return Ok(None);
        };
        match kw.as_str() {
            "puml" => {
                self.advance();
                Ok(Some(ImageSource::PlantUml(self.parse_ref()?)))
            }
            "mmd" => {
                self.advance();
                Ok(Some(ImageSource::Mermaid(self.parse_ref()?)))
            }
            "img" => {
                self.advance();
                Ok(Some(ImageSource::Image(self.parse_ref()?)))
            }
            "kroki" => {
                self.advance();
                let format = self.parse_ident()?;
                let source = self.parse_ref()?;
                Ok(Some(ImageSource::Kroki { format, source }))
            }
            _ => Ok(None),
        }
    }

    fn parse_img_view(&mut self) -> Result<View, Error> {
        self.advance();
        let scope = self.parse_view_scope()?;
        let key = if matches!(
            &self.peek().kind,
            TokenKind::Word(w) if matches!(w.as_str(), "puml" | "mmd" | "img" | "kroki")
        ) || matches!(
            self.peek().kind,
            TokenKind::Desc(_) | TokenKind::Newline | TokenKind::Eof
        ) {
            None
        } else {
            Some(self.parse_atom()?)
        };
        let mut source = self.parse_img_source()?;
        let description = self.parse_desc_tail();
        self.expect_newline()?;

        let mut view = View::new(ViewKind::Image {
            scope,
            source: None,
        });
        view.key = key;
        view.description = description;

        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                if let Some(src) = self.parse_img_source()? {
                    source = Some(src);
                    self.expect_newline()?;
                } else if self.is_word("title") {
                    self.advance();
                    view.title = Some(self.parse_raw_text(false)?);
                    self.expect_newline()?;
                } else if let Some(desc) = self.parse_desc_tail() {
                    view.description = Some(desc);
                    self.expect_newline()?;
                } else if self.is_word("def") {
                    self.advance();
                    view.default = true;
                    self.expect_newline()?;
                } else if self.is_word("props") {
                    view.properties.extend(self.parse_props_stmt()?);
                } else {
                    return Err(self.err_here(
                        ErrorKind::UnexpectedToken,
                        "unexpected statement inside image view block",
                    ));
                }
            }
            self.expect_dedent()?;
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

    fn parse_terms_stmt(&mut self) -> Result<Vec<(String, String)>, Error> {
        self.advance();
        let mut terms = Vec::new();
        while !self.is_newline() {
            let key = normalize_terminology_key(&self.parse_ident()?);
            let value = self.parse_atom()?;
            terms.push((key, value));
        }
        self.expect_newline()?;
        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                let key = normalize_terminology_key(&self.parse_ident()?);
                let value = self.parse_raw_text(false)?;
                self.expect_newline()?;
                terms.push((key, value));
            }
            self.expect_dedent()?;
        }
        Ok(terms)
    }

    fn parse_style_stmt(&mut self, ws: &mut Workspace, bucket: StyleBucket) -> Result<(), Error> {
        if self.is_word("light")
            && matches!(
                self.peek_at(1).map(|t| &t.kind),
                Some(TokenKind::Newline | TokenKind::Eof) | None
            )
        {
            self.advance();
            self.expect_newline()?;
            self.expect_indent()?;
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                self.parse_style_stmt(ws, StyleBucket::Light)?;
            }
            return self.expect_dedent();
        }

        if self.is_word("dark")
            && matches!(
                self.peek_at(1).map(|t| &t.kind),
                Some(TokenKind::Newline | TokenKind::Eof) | None
            )
        {
            self.advance();
            self.expect_newline()?;
            self.expect_indent()?;
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                self.parse_style_stmt(ws, StyleBucket::Dark)?;
            }
            return self.expect_dedent();
        }

        let kw = self.parse_ident()?;
        let kind = match kw.as_str() {
            "el" => StyleRuleKind::Element,
            "rel" => StyleRuleKind::Relationship,
            _ => {
                return Err(Error::new(
                    ErrorKind::UnexpectedToken,
                    self.peek().line,
                    kw,
                    "expected `el`, `rel`, `light`, or `dark` in styles",
                ));
            }
        };

        let tag = self.parse_style_tag()?;
        self.expect_colon()?;

        let mut attributes = Vec::new();
        while !self.is_newline() {
            let key = self.parse_ident()?;
            let val = if self.is_newline() {
                None
            } else {
                Some(self.parse_atom()?)
            };
            attributes.push(normalize_style_attribute(&key, val.as_deref()));
        }
        self.expect_newline()?;

        let mut properties = Vec::new();
        if self.eat_indent() {
            while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                if self.is_word("props")
                    && matches!(
                        self.peek_at(1).map(|t| &t.kind),
                        Some(TokenKind::Newline | TokenKind::Eof) | None
                    )
                {
                    properties.extend(self.parse_props_stmt()?);
                } else {
                    let key = self.parse_ident()?;
                    let val = if self.is_newline() {
                        None
                    } else {
                        Some(self.parse_atom()?)
                    };
                    self.expect_newline()?;
                    attributes.push(normalize_style_attribute(&key, val.as_deref()));
                }
            }
            self.expect_dedent()?;
        }

        let rule = StyleRule {
            kind,
            tag,
            attributes,
            properties,
        };
        match bucket {
            StyleBucket::Default => ws.styles.rules.push(rule),
            StyleBucket::Light => ws.styles.light.push(rule),
            StyleBucket::Dark => ws.styles.dark.push(rule),
        }
        Ok(())
    }

    fn parse_style_tag(&mut self) -> Result<String, Error> {
        if let TokenKind::Quoted(s) = self.peek().kind.clone()
            && matches!(self.peek_at(1).map(|t| &t.kind), Some(TokenKind::Colon))
        {
            self.advance();
            return Ok(s);
        }

        let mut start = None;
        let mut end = 0usize;
        while !matches!(
            self.peek().kind,
            TokenKind::Colon | TokenKind::Newline | TokenKind::Eof
        ) {
            let tok = self.advance();
            if start.is_none() {
                start = Some(tok.start);
            }
            end = tok.end;
        }

        let Some(first) = start else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected style tag before `:`"));
        };
        Ok(self.source[first..end].trim().to_owned())
    }

    fn parse_cfg_stmt(&mut self, ws: &mut Workspace) -> Result<(), Error> {
        let TokenKind::Word(kw) = self.peek().kind.clone() else {
            return Err(self.err_here(ErrorKind::UnexpectedToken, "expected cfg statement"));
        };

        match kw.as_str() {
            "scope" => {
                self.advance();
                let tok = self.peek().clone();
                let val = self.parse_ident()?;
                ws.configuration.scope = Some(match val.to_ascii_lowercase().as_str() {
                    "land" | "landscape" => WorkspaceScope::Landscape,
                    "sys" | "softwaresystem" => WorkspaceScope::SoftwareSystem,
                    "none" => WorkspaceScope::None,
                    _ => {
                        return Err(Error::new(
                            ErrorKind::InvalidValue,
                            tok.line,
                            val,
                            "expected `land`, `sys`, or `none`",
                        ));
                    }
                });
                self.expect_newline()
            }
            "vis" => {
                self.advance();
                let tok = self.peek().clone();
                let val = self.parse_ident()?;
                ws.configuration.visibility = Some(match val.to_ascii_lowercase().as_str() {
                    "priv" | "private" => Visibility::Private,
                    "pub" | "public" => Visibility::Public,
                    _ => {
                        return Err(Error::new(
                            ErrorKind::InvalidValue,
                            tok.line,
                            val,
                            "expected `priv` or `pub`",
                        ));
                    }
                });
                self.expect_newline()
            }
            "users" => {
                self.advance();
                self.expect_newline()?;
                self.expect_indent()?;
                while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                    let username = self.parse_ref()?;
                    let tok = self.peek().clone();
                    let role_str = self.parse_ident()?;
                    let role = match role_str.to_ascii_lowercase().as_str() {
                        "r" | "read" => UserRole::Read,
                        "w" | "write" => UserRole::Write,
                        _ => {
                            return Err(Error::new(
                                ErrorKind::InvalidValue,
                                tok.line,
                                role_str,
                                "expected `r` or `w`",
                            ));
                        }
                    };
                    self.expect_newline()?;
                    ws.configuration
                        .users
                        .push(UserPermission { username, role });
                }
                self.expect_dedent()
            }
            "props" => {
                ws.configuration.properties.extend(self.parse_props_stmt()?);
                Ok(())
            }
            _ => Err(self.err_here(
                ErrorKind::UnexpectedToken,
                format!("unexpected cfg statement `{kw}`"),
            )),
        }
    }

    fn parse_workspace_directive(
        &mut self,
        directives: &mut crate::ir::Directives,
    ) -> Result<(), Error> {
        let kw = self.parse_ident()?;
        match kw.as_str() {
            "!inc" => {
                directives.includes.push(self.parse_ref()?);
                self.expect_newline()
            }
            "!ids" => {
                let tok = self.peek().clone();
                let val = self.parse_ident()?;
                directives.identifiers = Some(match val.to_ascii_lowercase().as_str() {
                    "hier" | "hierarchical" => IdentifierScope::Hierarchical,
                    "flat" => IdentifierScope::Flat,
                    _ => {
                        return Err(Error::new(
                            ErrorKind::InvalidValue,
                            tok.line,
                            val,
                            "expected `hier` or `flat`",
                        ));
                    }
                });
                self.expect_newline()
            }
            "!imp" => {
                let val = self.parse_ref()?;
                directives.implied_relationships = Some(match val.to_ascii_lowercase().as_str() {
                    "true" => ImpliedRelationships::Enabled,
                    "false" => ImpliedRelationships::Disabled,
                    _ => ImpliedRelationships::Custom(val),
                });
                self.expect_newline()
            }
            "!docs" => {
                let path = self.parse_ref()?;
                let fqcn = if self.is_newline() {
                    None
                } else {
                    Some(self.parse_ref()?)
                };
                self.expect_newline()?;
                directives.docs.push(DocsDirective { path, fqcn });
                Ok(())
            }
            "!adrs" => {
                let path = self.parse_ref()?;
                let fqcn = if self.is_newline() {
                    None
                } else {
                    Some(self.parse_ref()?)
                };
                self.expect_newline()?;
                directives.adrs.push(DocsDirective { path, fqcn });
                Ok(())
            }
            "!script" => {
                let target = self.parse_ref()?;
                self.expect_newline()?;
                let body = self.parse_script_body();
                directives.scripts.push(ScriptDirective { target, body });
                Ok(())
            }
            "!plugin" => {
                let fqcn = self.parse_ref()?;
                self.expect_newline()?;
                let mut parameters = Vec::new();
                if self.eat_indent() {
                    while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                        let key = self.parse_atom()?;
                        let value = self.parse_raw_text(false)?;
                        self.expect_newline()?;
                        parameters.push((key, value));
                    }
                    self.expect_dedent()?;
                }
                directives
                    .plugins
                    .push(PluginDirective { fqcn, parameters });
                Ok(())
            }
            _ => Err(self.err_here(
                ErrorKind::UnexpectedToken,
                format!("unexpected directive `{kw}`"),
            )),
        }
    }

    fn parse_docs_stmt(&mut self) -> Result<DocsDirective, Error> {
        self.advance();
        let path = self.parse_ref()?;
        let fqcn = if self.is_newline() {
            None
        } else {
            Some(self.parse_ref()?)
        };
        self.expect_newline()?;
        Ok(DocsDirective { path, fqcn })
    }

    fn parse_comps_stmt(&mut self) -> Result<ComponentsDirective, Error> {
        self.advance();
        self.expect_newline()?;
        self.expect_indent()?;
        let mut parameters = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            let key = self.parse_atom()?;
            let value = self.parse_raw_text(false)?;
            self.expect_newline()?;
            parameters.push((key, value));
        }
        self.expect_dedent()?;
        Ok(ComponentsDirective { parameters })
    }

    fn parse_script_body(&mut self) -> Vec<String> {
        if !self.eat_indent() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut depth = 1usize;
        let mut line_start: Option<usize> = None;
        let mut line_end = 0usize;

        while depth > 0 && !self.is_eof() {
            let tok = self.advance();
            match tok.kind {
                TokenKind::Indent => depth += 1,
                TokenKind::Dedent => depth -= 1,
                TokenKind::Newline => {
                    if let Some(start) = line_start.take() {
                        lines.push(self.source[start..line_end].to_owned());
                    }
                }
                _ => {
                    if line_start.is_none() {
                        line_start = Some(tok.start);
                    }
                    line_end = tok.end;
                }
            }
        }
        lines
    }
}

fn resolve_instance_kinds(workspace: &mut Workspace) {
    let mut path_kinds: HashMap<String, ElementKind> = HashMap::new();
    let mut flat_kinds: HashMap<String, ElementKind> = HashMap::new();
    let mut path_stack = Vec::new();
    for el in &workspace.elements {
        collect_element_kinds(el, &mut path_stack, &mut path_kinds, &mut flat_kinds);
    }
    for el in &mut workspace.elements {
        apply_instance_kinds(el, &path_kinds, &flat_kinds);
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

fn apply_instance_kinds(
    el: &mut Element,
    path_kinds: &HashMap<String, ElementKind>,
    flat_kinds: &HashMap<String, ElementKind>,
) {
    if matches!(
        el.kind,
        ElementKind::ContainerInstance | ElementKind::SoftwareSystemInstance
    ) && let Some(target) = &el.instance_of
    {
        let resolved = path_kinds.get(target).or_else(|| flat_kinds.get(target));
        if resolved == Some(&ElementKind::SoftwareSystem) {
            el.kind = ElementKind::SoftwareSystemInstance;
        } else {
            el.kind = ElementKind::ContainerInstance;
        }
    }
    for child in &mut el.children {
        apply_instance_kinds(child, path_kinds, flat_kinds);
    }
}

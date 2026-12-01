use std::collections::HashSet;
use std::fmt::Write;

use crate::cdsl::lexer::is_valid_ident;
use crate::ir::{
    Archetype, ArchetypeKind, AutoLayout, ComponentsDirective, Configuration, Directives,
    DocsDirective, DynamicStep, DynamicStepTarget, Element, ElementKind, FilterMode, HealthCheck,
    ImageSource, ImpliedRelationships, Perspective, Relationship, RemovedRelationship, Selector,
    SelectorKind, StyleAttribute, StyleRule, StyleRuleKind, View, ViewKind, ViewScope,
    ViewSelector, Workspace,
};

pub fn print_cdsl(workspace: &Workspace) -> String {
    let mut declared_ids = HashSet::new();
    for el in &workspace.elements {
        collect_declared_ids(el, &mut declared_ids);
    }

    let mut printer = Printer {
        out: String::new(),
        declared_ids,
    };
    printer.print_workspace(workspace);
    printer.out
}

fn collect_declared_ids(el: &Element, ids: &mut HashSet<String>) {
    if !el.id.is_empty() {
        ids.insert(el.id.clone());
    }
    for child in &el.children {
        collect_declared_ids(child, ids);
    }
}

struct Printer {
    out: String,
    declared_ids: HashSet<String>,
}

impl Printer {
    fn push_indent(&mut self, depth: usize) {
        for _ in 0..depth {
            self.out.push_str("  ");
        }
    }

    fn print_workspace(&mut self, ws: &Workspace) {
        let has_ws_header = ws.extends.is_some() || ws.name.is_some() || ws.description.is_some();

        if let Some(ext) = &ws.extends {
            let _ = writeln!(self.out, "ws extends {}", format_ref(ext));
            if ws.description.is_some() || !ws.properties.is_empty() {
                if let Some(desc) = &ws.description {
                    let _ = writeln!(self.out, "  | {desc}");
                }
                if !ws.properties.is_empty() {
                    self.print_props(&ws.properties, 1);
                }
            }
        } else if has_ws_header {
            self.out.push_str("ws");
            if let Some(name) = &ws.name {
                self.out.push(' ');
                if name.starts_with("extends")
                    && (name.len() == 7 || name.as_bytes()[7].is_ascii_whitespace())
                {
                    self.out.push_str(&format_quoted(name));
                } else {
                    self.out.push_str(&format_raw_text(name));
                }
            }
            if let Some(desc) = &ws.description {
                let _ = write!(self.out, " | {desc}");
            }
            self.out.push('\n');
            if !ws.properties.is_empty() {
                self.print_props(&ws.properties, 1);
            }
        } else if !ws.properties.is_empty() {
            self.print_props(&ws.properties, 0);
        }

        self.print_directives(&ws.directives, 0);

        if !ws.archetypes.is_empty() {
            self.print_archetypes(&ws.archetypes);
        }

        for el in &ws.elements {
            self.print_element(el, 0);
        }

        if !ws.relationships.is_empty() {
            self.print_relationships(&ws.relationships, 0);
        }

        for removed in &ws.removed_relationships {
            self.print_removed_relationship(removed, 0);
        }

        for selector in &ws.selectors {
            self.print_selector(selector, 0);
        }

        let has_views_section = !ws.views.is_empty()
            || !ws.themes.is_empty()
            || !ws.terminology.is_empty()
            || !ws.view_properties.is_empty();
        if has_views_section {
            if !self.out.is_empty() {
                self.out.push('\n');
            }
            self.out.push_str("views\n");
            for view in &ws.views {
                self.print_view(view);
            }
            if !ws.themes.is_empty() {
                self.out.push_str("theme");
                for theme in &ws.themes {
                    let _ = write!(self.out, " {}", format_ref(theme));
                }
                self.out.push('\n');
            }
            if !ws.terminology.is_empty() {
                self.print_terminology(&ws.terminology);
            }
            if !ws.view_properties.is_empty() {
                self.print_props(&ws.view_properties, 0);
            }
        }

        if !ws.styles.rules.is_empty() {
            if !self.out.is_empty() {
                self.out.push('\n');
            }
            self.out.push_str("styles\n");
            for rule in &ws.styles.rules {
                self.print_style_rule(rule, 0);
            }
        }

        if !ws.styles.light.is_empty() {
            if !self.out.is_empty() {
                self.out.push('\n');
            }
            self.out.push_str("styles light\n");
            for rule in &ws.styles.light {
                self.print_style_rule(rule, 0);
            }
        }

        if !ws.styles.dark.is_empty() {
            if !self.out.is_empty() {
                self.out.push('\n');
            }
            self.out.push_str("styles dark\n");
            for rule in &ws.styles.dark {
                self.print_style_rule(rule, 0);
            }
        }

        if has_configuration(&ws.configuration) {
            if !self.out.is_empty() {
                self.out.push('\n');
            }
            self.print_configuration(&ws.configuration);
        }
    }

    fn print_directives(&mut self, directives: &Directives, depth: usize) {
        for inc in &directives.includes {
            self.push_indent(depth);
            let _ = writeln!(self.out, "!inc {}", format_ref(inc));
        }
        if let Some(ids) = directives.identifiers {
            self.push_indent(depth);
            let _ = writeln!(self.out, "!ids {}", ids.as_cdsl_str());
        }
        if let Some(imp) = &directives.implied_relationships {
            self.push_indent(depth);
            match imp {
                ImpliedRelationships::Enabled => self.out.push_str("!imp true\n"),
                ImpliedRelationships::Disabled => self.out.push_str("!imp false\n"),
                ImpliedRelationships::Custom(val) => {
                    let _ = writeln!(self.out, "!imp {}", format_ref(val));
                }
            }
        }
        for doc in &directives.docs {
            self.print_docs_directive("!docs", doc, depth);
        }
        for adr in &directives.adrs {
            self.print_docs_directive("!adrs", adr, depth);
        }
        for script in &directives.scripts {
            self.push_indent(depth);
            let _ = writeln!(self.out, "!script {}", format_ref(&script.target));
            for line in &script.body {
                self.push_indent(depth + 1);
                let _ = writeln!(self.out, "{line}");
            }
        }
        for plugin in &directives.plugins {
            self.push_indent(depth);
            let _ = writeln!(self.out, "!plugin {}", format_ref(&plugin.fqcn));
            for (k, v) in &plugin.parameters {
                self.push_indent(depth + 1);
                let _ = writeln!(self.out, "{} {}", format_atom(k), format_raw_text(v));
            }
        }
    }

    fn print_docs_directive(&mut self, kw: &str, doc: &DocsDirective, depth: usize) {
        self.push_indent(depth);
        let _ = write!(self.out, "{kw} {}", format_ref(&doc.path));
        if let Some(fqcn) = &doc.fqcn {
            let _ = write!(self.out, " {}", format_ref(fqcn));
        }
        self.out.push('\n');
    }

    fn print_components_directive(&mut self, comps: &ComponentsDirective, depth: usize) {
        self.push_indent(depth);
        self.out.push_str("!comps\n");
        for (k, v) in &comps.parameters {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "{} {}", format_atom(k), format_raw_text(v));
        }
    }

    fn print_archetypes(&mut self, archetypes: &[Archetype]) {
        self.out.push_str("arch\n");
        for arch in archetypes {
            self.push_indent(1);
            let kw = match arch.kind {
                ArchetypeKind::Person => "p",
                ArchetypeKind::SoftwareSystem => "sys",
                ArchetypeKind::Container => "ct",
                ArchetypeKind::Component => "comp",
                ArchetypeKind::DeploymentNode => "node",
                ArchetypeKind::InfrastructureNode => "infra",
                ArchetypeKind::CustomElement => "el",
                ArchetypeKind::Relationship => "rel",
            };
            let _ = write!(self.out, "{kw} {}:", arch.id);
            if let Some(name) = &arch.name {
                let _ = write!(self.out, " {}", format_name_text(name, false));
            }
            if let Some(tech) = &arch.technology {
                let _ = write!(self.out, " [{tech}]");
            }
            if !arch.tags.is_empty() {
                let _ = write!(self.out, " #{}", format_tags(&arch.tags));
            }
            if let Some(desc) = &arch.description {
                let _ = write!(self.out, " | {desc}");
            }
            self.out.push('\n');

            if let Some(url) = &arch.url {
                self.push_indent(2);
                let _ = writeln!(self.out, "url {}", format_ref(url));
            }
            if !arch.properties.is_empty() {
                self.print_props(&arch.properties, 2);
            }
            if !arch.perspectives.is_empty() {
                self.print_perspectives(&arch.perspectives, 2);
            }
        }
    }

    fn format_elem_head(&self, el: &Element) -> String {
        if el.id.is_empty() {
            if is_valid_ident(&el.name) && self.declared_ids.contains(&el.name) {
                format_quoted(&el.name)
            } else {
                format_name_text(&el.name, true)
            }
        } else if el.id == el.name
            && is_valid_ident(&el.name)
            && !needs_name_quoting(&el.name, true)
        {
            el.name.clone()
        } else {
            format!("{}: {}", el.id, format_name_text(&el.name, false))
        }
    }

    fn print_element(&mut self, el: &Element, depth: usize) {
        self.push_indent(depth);
        let mut emitted_tech = false;
        let mut emitted_inst = false;
        let mut emitted_tags = false;
        let mut emitted_desc = false;

        match el.kind {
            ElementKind::Group => {
                let _ = writeln!(self.out, "group {}", format_raw_text(&el.name));
                emitted_tech = true;
                emitted_inst = true;
                emitted_tags = true;
                emitted_desc = true;
            }
            ElementKind::Person => {
                let _ = write!(self.out, "p {}", self.format_elem_head(el));
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
            ElementKind::SoftwareSystem => {
                let _ = write!(self.out, "sys {}", self.format_elem_head(el));
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
            ElementKind::Container => {
                let _ = write!(self.out, "ct {}", self.format_elem_head(el));
                if let Some(tech) = &el.technology {
                    let _ = write!(self.out, " [{tech}]");
                    emitted_tech = true;
                }
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
            ElementKind::Component => {
                let _ = write!(self.out, "comp {}", self.format_elem_head(el));
                if let Some(tech) = &el.technology {
                    let _ = write!(self.out, " [{tech}]");
                    emitted_tech = true;
                }
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
            ElementKind::CustomElement => {
                let _ = write!(self.out, "el {}", self.format_elem_head(el));
                if let Some(tech) = &el.technology {
                    let _ = write!(self.out, " [{tech}]");
                    emitted_tech = true;
                }
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
            ElementKind::DeploymentEnvironment => {
                let _ = writeln!(self.out, "env {}", self.format_elem_head(el));
            }
            ElementKind::DeploymentGroup => {
                let _ = writeln!(self.out, "dg {}", self.format_elem_head(el));
                return;
            }
            ElementKind::DeploymentNode => {
                let _ = write!(self.out, "node {}", self.format_elem_head(el));
                if let Some(tech) = &el.technology {
                    let _ = write!(self.out, " [{tech}]");
                    emitted_tech = true;
                }
                if let Some(inst) = &el.instances {
                    let _ = write!(self.out, " ({inst})");
                    emitted_inst = true;
                }
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
            ElementKind::InfrastructureNode => {
                let _ = write!(self.out, "infra {}", self.format_elem_head(el));
                if let Some(tech) = &el.technology {
                    let _ = write!(self.out, " [{tech}]");
                    emitted_tech = true;
                }
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
            ElementKind::ContainerInstance | ElementKind::SoftwareSystemInstance => {
                let target = el.instance_of.as_deref().unwrap_or("");
                if el.id.is_empty() {
                    let _ = write!(self.out, "inst {target}");
                } else {
                    let _ = write!(self.out, "inst {}: {target}", el.id);
                }
                if !el.deployment_groups.is_empty() {
                    let _ = write!(self.out, " ({})", el.deployment_groups.join(", "));
                }
                if !el.tags.is_empty() {
                    let _ = write!(self.out, " #{}", format_tags(&el.tags));
                    emitted_tags = true;
                }
                if let Some(desc) = &el.description {
                    let _ = write!(self.out, " | {desc}");
                    emitted_desc = true;
                }
                self.out.push('\n');
            }
        }

        let child_depth = depth + 1;
        if !emitted_tech && let Some(tech) = &el.technology {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "[{tech}]");
        }
        if !emitted_inst && let Some(inst) = &el.instances {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "({inst})");
        }
        if !emitted_tags && !el.tags.is_empty() {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "#{}", format_tags(&el.tags));
        }
        if !emitted_desc && let Some(desc) = &el.description {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "| {desc}");
        }
        if let Some(url) = &el.url {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "url {}", format_ref(url));
        }
        if let Some(group) = &el.group {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "group {}", format_raw_text(group));
        }
        if let Some(hc) = &el.health_check {
            self.print_health_check(hc, child_depth);
        }
        if !el.properties.is_empty() {
            self.print_props(&el.properties, child_depth);
        }
        if !el.perspectives.is_empty() {
            self.print_perspectives(&el.perspectives, child_depth);
        }
        for doc in &el.docs {
            self.print_docs_directive("!docs", doc, child_depth);
        }
        for adr in &el.adrs {
            self.print_docs_directive("!adrs", adr, child_depth);
        }
        for comps in &el.components {
            self.print_components_directive(comps, child_depth);
        }
        for child in &el.children {
            self.print_element(child, child_depth);
        }
        if !el.relationships.is_empty() {
            self.print_relationships(&el.relationships, child_depth);
        }
        for removed in &el.removed_relationships {
            self.print_removed_relationship(removed, child_depth);
        }
    }

    fn print_health_check(&mut self, hc: &HealthCheck, depth: usize) {
        self.push_indent(depth);
        let _ = write!(
            self.out,
            "hc {} {}",
            format_atom(&hc.name),
            format_ref(&hc.url)
        );
        if let Some(interval) = hc.interval {
            let _ = write!(self.out, " {interval}");
            if let Some(timeout) = hc.timeout {
                let _ = write!(self.out, " {timeout}");
            }
        }
        self.out.push('\n');
    }

    fn print_relationships(&mut self, rels: &[Relationship], depth: usize) {
        let mut by_source: Vec<(&Relationship, Vec<&str>)> = Vec::new();
        for rel in rels {
            if rel.id.is_none()
                && let Some((prev, dsts)) = by_source.last_mut()
                && prev.id.is_none()
                && prev.source == rel.source
                && same_relationship_meta(prev, rel)
            {
                dsts.push(&rel.destination);
            } else {
                by_source.push((rel, vec![&rel.destination]));
            }
        }

        let mut merged: Vec<(Vec<&str>, Vec<&str>, &Relationship)> = Vec::new();
        for (rel, dsts) in by_source {
            if rel.id.is_none()
                && let Some(src) = rel.source.as_deref()
            {
                if let Some((prev_srcs, prev_dsts, prev_rel)) = merged.last_mut()
                    && !prev_srcs.is_empty()
                    && prev_rel.id.is_none()
                    && *prev_dsts == dsts
                    && same_relationship_meta(prev_rel, rel)
                {
                    prev_srcs.push(src);
                } else {
                    merged.push((vec![src], dsts, rel));
                }
            } else {
                merged.push((Vec::new(), dsts, rel));
            }
        }

        for (srcs, dsts, rel) in merged {
            self.push_indent(depth);
            if let Some(id) = &rel.id {
                let _ = write!(self.out, "{id}: ");
            }
            if !srcs.is_empty() {
                let _ = write!(self.out, "{} ", srcs.join(","));
            }
            if let Some(arch) = &rel.archetype {
                let _ = write!(self.out, "--{arch}->");
            } else {
                self.out.push_str("->");
            }
            let _ = write!(self.out, " {}", dsts.join(","));
            if let Some(tech) = &rel.technology {
                let _ = write!(self.out, " [{tech}]");
            }
            if !rel.tags.is_empty() {
                let _ = write!(self.out, " #{}", format_tags(&rel.tags));
            }
            if let Some(desc) = &rel.description {
                let _ = write!(self.out, " | {desc}");
            }
            self.out.push('\n');

            if let Some(url) = &rel.url {
                self.push_indent(depth + 1);
                let _ = writeln!(self.out, "url {}", format_ref(url));
            }
            if !rel.properties.is_empty() {
                self.print_props(&rel.properties, depth + 1);
            }
            if !rel.perspectives.is_empty() {
                self.print_perspectives(&rel.perspectives, depth + 1);
            }
        }
    }

    fn print_removed_relationship(&mut self, removed: &RemovedRelationship, depth: usize) {
        self.push_indent(depth);
        let _ = writeln!(self.out, "{} -/> {}", removed.source, removed.destination);
    }

    fn print_props(&mut self, props: &[(String, String)], depth: usize) {
        self.push_indent(depth);
        self.out.push_str("props\n");
        for (k, v) in props {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "{} {}", format_atom(k), format_raw_text(v));
        }
    }

    fn print_perspectives(&mut self, perspectives: &[Perspective], depth: usize) {
        self.push_indent(depth);
        self.out.push_str("persp\n");
        for p in perspectives {
            self.push_indent(depth + 1);
            if p.url.is_none() && (p.value.is_some() || p.description.is_some()) {
                let _ = write!(self.out, "{}", format_atom(&p.name));
                if let Some(val) = &p.value {
                    let _ = write!(self.out, " {}", format_atom(val));
                }
                if let Some(desc) = &p.description {
                    let _ = write!(self.out, " | {desc}");
                }
                self.out.push('\n');
            } else {
                let _ = writeln!(self.out, "{}", format_atom(&p.name));
                if let Some(desc) = &p.description {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "| {desc}");
                }
                if let Some(val) = &p.value {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "val {}", format_raw_text(val));
                }
                if let Some(url) = &p.url {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "url {}", format_ref(url));
                }
            }
        }
    }

    fn print_selector(&mut self, selector: &Selector, depth: usize) {
        self.push_indent(depth);
        let kw = match selector.kind {
            SelectorKind::Element => "!el",
            SelectorKind::Elements => "!els",
            SelectorKind::Relationship => "!rel",
            SelectorKind::Relationships => "!rels",
        };
        let _ = write!(self.out, "{kw} ");
        if let Some(alias) = &selector.alias {
            let _ = write!(self.out, "{alias}: ");
        }
        let _ = writeln!(self.out, "{}", format_raw_text(&selector.expression));

        let child_depth = depth + 1;
        if !selector.tags.is_empty() {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "#{}", format_tags(&selector.tags));
        }
        if let Some(desc) = &selector.description {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "| {desc}");
        }
        if let Some(tech) = &selector.technology {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "[{tech}]");
        }
        if let Some(inst) = &selector.instances {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "({inst})");
        }
        if let Some(url) = &selector.url {
            self.push_indent(child_depth);
            let _ = writeln!(self.out, "url {}", format_ref(url));
        }
        if !selector.properties.is_empty() {
            self.print_props(&selector.properties, child_depth);
        }
        if !selector.perspectives.is_empty() {
            self.print_perspectives(&selector.perspectives, child_depth);
        }
        if !selector.relationships.is_empty() {
            self.print_relationships(&selector.relationships, child_depth);
        }
    }

    fn print_view(&mut self, view: &View) {
        match &view.kind {
            ViewKind::SystemLandscape => {
                self.out.push_str("land");
                self.print_optional_view_key(view.key.as_deref());
                self.print_inline_view_ops(view);
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_block(view, false);
            }
            ViewKind::SystemContext { scope } => {
                let _ = write!(self.out, "ctx {scope}");
                self.print_optional_view_key(view.key.as_deref());
                self.print_inline_view_ops(view);
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_block(view, false);
            }
            ViewKind::Container { scope } => {
                let _ = write!(self.out, "ct {scope}");
                self.print_optional_view_key(view.key.as_deref());
                self.print_inline_view_ops(view);
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_block(view, false);
            }
            ViewKind::Component { scope } => {
                let _ = write!(self.out, "comp {scope}");
                self.print_optional_view_key(view.key.as_deref());
                self.print_inline_view_ops(view);
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_block(view, false);
            }
            ViewKind::Filtered {
                base_key,
                mode,
                tags,
            } => {
                let _ = write!(self.out, "flt {}", format_atom(base_key));
                if let Some(key) = &view.key {
                    self.out.push(' ');
                    if key.starts_with('+') || key.starts_with('-') {
                        self.out.push_str(&format_quoted(key));
                    } else {
                        self.out.push_str(&format_atom(key));
                    }
                }
                let sign = match mode {
                    FilterMode::Include => '+',
                    FilterMode::Exclude => '-',
                };
                let _ = write!(self.out, " {sign}#{}", format_tags(tags));
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_meta_block(view);
            }
            ViewKind::Dynamic { scope, steps } => {
                let _ = write!(self.out, "dyn {}", format_view_scope(scope));
                self.print_optional_view_key(view.key.as_deref());
                if let Some(layout) = &view.auto_layout {
                    self.out.push(' ');
                    self.print_layout_op(layout);
                }
                if view.default {
                    self.out.push_str(" def");
                }
                self.print_desc_and_newline(view.description.as_deref());

                if let Some(title) = &view.title {
                    let _ = writeln!(self.out, "  title {}", format_raw_text(title));
                }
                for step in steps {
                    self.print_dynamic_step(step, 1);
                }
                if !view.properties.is_empty() {
                    self.print_props(&view.properties, 1);
                }
            }
            ViewKind::Deployment { scope, environment } => {
                let _ = write!(
                    self.out,
                    "dep {} {}",
                    format_view_scope(scope),
                    format_atom(environment)
                );
                self.print_optional_view_key(view.key.as_deref());
                self.print_inline_view_ops(view);
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_block(view, false);
            }
            ViewKind::Custom => {
                self.out.push_str("cust");
                self.print_optional_view_key(view.key.as_deref());
                let title_inlined = if view.key.is_some()
                    && let Some(title) = &view.title
                {
                    let _ = write!(self.out, " {}", format_quoted(title));
                    true
                } else {
                    false
                };
                self.print_inline_view_ops(view);
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_block(view, title_inlined);
            }
            ViewKind::Image { scope, source } => {
                let _ = write!(self.out, "img {}", format_view_scope(scope));
                if let Some(key) = &view.key {
                    self.out.push(' ');
                    if matches!(key.as_str(), "puml" | "mmd" | "img" | "kroki") {
                        self.out.push_str(&format_quoted(key));
                    } else {
                        self.out.push_str(&format_atom(key));
                    }
                }
                if let Some(src) = source {
                    self.out.push(' ');
                    self.print_image_source(src);
                }
                self.print_desc_and_newline(view.description.as_deref());
                self.print_view_meta_block(view);
            }
        }
    }

    fn print_optional_view_key(&mut self, key: Option<&str>) {
        if let Some(key) = key {
            self.out.push(' ');
            if is_reserved_view_word(key) || needs_atom_quoting(key) {
                self.out.push_str(&format_quoted(key));
            } else {
                self.out.push_str(key);
            }
        }
    }

    fn print_inline_view_ops(&mut self, view: &View) {
        let mut in_plus = false;
        for sel in &view.includes {
            match sel {
                ViewSelector::Wildcard => {
                    self.out.push_str(" *");
                    in_plus = false;
                }
                ViewSelector::ReluctantWildcard => {
                    self.out.push_str(" *?");
                    in_plus = false;
                }
                ViewSelector::Item(item) => {
                    if !in_plus {
                        self.out.push_str(" +");
                        in_plus = true;
                    }
                    let _ = write!(self.out, " {}", format_view_item(item));
                }
            }
        }
        if !view.excludes.is_empty() {
            self.out.push_str(" -");
            for sel in &view.excludes {
                if let ViewSelector::Item(item) = sel {
                    let _ = write!(self.out, " {}", format_view_item(item));
                }
            }
        }
        if let Some(layout) = &view.auto_layout {
            self.out.push(' ');
            self.print_layout_op(layout);
        }
        if view.default {
            self.out.push_str(" def");
        }
    }

    fn print_layout_op(&mut self, layout: &AutoLayout) {
        match layout.direction {
            Some(dir) => self.out.push_str(dir.as_str()),
            None => self.out.push_str("auto"),
        }
        if let Some(rank) = layout.rank_separation {
            let _ = write!(self.out, " {rank}");
            if let Some(node) = layout.node_separation {
                let _ = write!(self.out, " {node}");
            }
        }
    }

    fn print_desc_and_newline(&mut self, desc: Option<&str>) {
        if let Some(desc) = desc {
            let _ = write!(self.out, " | {desc}");
        }
        self.out.push('\n');
    }

    fn print_view_block(&mut self, view: &View, title_inlined: bool) {
        if !title_inlined && let Some(title) = &view.title {
            let _ = writeln!(self.out, "  title {}", format_raw_text(title));
        }
        if !view.animations.is_empty() {
            self.out.push_str("  anim\n");
            for frame in &view.animations {
                self.push_indent(2);
                self.out.push_str(&frame.join(" "));
                self.out.push('\n');
            }
        }
        if !view.properties.is_empty() {
            self.print_props(&view.properties, 1);
        }
    }

    fn print_view_meta_block(&mut self, view: &View) {
        if let Some(title) = &view.title {
            let _ = writeln!(self.out, "  title {}", format_raw_text(title));
        }
        if view.default {
            self.out.push_str("  def\n");
        }
        if !view.properties.is_empty() {
            self.print_props(&view.properties, 1);
        }
    }

    fn print_dynamic_step(&mut self, step: &DynamicStep, depth: usize) {
        self.push_indent(depth);
        if let Some(order) = &step.order {
            let _ = write!(self.out, "{order}: ");
        }
        match &step.target {
            DynamicStepTarget::Interaction {
                source,
                destination,
                technology,
            } => {
                let _ = write!(self.out, "{source} -> {destination}");
                if let Some(tech) = technology {
                    let _ = write!(self.out, " [{tech}]");
                }
            }
            DynamicStepTarget::Relationship(rel_id) => {
                self.out.push_str(rel_id);
            }
        }
        if let Some(desc) = &step.description {
            let _ = write!(self.out, " | {desc}");
        }
        self.out.push('\n');
    }

    fn print_image_source(&mut self, src: &ImageSource) {
        match src {
            ImageSource::PlantUml(path) => {
                let _ = write!(self.out, "puml {}", format_ref(path));
            }
            ImageSource::Mermaid(path) => {
                let _ = write!(self.out, "mmd {}", format_ref(path));
            }
            ImageSource::Image(path) => {
                let _ = write!(self.out, "img {}", format_ref(path));
            }
            ImageSource::Kroki { format, source } => {
                let _ = write!(self.out, "kroki {format} {}", format_ref(source));
            }
        }
    }

    fn print_terminology(&mut self, terms: &[(String, String)]) {
        self.out.push_str("terms\n");
        for (k, v) in terms {
            let short = cdsl_terminology_key(k);
            let _ = writeln!(self.out, "  {short} {}", format_raw_text(v));
        }
    }

    fn print_style_rule(&mut self, rule: &StyleRule, depth: usize) {
        self.push_indent(depth);
        let kw = match rule.kind {
            StyleRuleKind::Element => "el",
            StyleRuleKind::Relationship => "rel",
        };
        let _ = write!(self.out, "{kw} {}:", format_style_tag(&rule.tag));

        let has_valueless = rule.attributes.iter().any(|attr| attr.value.is_none());
        if has_valueless {
            self.out.push('\n');
            for attr in &rule.attributes {
                self.push_indent(depth + 1);
                self.print_style_attr(attr);
                self.out.push('\n');
            }
        } else {
            for attr in &rule.attributes {
                self.out.push(' ');
                self.print_style_attr(attr);
            }
            self.out.push('\n');
        }

        if !rule.properties.is_empty() {
            self.print_props(&rule.properties, depth + 1);
        }
    }

    fn print_style_attr(&mut self, attr: &StyleAttribute) {
        let key = cdsl_style_key(&attr.name);
        self.out.push_str(key);
        if let Some(val) = &attr.value {
            let formatted = format_cdsl_style_value(&attr.name, val);
            let _ = write!(self.out, " {formatted}");
        }
    }

    fn print_configuration(&mut self, cfg: &Configuration) {
        self.out.push_str("cfg\n");
        if let Some(scope) = cfg.scope {
            let _ = writeln!(self.out, "scope {}", scope.as_cdsl_str());
        }
        if let Some(vis) = cfg.visibility {
            let _ = writeln!(self.out, "vis {}", vis.as_cdsl_str());
        }
        if !cfg.users.is_empty() {
            self.out.push_str("users\n");
            for user in &cfg.users {
                let _ = writeln!(
                    self.out,
                    "  {} {}",
                    format_ref(&user.username),
                    user.role.as_cdsl_str()
                );
            }
        }
        if !cfg.properties.is_empty() {
            self.print_props(&cfg.properties, 0);
        }
    }
}

fn has_configuration(cfg: &Configuration) -> bool {
    cfg.scope.is_some()
        || cfg.visibility.is_some()
        || !cfg.users.is_empty()
        || !cfg.properties.is_empty()
}

fn same_relationship_meta(a: &Relationship, b: &Relationship) -> bool {
    a.archetype == b.archetype
        && a.description == b.description
        && a.technology == b.technology
        && a.tags == b.tags
        && a.url == b.url
        && a.properties == b.properties
        && a.perspectives == b.perspectives
}

fn format_view_scope(scope: &ViewScope) -> &str {
    match scope {
        ViewScope::Wildcard => "*",
        ViewScope::Element(id) => id.as_str(),
    }
}

fn is_reserved_view_word(s: &str) -> bool {
    matches!(s, "tb" | "bt" | "lr" | "rl" | "auto" | "def")
}

fn format_view_item(item: &str) -> String {
    if is_reserved_view_word(item) || needs_atom_quoting(item) {
        format_quoted(item)
    } else {
        item.to_owned()
    }
}

fn cdsl_style_key(name: &str) -> &str {
    match name {
        "background" => "bg",
        "strokeWidth" => "sw",
        "fontSize" => "fs",
        other => other,
    }
}

fn format_cdsl_style_value(attr_name: &str, value: &str) -> String {
    match attr_name {
        "background" | "color" | "stroke" => {
            let shortened = shorten_hex_color(value);
            if needs_color_quoting(&shortened) {
                format_quoted(&shortened)
            } else {
                shortened
            }
        }
        "metadata" | "description" | "jump" => match value {
            "true" => "t".to_owned(),
            "false" => "f".to_owned(),
            other => format_atom(other),
        },
        _ => format_atom(value),
    }
}

fn shorten_hex_color(value: &str) -> String {
    let b = value.as_bytes();
    if b.len() == 7
        && b[0] == b'#'
        && b[1..].iter().all(u8::is_ascii_hexdigit)
        && b[1].eq_ignore_ascii_case(&b[2])
        && b[3].eq_ignore_ascii_case(&b[4])
        && b[5].eq_ignore_ascii_case(&b[6])
    {
        return format!(
            "#{}{}{}",
            (b[1] as char).to_ascii_lowercase(),
            (b[3] as char).to_ascii_lowercase(),
            (b[5] as char).to_ascii_lowercase()
        );
    }
    value.to_owned()
}

fn needs_color_quoting(s: &str) -> bool {
    if let Some(rest) = s.strip_prefix('#') {
        rest.is_empty() || !rest.chars().all(|c| c.is_ascii_alphanumeric())
    } else {
        needs_atom_quoting(s)
    }
}

fn cdsl_terminology_key(key: &str) -> &str {
    match key {
        "person" => "p",
        "softwareSystem" => "sys",
        "container" => "ct",
        "component" => "comp",
        "deploymentNode" => "node",
        "infrastructureNode" => "infra",
        "relationship" => "rel",
        other => other,
    }
}

fn format_style_tag(tag: &str) -> String {
    if tag.is_empty()
        || tag.starts_with('"')
        || tag.starts_with(char::is_whitespace)
        || tag.ends_with(char::is_whitespace)
        || tag.contains(':')
        || tag.contains('|')
        || tag.contains('\n')
        || tag.contains('\r')
        || tag.starts_with("//")
        || tag.contains(" //")
    {
        format_quoted(tag)
    } else {
        tag.to_owned()
    }
}

fn format_tags(tags: &[String]) -> String {
    tags.iter()
        .map(|t| {
            if t.is_empty()
                || t.starts_with('"')
                || t.starts_with(char::is_whitespace)
                || t.ends_with(char::is_whitespace)
                || t.contains(',')
                || t.contains('|')
                || t.contains('\n')
                || t.contains('\r')
                || t.starts_with("//")
                || t.contains(" //")
            {
                format_quoted(t)
            } else {
                t.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn needs_name_quoting(s: &str, check_colon: bool) -> bool {
    if s.is_empty()
        || s.starts_with('"')
        || s.starts_with(char::is_whitespace)
        || s.ends_with(char::is_whitespace)
        || s.starts_with("//")
        || s.contains(" //")
        || s.contains('\t')
        || s.contains('\n')
        || s.contains('\r')
    {
        return true;
    }
    if s.chars()
        .any(|c| matches!(c, '[' | ']' | '(' | ')' | '#' | '|'))
    {
        return true;
    }
    if check_colon && s.contains(':') {
        return true;
    }
    false
}

fn format_name_text(s: &str, check_colon: bool) -> String {
    if needs_name_quoting(s, check_colon) {
        format_quoted(s)
    } else {
        s.to_owned()
    }
}

fn format_raw_text(s: &str) -> String {
    if s.is_empty()
        || s.starts_with('"')
        || s.starts_with(char::is_whitespace)
        || s.ends_with(char::is_whitespace)
        || s.starts_with("//")
        || s.contains(" //")
        || s.contains('|')
        || s.contains('\n')
        || s.contains('\r')
    {
        format_quoted(s)
    } else {
        s.to_owned()
    }
}

fn needs_atom_quoting(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    if s.starts_with(['*', '+', '-', '#', '"']) || s.starts_with("//") {
        return true;
    }
    if s.contains("->") || s.contains("-/>") {
        return true;
    }
    s.chars().any(|c| {
        c.is_whitespace() || matches!(c, '"' | '[' | ']' | '(' | ')' | '|' | ':' | ',' | '#')
    })
}

fn format_atom(s: &str) -> String {
    if needs_atom_quoting(s) {
        format_quoted(s)
    } else {
        s.to_owned()
    }
}

fn format_ref(s: &str) -> String {
    if s.is_empty() {
        return format_quoted(s);
    }
    if s.contains("://") {
        if s.starts_with(['"', '#', '*', '+', '-'])
            || s.starts_with("//")
            || s.chars()
                .any(|c| c.is_whitespace() || matches!(c, '|' | ']' | ')'))
        {
            return format_quoted(s);
        }
        return s.to_owned();
    }
    format_atom(s)
}

fn format_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

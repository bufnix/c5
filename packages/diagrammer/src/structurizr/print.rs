use std::fmt::Write;

use crate::ir::{
    Archetype, ArchetypeKind, AutoLayout, ComponentsDirective, Configuration, Directives,
    DocsDirective, DynamicStep, DynamicStepTarget, Element, ElementKind, FilterMode, HealthCheck,
    ImageSource, ImpliedRelationships, Perspective, Relationship, RemovedRelationship, Selector,
    SelectorKind, StyleAttribute, StyleRule, StyleRuleKind, View, ViewKind, ViewScope,
    ViewSelector, Workspace,
};

pub fn print_official(workspace: &Workspace) -> String {
    let mut printer = Printer { out: String::new() };
    printer.print_workspace(workspace);
    printer.out
}

struct Printer {
    out: String,
}

impl Printer {
    fn push_indent(&mut self, depth: usize) {
        for _ in 0..depth {
            self.out.push_str("    ");
        }
    }

    fn print_workspace(&mut self, ws: &Workspace) {
        self.out.push_str("workspace");
        if let Some(ext) = &ws.extends {
            let _ = write!(self.out, " extends {}", format_token_or_quoted(ext));
        } else {
            let positional = format_positional(&[ws.name.as_deref(), ws.description.as_deref()]);
            if !positional.is_empty() {
                let _ = write!(self.out, " {positional}");
            }
        }
        self.out.push_str(" {\n");

        self.print_directives(&ws.directives, 1);

        if !ws.properties.is_empty() {
            self.print_properties_block(&ws.properties, 1);
        }

        let has_model = !ws.archetypes.is_empty()
            || !ws.elements.is_empty()
            || !ws.relationships.is_empty()
            || !ws.removed_relationships.is_empty()
            || !ws.selectors.is_empty();
        if has_model {
            self.push_indent(1);
            self.out.push_str("model {\n");
            if !ws.archetypes.is_empty() {
                self.print_archetypes(&ws.archetypes, 2);
            }
            for el in &ws.elements {
                self.print_element(el, 2);
            }
            for rel in &ws.relationships {
                self.print_relationship(rel, 2);
            }
            for removed in &ws.removed_relationships {
                self.print_removed_relationship(removed, 2);
            }
            for selector in &ws.selectors {
                self.print_selector(selector, 2);
            }
            self.push_indent(1);
            self.out.push_str("}\n");
        }

        let has_styles = !ws.styles.rules.is_empty()
            || !ws.styles.light.is_empty()
            || !ws.styles.dark.is_empty();
        let has_views = !ws.views.is_empty()
            || has_styles
            || !ws.themes.is_empty()
            || !ws.terminology.is_empty()
            || !ws.view_properties.is_empty();
        if has_views {
            self.push_indent(1);
            self.out.push_str("views {\n");
            for view in &ws.views {
                self.print_view(view, 2);
            }
            if has_styles {
                self.print_styles(ws, 2);
            }
            if ws.themes.len() == 1 {
                self.push_indent(2);
                let _ = writeln!(self.out, "theme {}", format_token_or_quoted(&ws.themes[0]));
            } else if ws.themes.len() > 1 {
                self.push_indent(2);
                self.out.push_str("themes");
                for theme in &ws.themes {
                    let _ = write!(self.out, " {}", format_token_or_quoted(theme));
                }
                self.out.push('\n');
            }
            if !ws.terminology.is_empty() {
                self.print_terminology(&ws.terminology, 2);
            }
            if !ws.view_properties.is_empty() {
                self.print_properties_block(&ws.view_properties, 2);
            }
            self.push_indent(1);
            self.out.push_str("}\n");
        }

        if has_configuration(&ws.configuration) {
            self.print_configuration(&ws.configuration, 1);
        }

        self.out.push_str("}\n");
    }

    fn print_directives(&mut self, directives: &Directives, depth: usize) {
        for inc in &directives.includes {
            self.push_indent(depth);
            let _ = writeln!(self.out, "!include {}", format_token_or_quoted(inc));
        }
        if let Some(ids) = directives.identifiers {
            self.push_indent(depth);
            let _ = writeln!(self.out, "!identifiers {}", ids.as_official_str());
        }
        if let Some(imp) = &directives.implied_relationships {
            self.push_indent(depth);
            match imp {
                ImpliedRelationships::Enabled => self.out.push_str("!impliedRelationships true\n"),
                ImpliedRelationships::Disabled => {
                    self.out.push_str("!impliedRelationships false\n");
                }
                ImpliedRelationships::Custom(val) => {
                    let _ = writeln!(
                        self.out,
                        "!impliedRelationships {}",
                        format_token_or_quoted(val)
                    );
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
            let _ = write!(
                self.out,
                "!script {}",
                format_token_or_quoted(&script.target)
            );
            if script.body.is_empty() {
                self.out.push('\n');
            } else {
                self.out.push_str(" {\n");
                for line in &script.body {
                    self.push_indent(depth + 1);
                    let _ = writeln!(self.out, "{line}");
                }
                self.push_indent(depth);
                self.out.push_str("}\n");
            }
        }
        for plugin in &directives.plugins {
            self.push_indent(depth);
            let _ = write!(self.out, "!plugin {}", format_token_or_quoted(&plugin.fqcn));
            if plugin.parameters.is_empty() {
                self.out.push('\n');
            } else {
                self.out.push_str(" {\n");
                for (k, v) in &plugin.parameters {
                    self.push_indent(depth + 1);
                    let _ = writeln!(
                        self.out,
                        "{} {}",
                        format_token_or_quoted(k),
                        format_quoted(v)
                    );
                }
                self.push_indent(depth);
                self.out.push_str("}\n");
            }
        }
    }

    fn print_docs_directive(&mut self, kw: &str, doc: &DocsDirective, depth: usize) {
        self.push_indent(depth);
        let _ = write!(self.out, "{kw} {}", format_token_or_quoted(&doc.path));
        if let Some(fqcn) = &doc.fqcn {
            let _ = write!(self.out, " {}", format_token_or_quoted(fqcn));
        }
        self.out.push('\n');
    }

    fn print_components_directive(&mut self, comps: &ComponentsDirective, depth: usize) {
        self.push_indent(depth);
        self.out.push_str("!components {\n");
        for (k, v) in &comps.parameters {
            self.push_indent(depth + 1);
            let _ = writeln!(
                self.out,
                "{} {}",
                format_token_or_quoted(k),
                format_quoted(v)
            );
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_archetypes(&mut self, archetypes: &[Archetype], depth: usize) {
        self.push_indent(depth);
        self.out.push_str("archetypes {\n");
        for arch in archetypes {
            self.push_indent(depth + 1);
            let kw = match arch.kind {
                ArchetypeKind::Person => "person",
                ArchetypeKind::SoftwareSystem => "softwareSystem",
                ArchetypeKind::Container => "container",
                ArchetypeKind::Component => "component",
                ArchetypeKind::DeploymentNode => "deploymentNode",
                ArchetypeKind::InfrastructureNode => "infrastructureNode",
                ArchetypeKind::CustomElement => "element",
                ArchetypeKind::Relationship => "->",
            };
            let tags_csv = (!arch.tags.is_empty()).then(|| arch.tags.join(","));
            let positional = match arch.kind {
                ArchetypeKind::Person | ArchetypeKind::SoftwareSystem => format_positional(&[
                    arch.description.as_deref(),
                    tags_csv.as_deref(),
                    arch.url.as_deref(),
                ]),
                ArchetypeKind::Container
                | ArchetypeKind::Component
                | ArchetypeKind::DeploymentNode
                | ArchetypeKind::InfrastructureNode
                | ArchetypeKind::Relationship => format_positional(&[
                    arch.description.as_deref(),
                    arch.technology.as_deref(),
                    tags_csv.as_deref(),
                    arch.url.as_deref(),
                ]),
                ArchetypeKind::CustomElement => format_positional(&[
                    arch.technology.as_deref(),
                    arch.description.as_deref(),
                    tags_csv.as_deref(),
                    arch.url.as_deref(),
                ]),
            };
            let _ = write!(self.out, "{} = {kw}", arch.id);
            if !positional.is_empty() {
                let _ = write!(self.out, " {positional}");
            }
            let extra_tech = matches!(
                arch.kind,
                ArchetypeKind::Person | ArchetypeKind::SoftwareSystem
            ) && arch.technology.is_some();
            let has_block = arch.name.is_some()
                || extra_tech
                || !arch.properties.is_empty()
                || !arch.perspectives.is_empty();
            if has_block {
                self.out.push_str(" {\n");
                if let Some(name) = &arch.name {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "name {}", format_quoted(name));
                }
                if extra_tech && let Some(tech) = &arch.technology {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "technology {}", format_quoted(tech));
                }
                if !arch.properties.is_empty() {
                    self.print_properties_block(&arch.properties, depth + 2);
                }
                if !arch.perspectives.is_empty() {
                    self.print_perspectives_block(&arch.perspectives, depth + 2);
                }
                self.push_indent(depth + 1);
                self.out.push_str("}\n");
            } else {
                self.out.push('\n');
            }
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_element(&mut self, el: &Element, depth: usize) {
        self.push_indent(depth);
        let tags_csv = (!el.tags.is_empty()).then(|| el.tags.join(","));

        if el.kind == ElementKind::Group {
            let _ = writeln!(self.out, "group {} {{", format_quoted(&el.name));
            self.print_element_children(el, depth + 1, false, false, false, false);
            self.push_indent(depth);
            self.out.push_str("}\n");
            return;
        }

        if !el.id.is_empty() {
            let _ = write!(self.out, "{} = ", el.id);
        }

        let mut extra_desc = false;
        let mut extra_tech = false;
        let mut extra_tags = false;
        let mut extra_inst = false;

        match el.kind {
            ElementKind::Group => unreachable!(),
            ElementKind::Person => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.description.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "person {args}");
                extra_tech = el.technology.is_some();
                extra_inst = el.instances.is_some();
            }
            ElementKind::SoftwareSystem => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.description.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "softwareSystem {args}");
                extra_tech = el.technology.is_some();
                extra_inst = el.instances.is_some();
            }
            ElementKind::Container => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.description.as_deref(),
                    el.technology.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "container {args}");
                extra_inst = el.instances.is_some();
            }
            ElementKind::Component => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.description.as_deref(),
                    el.technology.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "component {args}");
                extra_inst = el.instances.is_some();
            }
            ElementKind::CustomElement => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.technology.as_deref(),
                    el.description.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "element {args}");
                extra_inst = el.instances.is_some();
            }
            ElementKind::DeploymentEnvironment => {
                let _ = write!(
                    self.out,
                    "deploymentEnvironment {}",
                    format_quoted(&el.name)
                );
                extra_desc = el.description.is_some();
                extra_tech = el.technology.is_some();
                extra_tags = !el.tags.is_empty();
                extra_inst = el.instances.is_some();
            }
            ElementKind::DeploymentGroup => {
                let _ = writeln!(self.out, "deploymentGroup {}", format_quoted(&el.name));
                return;
            }
            ElementKind::DeploymentNode => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.description.as_deref(),
                    el.technology.as_deref(),
                    tags_csv.as_deref(),
                    el.instances.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "deploymentNode {args}");
            }
            ElementKind::InfrastructureNode => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.description.as_deref(),
                    el.technology.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "infrastructureNode {args}");
                extra_inst = el.instances.is_some();
            }
            ElementKind::ContainerInstance | ElementKind::SoftwareSystemInstance => {
                let kw = if el.kind == ElementKind::SoftwareSystemInstance {
                    "softwareSystemInstance"
                } else {
                    "containerInstance"
                };
                let target = el.instance_of.as_deref().unwrap_or("");
                let _ = write!(self.out, "{kw} {target}");
                let groups_arg = if el.deployment_groups.is_empty() {
                    None
                } else if el.deployment_groups.len() == 1 {
                    Some(format_token_or_quoted(&el.deployment_groups[0]))
                } else {
                    Some(format_quoted(&el.deployment_groups.join(",")))
                };
                let trailing = format_instance_trailing(
                    groups_arg.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                );
                if !trailing.is_empty() {
                    let _ = write!(self.out, " {trailing}");
                }
                extra_desc = el.description.is_some();
                extra_tech = el.technology.is_some();
                extra_inst = el.instances.is_some();
            }
        }

        let extra_url = el.kind == ElementKind::DeploymentEnvironment && el.url.is_some();
        let has_block = extra_desc
            || extra_tech
            || extra_tags
            || extra_inst
            || extra_url
            || el.group.is_some()
            || el.health_check.is_some()
            || !el.properties.is_empty()
            || !el.perspectives.is_empty()
            || !el.docs.is_empty()
            || !el.adrs.is_empty()
            || !el.components.is_empty()
            || !el.children.is_empty()
            || !el.relationships.is_empty()
            || !el.removed_relationships.is_empty();

        if has_block {
            self.out.push_str(" {\n");
            if extra_url && let Some(url) = &el.url {
                self.push_indent(depth + 1);
                let _ = writeln!(self.out, "url {}", format_token_or_quoted(url));
            }
            self.print_element_children(
                el,
                depth + 1,
                extra_desc,
                extra_tech,
                extra_tags,
                extra_inst,
            );
            self.push_indent(depth);
            self.out.push_str("}\n");
        } else {
            self.out.push('\n');
        }
    }

    fn print_element_children(
        &mut self,
        el: &Element,
        depth: usize,
        extra_desc: bool,
        extra_tech: bool,
        extra_tags: bool,
        extra_inst: bool,
    ) {
        if extra_desc && let Some(desc) = &el.description {
            self.push_indent(depth);
            let _ = writeln!(self.out, "description {}", format_quoted(desc));
        }
        if extra_tech && let Some(tech) = &el.technology {
            self.push_indent(depth);
            let _ = writeln!(self.out, "technology {}", format_quoted(tech));
        }
        if extra_tags && !el.tags.is_empty() {
            self.push_indent(depth);
            let _ = writeln!(self.out, "tags {}", format_quoted(&el.tags.join(",")));
        }
        if extra_inst && let Some(inst) = &el.instances {
            self.push_indent(depth);
            let _ = writeln!(self.out, "instances {}", format_quoted(inst));
        }
        if let Some(group) = &el.group {
            self.push_indent(depth);
            let _ = writeln!(self.out, "group {}", format_quoted(group));
        }
        if let Some(hc) = &el.health_check {
            self.print_health_check(hc, depth);
        }
        if !el.properties.is_empty() {
            self.print_properties_block(&el.properties, depth);
        }
        if !el.perspectives.is_empty() {
            self.print_perspectives_block(&el.perspectives, depth);
        }
        for doc in &el.docs {
            self.print_docs_directive("!docs", doc, depth);
        }
        for adr in &el.adrs {
            self.print_docs_directive("!adrs", adr, depth);
        }
        for comps in &el.components {
            self.print_components_directive(comps, depth);
        }
        for child in &el.children {
            self.print_element(child, depth);
        }
        for rel in &el.relationships {
            self.print_relationship(rel, depth);
        }
        for removed in &el.removed_relationships {
            self.print_removed_relationship(removed, depth);
        }
    }

    fn print_health_check(&mut self, hc: &HealthCheck, depth: usize) {
        self.push_indent(depth);
        let _ = write!(
            self.out,
            "healthCheck {} {}",
            format_quoted(&hc.name),
            format_token_or_quoted(&hc.url)
        );
        if let Some(interval) = hc.interval {
            let _ = write!(self.out, " {interval}");
            if let Some(timeout) = hc.timeout {
                let _ = write!(self.out, " {timeout}");
            }
        }
        self.out.push('\n');
    }

    fn print_relationship(&mut self, rel: &Relationship, depth: usize) {
        self.push_indent(depth);
        if let Some(id) = &rel.id {
            let _ = write!(self.out, "{id} = ");
        }
        if let Some(src) = &rel.source {
            let _ = write!(self.out, "{src} ");
        }
        if let Some(arch) = &rel.archetype {
            let _ = write!(self.out, "--{arch}->");
        } else {
            self.out.push_str("->");
        }
        let _ = write!(self.out, " {}", rel.destination);
        let tags_csv = (!rel.tags.is_empty()).then(|| rel.tags.join(","));
        let positional = format_positional(&[
            rel.description.as_deref(),
            rel.technology.as_deref(),
            tags_csv.as_deref(),
            rel.url.as_deref(),
        ]);
        if !positional.is_empty() {
            let _ = write!(self.out, " {positional}");
        }
        if !rel.properties.is_empty() || !rel.perspectives.is_empty() {
            self.out.push_str(" {\n");
            if !rel.properties.is_empty() {
                self.print_properties_block(&rel.properties, depth + 1);
            }
            if !rel.perspectives.is_empty() {
                self.print_perspectives_block(&rel.perspectives, depth + 1);
            }
            self.push_indent(depth);
            self.out.push_str("}\n");
        } else {
            self.out.push('\n');
        }
    }

    fn print_removed_relationship(&mut self, removed: &RemovedRelationship, depth: usize) {
        self.push_indent(depth);
        let _ = writeln!(self.out, "{} -/> {}", removed.source, removed.destination);
    }

    fn print_properties_block(&mut self, props: &[(String, String)], depth: usize) {
        self.push_indent(depth);
        self.out.push_str("properties {\n");
        for (k, v) in props {
            self.push_indent(depth + 1);
            let _ = writeln!(
                self.out,
                "{} {}",
                format_token_or_quoted(k),
                format_quoted(v)
            );
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_perspectives_block(&mut self, perspectives: &[Perspective], depth: usize) {
        self.push_indent(depth);
        self.out.push_str("perspectives {\n");
        for p in perspectives {
            self.push_indent(depth + 1);
            if p.url.is_none() && (p.description.is_some() || p.value.is_some()) {
                let positional = format_positional(&[p.description.as_deref(), p.value.as_deref()]);
                let _ = writeln!(self.out, "{} {positional}", format_quoted(&p.name));
            } else {
                let _ = writeln!(self.out, "perspective {} {{", format_quoted(&p.name));
                if let Some(desc) = &p.description {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "description {}", format_quoted(desc));
                }
                if let Some(val) = &p.value {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "value {}", format_quoted(val));
                }
                if let Some(url) = &p.url {
                    self.push_indent(depth + 2);
                    let _ = writeln!(self.out, "url {}", format_token_or_quoted(url));
                }
                self.push_indent(depth + 1);
                self.out.push_str("}\n");
            }
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_selector(&mut self, selector: &Selector, depth: usize) {
        self.push_indent(depth);
        if let Some(alias) = &selector.alias {
            let _ = write!(self.out, "{alias} = ");
        }
        let kw = match selector.kind {
            SelectorKind::Element => "!element",
            SelectorKind::Elements => "!elements",
            SelectorKind::Relationship => "!relationship",
            SelectorKind::Relationships => "!relationships",
        };
        let expr = match selector.kind {
            SelectorKind::Element | SelectorKind::Relationship => {
                format_token_or_quoted(&selector.expression)
            }
            SelectorKind::Elements | SelectorKind::Relationships => {
                format_quoted(&selector.expression)
            }
        };
        let _ = writeln!(self.out, "{kw} {expr} {{");
        if !selector.tags.is_empty() {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "tags {}", format_quoted(&selector.tags.join(",")));
        }
        if let Some(desc) = &selector.description {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "description {}", format_quoted(desc));
        }
        if let Some(tech) = &selector.technology {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "technology {}", format_quoted(tech));
        }
        if let Some(inst) = &selector.instances {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "instances {}", format_quoted(inst));
        }
        if let Some(url) = &selector.url {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "url {}", format_token_or_quoted(url));
        }
        if !selector.properties.is_empty() {
            self.print_properties_block(&selector.properties, depth + 1);
        }
        if !selector.perspectives.is_empty() {
            self.print_perspectives_block(&selector.perspectives, depth + 1);
        }
        for rel in &selector.relationships {
            self.print_relationship(rel, depth + 1);
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_view(&mut self, view: &View, depth: usize) {
        self.push_indent(depth);
        match &view.kind {
            ViewKind::SystemLandscape => {
                self.out.push_str("systemLandscape");
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_standard_view_block(view, depth, false);
            }
            ViewKind::SystemContext { scope } => {
                let _ = write!(self.out, "systemContext {scope}");
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_standard_view_block(view, depth, false);
            }
            ViewKind::Container { scope } => {
                let _ = write!(self.out, "container {scope}");
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_standard_view_block(view, depth, false);
            }
            ViewKind::Component { scope } => {
                let _ = write!(self.out, "component {scope}");
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_standard_view_block(view, depth, false);
            }
            ViewKind::Filtered {
                base_key,
                mode,
                tags,
            } => {
                let mode_str = match mode {
                    FilterMode::Include => "include",
                    FilterMode::Exclude => "exclude",
                };
                let _ = write!(
                    self.out,
                    "filtered {} {mode_str} {}",
                    format_quoted(base_key),
                    format_quoted(&tags.join(","))
                );
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_view_meta_block(view, depth);
            }
            ViewKind::Dynamic { scope, steps } => {
                let _ = write!(self.out, "dynamic {}", format_view_scope(scope));
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                let has_block = !steps.is_empty()
                    || view.title.is_some()
                    || view.auto_layout.is_some()
                    || view.default
                    || !view.properties.is_empty();
                if has_block {
                    self.out.push_str(" {\n");
                    if let Some(title) = &view.title {
                        self.push_indent(depth + 1);
                        let _ = writeln!(self.out, "title {}", format_quoted(title));
                    }
                    for step in steps {
                        self.print_dynamic_step(step, depth + 1);
                    }
                    if let Some(layout) = &view.auto_layout {
                        self.print_autolayout(layout, depth + 1);
                    }
                    if view.default {
                        self.push_indent(depth + 1);
                        self.out.push_str("default\n");
                    }
                    if !view.properties.is_empty() {
                        self.print_properties_block(&view.properties, depth + 1);
                    }
                    self.push_indent(depth);
                    self.out.push_str("}\n");
                } else {
                    self.out.push('\n');
                }
            }
            ViewKind::Deployment { scope, environment } => {
                let _ = write!(
                    self.out,
                    "deployment {} {}",
                    format_view_scope(scope),
                    format_quoted(environment)
                );
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_standard_view_block(view, depth, false);
            }
            ViewKind::Custom => {
                self.out.push_str("custom");
                self.push_optional_positional(&[
                    view.key.as_deref(),
                    view.title.as_deref(),
                    view.description.as_deref(),
                ]);
                self.print_standard_view_block(view, depth, true);
            }
            ViewKind::Image { scope, source } => {
                let _ = write!(self.out, "image {}", format_view_scope(scope));
                if let Some(key) = &view.key {
                    let _ = write!(self.out, " {}", format_quoted(key));
                }
                let has_block = source.is_some()
                    || view.title.is_some()
                    || view.description.is_some()
                    || view.default
                    || !view.properties.is_empty();
                if has_block {
                    self.out.push_str(" {\n");
                    if let Some(src) = source {
                        self.print_image_source(src, depth + 1);
                    }
                    if let Some(title) = &view.title {
                        self.push_indent(depth + 1);
                        let _ = writeln!(self.out, "title {}", format_quoted(title));
                    }
                    if let Some(desc) = &view.description {
                        self.push_indent(depth + 1);
                        let _ = writeln!(self.out, "description {}", format_quoted(desc));
                    }
                    if view.default {
                        self.push_indent(depth + 1);
                        self.out.push_str("default\n");
                    }
                    if !view.properties.is_empty() {
                        self.print_properties_block(&view.properties, depth + 1);
                    }
                    self.push_indent(depth);
                    self.out.push_str("}\n");
                } else {
                    self.out.push('\n');
                }
            }
        }
    }

    fn push_optional_positional(&mut self, slots: &[Option<&str>]) {
        let formatted = format_positional(slots);
        if !formatted.is_empty() {
            let _ = write!(self.out, " {formatted}");
        }
    }

    fn print_standard_view_block(&mut self, view: &View, depth: usize, title_inlined: bool) {
        let has_title = !title_inlined && view.title.is_some();
        let has_block = has_title
            || !view.includes.is_empty()
            || !view.excludes.is_empty()
            || view.auto_layout.is_some()
            || view.default
            || !view.animations.is_empty()
            || !view.properties.is_empty();
        if !has_block {
            self.out.push('\n');
            return;
        }
        self.out.push_str(" {\n");
        if has_title && let Some(title) = &view.title {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "title {}", format_quoted(title));
        }
        if !view.includes.is_empty() {
            self.push_indent(depth + 1);
            self.out.push_str("include");
            for sel in &view.includes {
                let item = match sel {
                    ViewSelector::Wildcard => "*".to_owned(),
                    ViewSelector::ReluctantWildcard => "*?".to_owned(),
                    ViewSelector::Item(s) => format_token_or_quoted(s),
                };
                let _ = write!(self.out, " {item}");
            }
            self.out.push('\n');
        }
        if !view.excludes.is_empty() {
            self.push_indent(depth + 1);
            self.out.push_str("exclude");
            for sel in &view.excludes {
                if let ViewSelector::Item(s) = sel {
                    let _ = write!(self.out, " {}", format_token_or_quoted(s));
                }
            }
            self.out.push('\n');
        }
        if let Some(layout) = &view.auto_layout {
            self.print_autolayout(layout, depth + 1);
        }
        if view.default {
            self.push_indent(depth + 1);
            self.out.push_str("default\n");
        }
        if !view.animations.is_empty() {
            self.push_indent(depth + 1);
            self.out.push_str("animation {\n");
            for frame in &view.animations {
                self.push_indent(depth + 2);
                self.out.push_str(&frame.join(" "));
                self.out.push('\n');
            }
            self.push_indent(depth + 1);
            self.out.push_str("}\n");
        }
        if !view.properties.is_empty() {
            self.print_properties_block(&view.properties, depth + 1);
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_view_meta_block(&mut self, view: &View, depth: usize) {
        let has_block = view.title.is_some() || view.default || !view.properties.is_empty();
        if !has_block {
            self.out.push('\n');
            return;
        }
        self.out.push_str(" {\n");
        if let Some(title) = &view.title {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "title {}", format_quoted(title));
        }
        if view.default {
            self.push_indent(depth + 1);
            self.out.push_str("default\n");
        }
        if !view.properties.is_empty() {
            self.print_properties_block(&view.properties, depth + 1);
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_autolayout(&mut self, layout: &AutoLayout, depth: usize) {
        self.push_indent(depth);
        self.out.push_str("autoLayout");
        if let Some(dir) = layout.direction {
            let _ = write!(self.out, " {}", dir.as_str());
        }
        if let Some(rank) = layout.rank_separation {
            let _ = write!(self.out, " {rank}");
            if let Some(node) = layout.node_separation {
                let _ = write!(self.out, " {node}");
            }
        }
        self.out.push('\n');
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
                self.push_optional_positional(&[
                    step.description.as_deref(),
                    technology.as_deref(),
                ]);
            }
            DynamicStepTarget::Relationship(rel_id) => {
                self.out.push_str(rel_id);
                if let Some(desc) = &step.description {
                    let _ = write!(self.out, " {}", format_quoted(desc));
                }
            }
        }
        self.out.push('\n');
    }

    fn print_image_source(&mut self, src: &ImageSource, depth: usize) {
        self.push_indent(depth);
        match src {
            ImageSource::PlantUml(path) => {
                let _ = writeln!(self.out, "plantuml {}", format_token_or_quoted(path));
            }
            ImageSource::Mermaid(path) => {
                let _ = writeln!(self.out, "mermaid {}", format_token_or_quoted(path));
            }
            ImageSource::Image(path) => {
                let _ = writeln!(self.out, "image {}", format_token_or_quoted(path));
            }
            ImageSource::Kroki { format, source } => {
                let _ = writeln!(
                    self.out,
                    "kroki {} {}",
                    format_token_or_quoted(format),
                    format_token_or_quoted(source)
                );
            }
        }
    }

    fn print_styles(&mut self, ws: &Workspace, depth: usize) {
        self.push_indent(depth);
        self.out.push_str("styles {\n");
        for rule in &ws.styles.rules {
            self.print_style_rule(rule, depth + 1);
        }
        if !ws.styles.light.is_empty() {
            self.push_indent(depth + 1);
            self.out.push_str("light {\n");
            for rule in &ws.styles.light {
                self.print_style_rule(rule, depth + 2);
            }
            self.push_indent(depth + 1);
            self.out.push_str("}\n");
        }
        if !ws.styles.dark.is_empty() {
            self.push_indent(depth + 1);
            self.out.push_str("dark {\n");
            for rule in &ws.styles.dark {
                self.print_style_rule(rule, depth + 2);
            }
            self.push_indent(depth + 1);
            self.out.push_str("}\n");
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_style_rule(&mut self, rule: &StyleRule, depth: usize) {
        self.push_indent(depth);
        let kw = match rule.kind {
            StyleRuleKind::Element => "element",
            StyleRuleKind::Relationship => "relationship",
        };
        let _ = writeln!(self.out, "{kw} {} {{", format_quoted(&rule.tag));
        for attr in &rule.attributes {
            self.print_style_attr(attr, depth + 1);
        }
        if !rule.properties.is_empty() {
            self.print_properties_block(&rule.properties, depth + 1);
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_style_attr(&mut self, attr: &StyleAttribute, depth: usize) {
        self.push_indent(depth);
        self.out.push_str(&attr.name);
        if let Some(val) = &attr.value {
            let _ = write!(self.out, " {}", format_token_or_quoted(val));
        }
        self.out.push('\n');
    }

    fn print_terminology(&mut self, terms: &[(String, String)], depth: usize) {
        self.push_indent(depth);
        self.out.push_str("terminology {\n");
        for (k, v) in terms {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "{k} {}", format_quoted(v));
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }

    fn print_configuration(&mut self, cfg: &Configuration, depth: usize) {
        self.push_indent(depth);
        self.out.push_str("configuration {\n");
        if let Some(scope) = cfg.scope {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "scope {}", scope.as_official_str());
        }
        if let Some(vis) = cfg.visibility {
            self.push_indent(depth + 1);
            let _ = writeln!(self.out, "visibility {}", vis.as_official_str());
        }
        if !cfg.users.is_empty() {
            self.push_indent(depth + 1);
            self.out.push_str("users {\n");
            for user in &cfg.users {
                self.push_indent(depth + 2);
                let _ = writeln!(
                    self.out,
                    "{} {}",
                    format_token_or_quoted(&user.username),
                    user.role.as_official_str()
                );
            }
            self.push_indent(depth + 1);
            self.out.push_str("}\n");
        }
        if !cfg.properties.is_empty() {
            self.print_properties_block(&cfg.properties, depth + 1);
        }
        self.push_indent(depth);
        self.out.push_str("}\n");
    }
}

fn has_configuration(cfg: &Configuration) -> bool {
    cfg.scope.is_some()
        || cfg.visibility.is_some()
        || !cfg.users.is_empty()
        || !cfg.properties.is_empty()
}

fn format_view_scope(scope: &ViewScope) -> &str {
    match scope {
        ViewScope::Wildcard => "*",
        ViewScope::Element(id) => id.as_str(),
    }
}

fn format_positional(slots: &[Option<&str>]) -> String {
    let Some(last) = slots.iter().rposition(Option::is_some) else {
        return String::new();
    };
    slots[..=last]
        .iter()
        .map(|slot| format_quoted(slot.unwrap_or("")))
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_instance_trailing(
    groups_formatted: Option<&str>,
    tags: Option<&str>,
    url: Option<&str>,
) -> String {
    let last = if url.is_some() {
        2
    } else if tags.is_some() {
        1
    } else if groups_formatted.is_some() {
        0
    } else {
        return String::new();
    };
    let mut parts = Vec::with_capacity(last + 1);
    parts.push(groups_formatted.map_or_else(|| "\"\"".to_owned(), str::to_owned));
    if last >= 1 {
        parts.push(format_quoted(tags.unwrap_or("")));
    }
    if last >= 2 {
        parts.push(format_quoted(url.unwrap_or("")));
    }
    parts.join(" ")
}

fn format_token_or_quoted(s: &str) -> String {
    if s.is_empty()
        || s == "="
        || s == "->"
        || s == "-/>"
        || s == "#"
        || s.starts_with("//")
        || s.starts_with("/*")
        || s.starts_with("# ")
        || s.starts_with("#\t")
        || s.chars()
            .any(|c| c.is_whitespace() || matches!(c, '{' | '}' | ';' | '"'))
    {
        format_quoted(s)
    } else {
        s.to_owned()
    }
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

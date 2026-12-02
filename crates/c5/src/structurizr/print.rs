use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use crate::ir::{
    Archetype, ArchetypeKind, AutoLayout, ComponentsDirective, Configuration, Directives,
    DocsDirective, DynamicStep, DynamicStepTarget, Element, ElementKind, FilterMode, HealthCheck,
    IdentifierScope, ImageSource, ImpliedRelationships, Perspective, Relationship,
    RemovedRelationship, Selector, SelectorKind, StyleAttribute, StyleRule, StyleRuleKind, View,
    ViewKind, ViewScope, ViewSelector, Workspace,
};

pub fn print_official(workspace: &Workspace) -> String {
    let plan = WorkspacePlan::build(workspace);
    let mut printer = Printer {
        out: String::new(),
        plan: &plan,
    };
    printer.print_workspace(workspace);
    printer.out
}

struct ElementPlan {
    index: usize,
    printable_id: String,
    children: Vec<ElementPlan>,
}

struct WorkspacePlan {
    hierarchical: bool,
    elements: Vec<ElementPlan>,
    dotted_paths: Vec<String>,
    raw_paths: Vec<Vec<String>>,
    scope_ancestors: Vec<Vec<usize>>,
    is_deployment: Vec<bool>,
    element_paths: HashMap<String, usize>,
    element_flat: HashMap<String, usize>,
    scope_descendants: HashMap<usize, HashMap<String, usize>>,
}

impl WorkspacePlan {
    fn build(workspace: &Workspace) -> Self {
        let mut taken = collect_taken_ids(workspace);
        let mut builder = PlanBuilder {
            next_index: 0,
            dotted_paths: Vec::new(),
            raw_paths: Vec::new(),
            scope_ancestors: Vec::new(),
            is_deployment: Vec::new(),
            element_paths: HashMap::new(),
            element_flat: HashMap::new(),
            scope_descendants: HashMap::new(),
        };
        let mut raw_path_stack = Vec::new();
        let mut printable_path_stack = Vec::new();
        let mut scope_stack = Vec::new();
        let elements = workspace
            .elements
            .iter()
            .map(|el| {
                builder.build_element(
                    el,
                    &mut taken,
                    &mut raw_path_stack,
                    &mut printable_path_stack,
                    &mut scope_stack,
                    false,
                )
            })
            .collect();
        Self {
            hierarchical: workspace.directives.identifiers == Some(IdentifierScope::Hierarchical),
            elements,
            dotted_paths: builder.dotted_paths,
            raw_paths: builder.raw_paths,
            scope_ancestors: builder.scope_ancestors,
            is_deployment: builder.is_deployment,
            element_paths: builder.element_paths,
            element_flat: builder.element_flat,
            scope_descendants: builder.scope_descendants,
        }
    }

    fn resolve_element_index(
        &self,
        raw: &str,
        raw_path_stack: &[String],
        scope_stack: &[usize],
    ) -> Option<usize> {
        if let Some(&idx) = self.element_paths.get(raw) {
            return Some(idx);
        }
        if !raw_path_stack.is_empty() {
            let relative = format!("{}.{raw}", raw_path_stack.join("."));
            if let Some(&idx) = self.element_paths.get(&relative) {
                return Some(idx);
            }
        }
        for &ancestor_idx in scope_stack.iter().rev() {
            if let Some(descendants) = self.scope_descendants.get(&ancestor_idx)
                && let Some(&idx) = descendants.get(raw)
            {
                return Some(idx);
            }
        }
        self.element_flat.get(raw).copied()
    }

    fn resolve_ref(&self, raw: &str, raw_path_stack: &[String], scope_stack: &[usize]) -> String {
        if !self.hierarchical {
            return raw.to_owned();
        }
        if let Some(idx) = self.resolve_element_index(raw, raw_path_stack, scope_stack) {
            let path = &self.dotted_paths[idx];
            if !path.is_empty() {
                return path.clone();
            }
        }
        raw.to_owned()
    }

    fn scope_for_element(&self, raw: &str) -> (&[String], &[usize]) {
        if let Some(idx) = self.resolve_element_index(raw, &[], &[]) {
            (&self.raw_paths[idx], &self.scope_ancestors[idx])
        } else {
            (&[], &[])
        }
    }

    fn is_deployment_ref(&self, raw: &str) -> bool {
        if let Some(idx) = self.resolve_element_index(raw, &[], &[]) {
            return self.is_deployment[idx];
        }
        if let Some((head, _)) = raw.split_once('.')
            && let Some(idx) = self.resolve_element_index(head, &[], &[])
        {
            return self.is_deployment[idx];
        }
        false
    }
}

struct PlanBuilder {
    next_index: usize,
    dotted_paths: Vec<String>,
    raw_paths: Vec<Vec<String>>,
    scope_ancestors: Vec<Vec<usize>>,
    is_deployment: Vec<bool>,
    element_paths: HashMap<String, usize>,
    element_flat: HashMap<String, usize>,
    scope_descendants: HashMap<usize, HashMap<String, usize>>,
}

impl PlanBuilder {
    fn build_element(
        &mut self,
        el: &Element,
        taken: &mut HashSet<String>,
        raw_path_stack: &mut Vec<String>,
        printable_path_stack: &mut Vec<String>,
        scope_stack: &mut Vec<usize>,
        in_deployment: bool,
    ) -> ElementPlan {
        let index = self.next_index;
        self.next_index += 1;

        let el_is_deployment = in_deployment || is_deployment_kind(el.kind);
        self.is_deployment.push(el_is_deployment);

        let is_group = el.kind == ElementKind::Group;
        let printable_id = if is_group {
            String::new()
        } else if !el.id.is_empty() {
            el.id.clone()
        } else {
            allocate_unique_id(&synthesize_base_id(el), taken)
        };

        let dotted_path = if is_group {
            String::new()
        } else {
            printable_path_stack.push(printable_id.clone());
            printable_path_stack.join(".")
        };
        self.dotted_paths.push(dotted_path);

        let contributes_raw_path = !is_group && !el.id.is_empty();
        if contributes_raw_path {
            raw_path_stack.push(el.id.clone());
            let raw_full = raw_path_stack.join(".");
            self.element_paths.entry(raw_full).or_insert(index);
            self.element_flat.entry(el.id.clone()).or_insert(index);
            for &ancestor_idx in scope_stack.iter() {
                self.scope_descendants
                    .entry(ancestor_idx)
                    .or_default()
                    .entry(el.id.clone())
                    .or_insert(index);
            }
        }

        scope_stack.push(index);
        self.raw_paths.push(raw_path_stack.clone());
        self.scope_ancestors.push(scope_stack.clone());

        let children = el
            .children
            .iter()
            .map(|child| {
                self.build_element(
                    child,
                    taken,
                    raw_path_stack,
                    printable_path_stack,
                    scope_stack,
                    el_is_deployment,
                )
            })
            .collect();

        scope_stack.pop();
        if contributes_raw_path {
            raw_path_stack.pop();
        }
        if !is_group {
            printable_path_stack.pop();
        }

        ElementPlan {
            index,
            printable_id,
            children,
        }
    }
}

fn collect_taken_ids(workspace: &Workspace) -> HashSet<String> {
    let mut taken = HashSet::new();
    for arch in &workspace.archetypes {
        record_taken(&mut taken, &arch.id);
    }
    for el in &workspace.elements {
        collect_element_taken_ids(el, &mut taken);
    }
    for rel in &workspace.relationships {
        if let Some(id) = &rel.id {
            record_taken(&mut taken, id);
        }
    }
    for selector in &workspace.selectors {
        if let Some(alias) = &selector.alias {
            record_taken(&mut taken, alias);
        }
        for rel in &selector.relationships {
            if let Some(id) = &rel.id {
                record_taken(&mut taken, id);
            }
        }
    }
    taken
}

fn collect_element_taken_ids(el: &Element, taken: &mut HashSet<String>) {
    if el.kind != ElementKind::Group {
        record_taken(taken, &el.id);
    }
    for child in &el.children {
        collect_element_taken_ids(child, taken);
    }
    for rel in &el.relationships {
        if let Some(id) = &rel.id {
            record_taken(taken, id);
        }
    }
}

fn record_taken(taken: &mut HashSet<String>, id: &str) {
    if !id.is_empty() {
        taken.insert(id.to_ascii_lowercase());
    }
}

fn synthesize_base_id(el: &Element) -> String {
    let source = if !el.name.is_empty() {
        el.name.as_str()
    } else if let Some(target) = &el.instance_of {
        target.as_str()
    } else {
        "element"
    };
    let mut out = String::new();
    let mut word_index = 0usize;
    for word in source.split(|c: char| !c.is_ascii_alphanumeric()) {
        if word.is_empty() {
            continue;
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            if word_index == 0 {
                out.push(first.to_ascii_lowercase());
            } else {
                out.push(first.to_ascii_uppercase());
            }
            for ch in chars {
                out.push(ch.to_ascii_lowercase());
            }
            word_index += 1;
        }
    }
    if out.is_empty() {
        return "element".to_owned();
    }
    if out.as_bytes()[0].is_ascii_digit() {
        out.insert(0, 'e');
    }
    out
}

fn allocate_unique_id(base: &str, taken: &mut HashSet<String>) -> String {
    let lower = base.to_ascii_lowercase();
    if taken.insert(lower) {
        return base.to_owned();
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}{suffix}");
        if taken.insert(candidate.to_ascii_lowercase()) {
            return candidate;
        }
        suffix += 1;
    }
}

#[derive(Default, Clone, Copy)]
struct ExtraElementFields {
    description: bool,
    technology: bool,
    tags: bool,
    instances: bool,
}

struct Printer<'a> {
    out: String,
    plan: &'a WorkspacePlan,
}

impl Printer<'_> {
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
            self.print_model(ws);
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

    fn print_model(&mut self, ws: &Workspace) {
        self.push_indent(1);
        self.out.push_str("model {\n");
        if !ws.archetypes.is_empty() {
            self.print_archetypes(&ws.archetypes, 2);
        }
        let mut raw_path = Vec::new();
        let mut scopes = Vec::new();
        let plan = self.plan;

        if !ws.elements.iter().any(contains_deployment_environment) {
            for (el, el_plan) in ws.elements.iter().zip(&plan.elements) {
                self.print_element(el, el_plan, 2, &mut raw_path, &mut scopes);
            }
            for rel in &ws.relationships {
                self.print_relationship(rel, 2, &[], &[]);
            }
            for removed in &ws.removed_relationships {
                self.print_removed_relationship(removed, 2, &[], &[]);
            }
            for selector in &ws.selectors {
                self.print_selector(selector, 2);
            }
            self.push_indent(1);
            self.out.push_str("}\n");
            return;
        }

        let mut deployment_rel_ids = HashSet::new();
        for el in &ws.elements {
            collect_deployment_relationship_ids(el, false, &mut deployment_rel_ids);
        }

        let empty_aliases = HashSet::new();
        let mut static_rels = Vec::new();
        let mut deployment_rels = Vec::new();
        for rel in &ws.relationships {
            if self.is_deployment_relationship(rel, &empty_aliases) {
                if let Some(id) = &rel.id
                    && !id.is_empty()
                {
                    deployment_rel_ids.insert(id.as_str());
                }
                deployment_rels.push(rel);
            } else {
                static_rels.push(rel);
            }
        }

        let mut static_removed = Vec::new();
        let mut deployment_removed = Vec::new();
        for removed in &ws.removed_relationships {
            if self.is_deployment_removed_relationship(removed) {
                deployment_removed.push(removed);
            } else {
                static_removed.push(removed);
            }
        }

        let mut deployment_aliases = HashSet::new();
        let mut static_selectors = Vec::new();
        let mut deployment_selectors = Vec::new();
        for selector in &ws.selectors {
            if self.is_deployment_selector(selector, &deployment_rel_ids, &deployment_aliases) {
                if let Some(alias) = &selector.alias
                    && !alias.is_empty()
                {
                    deployment_aliases.insert(alias.as_str());
                }
                for rel in &selector.relationships {
                    if let Some(id) = &rel.id
                        && !id.is_empty()
                    {
                        deployment_rel_ids.insert(id.as_str());
                    }
                }
                deployment_selectors.push(selector);
            } else {
                static_selectors.push(selector);
            }
        }

        for (el, el_plan) in ws.elements.iter().zip(&plan.elements) {
            if !contains_deployment_environment(el) {
                self.print_element(el, el_plan, 2, &mut raw_path, &mut scopes);
            }
        }
        for rel in static_rels {
            self.print_relationship(rel, 2, &[], &[]);
        }
        for removed in static_removed {
            self.print_removed_relationship(removed, 2, &[], &[]);
        }
        for selector in static_selectors {
            self.print_selector(selector, 2);
        }
        for (el, el_plan) in ws.elements.iter().zip(&plan.elements) {
            if contains_deployment_environment(el) {
                self.print_element(el, el_plan, 2, &mut raw_path, &mut scopes);
            }
        }
        for rel in deployment_rels {
            self.print_relationship(rel, 2, &[], &[]);
        }
        for removed in deployment_removed {
            self.print_removed_relationship(removed, 2, &[], &[]);
        }
        for selector in deployment_selectors {
            self.print_selector(selector, 2);
        }

        self.push_indent(1);
        self.out.push_str("}\n");
    }

    fn is_deployment_relationship(
        &self,
        rel: &Relationship,
        deployment_aliases: &HashSet<&str>,
    ) -> bool {
        let is_dep_endpoint =
            |raw: &str| self.plan.is_deployment_ref(raw) || deployment_aliases.contains(raw);
        rel.source.as_deref().is_some_and(is_dep_endpoint) || is_dep_endpoint(&rel.destination)
    }

    fn is_deployment_removed_relationship(&self, removed: &RemovedRelationship) -> bool {
        self.plan.is_deployment_ref(&removed.source)
            || self.plan.is_deployment_ref(&removed.destination)
    }

    fn is_deployment_selector(
        &self,
        selector: &Selector,
        deployment_rel_ids: &HashSet<&str>,
        deployment_aliases: &HashSet<&str>,
    ) -> bool {
        match selector.kind {
            SelectorKind::Elements | SelectorKind::Relationships => true,
            SelectorKind::Element => {
                self.plan.is_deployment_ref(&selector.expression)
                    || deployment_aliases.contains(selector.expression.as_str())
                    || selector
                        .relationships
                        .iter()
                        .any(|rel| self.is_deployment_relationship(rel, deployment_aliases))
            }
            SelectorKind::Relationship => deployment_rel_ids.contains(selector.expression.as_str()),
        }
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

    fn print_element(
        &mut self,
        el: &Element,
        plan: &ElementPlan,
        depth: usize,
        raw_path: &mut Vec<String>,
        scopes: &mut Vec<usize>,
    ) {
        self.push_indent(depth);
        let tags_csv = (!el.tags.is_empty()).then(|| el.tags.join(","));

        if el.kind == ElementKind::Group {
            let _ = writeln!(self.out, "group {} {{", format_quoted(&el.name));
            scopes.push(plan.index);
            self.print_element_children(
                el,
                plan,
                depth + 1,
                ExtraElementFields::default(),
                raw_path,
                scopes,
            );
            scopes.pop();
            self.push_indent(depth);
            self.out.push_str("}\n");
            return;
        }

        if !plan.printable_id.is_empty() {
            let _ = write!(self.out, "{} = ", plan.printable_id);
        }

        let mut extra = ExtraElementFields::default();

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
                extra.technology = el.technology.is_some();
                extra.instances = el.instances.is_some();
            }
            ElementKind::SoftwareSystem => {
                let args = format_positional(&[
                    Some(el.name.as_str()),
                    el.description.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                ]);
                let _ = write!(self.out, "softwareSystem {args}");
                extra.technology = el.technology.is_some();
                extra.instances = el.instances.is_some();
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
                extra.instances = el.instances.is_some();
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
                extra.instances = el.instances.is_some();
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
                extra.instances = el.instances.is_some();
            }
            ElementKind::DeploymentEnvironment => {
                let _ = write!(
                    self.out,
                    "deploymentEnvironment {}",
                    format_quoted(&el.name)
                );
                extra.description = el.description.is_some();
                extra.technology = el.technology.is_some();
                extra.tags = !el.tags.is_empty();
                extra.instances = el.instances.is_some();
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
                extra.instances = el.instances.is_some();
            }
            ElementKind::ContainerInstance | ElementKind::SoftwareSystemInstance => {
                let kw = if el.kind == ElementKind::SoftwareSystemInstance {
                    "softwareSystemInstance"
                } else {
                    "containerInstance"
                };
                let target = el
                    .instance_of
                    .as_deref()
                    .map_or_else(String::new, |t| self.plan.resolve_ref(t, raw_path, scopes));
                let _ = write!(self.out, "{kw} {target}");
                let resolved_groups: Vec<String> = el
                    .deployment_groups
                    .iter()
                    .map(|dg| self.plan.resolve_ref(dg, raw_path, scopes))
                    .collect();
                let groups_arg = if resolved_groups.is_empty() {
                    None
                } else if resolved_groups.len() == 1 {
                    Some(format_token_or_quoted(&resolved_groups[0]))
                } else {
                    Some(format_quoted(&resolved_groups.join(",")))
                };
                let trailing = format_instance_trailing(
                    groups_arg.as_deref(),
                    tags_csv.as_deref(),
                    el.url.as_deref(),
                );
                if !trailing.is_empty() {
                    let _ = write!(self.out, " {trailing}");
                }
                extra.description = el.description.is_some();
                extra.technology = el.technology.is_some();
                extra.instances = el.instances.is_some();
            }
        }

        let extra_url = el.kind == ElementKind::DeploymentEnvironment && el.url.is_some();
        let has_block = extra.description
            || extra.technology
            || extra.tags
            || extra.instances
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
            let pushed_raw = !el.id.is_empty();
            if pushed_raw {
                raw_path.push(el.id.clone());
            }
            scopes.push(plan.index);
            self.print_element_children(el, plan, depth + 1, extra, raw_path, scopes);
            scopes.pop();
            if pushed_raw {
                raw_path.pop();
            }
            self.push_indent(depth);
            self.out.push_str("}\n");
        } else {
            self.out.push('\n');
        }
    }

    fn print_element_children(
        &mut self,
        el: &Element,
        plan: &ElementPlan,
        depth: usize,
        extra: ExtraElementFields,
        raw_path: &mut Vec<String>,
        scopes: &mut Vec<usize>,
    ) {
        if extra.description
            && let Some(desc) = &el.description
        {
            self.push_indent(depth);
            let _ = writeln!(self.out, "description {}", format_quoted(desc));
        }
        if extra.technology
            && let Some(tech) = &el.technology
        {
            self.push_indent(depth);
            let _ = writeln!(self.out, "technology {}", format_quoted(tech));
        }
        if extra.tags && !el.tags.is_empty() {
            self.push_indent(depth);
            let _ = writeln!(self.out, "tags {}", format_quoted(&el.tags.join(",")));
        }
        if extra.instances
            && let Some(inst) = &el.instances
        {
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
        for (child, child_plan) in el.children.iter().zip(&plan.children) {
            self.print_element(child, child_plan, depth, raw_path, scopes);
        }
        for rel in &el.relationships {
            self.print_relationship(rel, depth, raw_path, scopes);
        }
        for removed in &el.removed_relationships {
            self.print_removed_relationship(removed, depth, raw_path, scopes);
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

    fn print_relationship(
        &mut self,
        rel: &Relationship,
        depth: usize,
        raw_path: &[String],
        scopes: &[usize],
    ) {
        self.push_indent(depth);
        if let Some(id) = &rel.id
            && !id.is_empty()
        {
            let _ = write!(self.out, "{id} = ");
        }
        if let Some(src) = &rel.source {
            let resolved_src = self.plan.resolve_ref(src, raw_path, scopes);
            let _ = write!(self.out, "{resolved_src} ");
        }
        if let Some(arch) = &rel.archetype {
            let _ = write!(self.out, "--{arch}->");
        } else {
            self.out.push_str("->");
        }
        let resolved_dst = self.plan.resolve_ref(&rel.destination, raw_path, scopes);
        let _ = write!(self.out, " {resolved_dst}");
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

    fn print_removed_relationship(
        &mut self,
        removed: &RemovedRelationship,
        depth: usize,
        raw_path: &[String],
        scopes: &[usize],
    ) {
        self.push_indent(depth);
        let src = self.plan.resolve_ref(&removed.source, raw_path, scopes);
        let dst = self
            .plan
            .resolve_ref(&removed.destination, raw_path, scopes);
        let _ = writeln!(self.out, "{src} -/> {dst}");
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
            SelectorKind::Element => {
                let resolved = self.plan.resolve_ref(&selector.expression, &[], &[]);
                format_token_or_quoted(&resolved)
            }
            SelectorKind::Relationship => format_token_or_quoted(&selector.expression),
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
        let (rel_raw_path, rel_scopes) = if selector.kind == SelectorKind::Element {
            self.plan.scope_for_element(&selector.expression)
        } else {
            (&[][..], &[][..])
        };
        for rel in &selector.relationships {
            self.print_relationship(rel, depth + 1, rel_raw_path, rel_scopes);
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
                let resolved = self.plan.resolve_ref(scope, &[], &[]);
                let _ = write!(self.out, "systemContext {resolved}");
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_standard_view_block(view, depth, false);
            }
            ViewKind::Container { scope } => {
                let resolved = self.plan.resolve_ref(scope, &[], &[]);
                let _ = write!(self.out, "container {resolved}");
                self.push_optional_positional(&[view.key.as_deref(), view.description.as_deref()]);
                self.print_standard_view_block(view, depth, false);
            }
            ViewKind::Component { scope } => {
                let resolved = self.plan.resolve_ref(scope, &[], &[]);
                let _ = write!(self.out, "component {resolved}");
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
                let resolved_scope = self.format_view_scope(scope);
                let _ = write!(self.out, "dynamic {resolved_scope}");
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
                    let (step_raw_path, step_scopes) = match scope {
                        ViewScope::Element(id) => self.plan.scope_for_element(id),
                        ViewScope::Wildcard => (&[][..], &[][..]),
                    };
                    for step in steps {
                        self.print_dynamic_step(step, depth + 1, step_raw_path, step_scopes);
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
                let resolved_scope = self.format_view_scope(scope);
                let _ = write!(
                    self.out,
                    "deployment {resolved_scope} {}",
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
                let resolved_scope = self.format_view_scope(scope);
                let _ = write!(self.out, "image {resolved_scope}");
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

    fn format_view_scope(&self, scope: &ViewScope) -> String {
        match scope {
            ViewScope::Wildcard => "*".to_owned(),
            ViewScope::Element(id) => self.plan.resolve_ref(id, &[], &[]),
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
                    ViewSelector::Item(s) => {
                        let resolved = self.plan.resolve_ref(s, &[], &[]);
                        format_token_or_quoted(&resolved)
                    }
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
                    let resolved = self.plan.resolve_ref(s, &[], &[]);
                    let _ = write!(self.out, " {}", format_token_or_quoted(&resolved));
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
                let resolved_frame: Vec<String> = frame
                    .iter()
                    .map(|item| self.plan.resolve_ref(item, &[], &[]))
                    .collect();
                self.out.push_str(&resolved_frame.join(" "));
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

    fn print_dynamic_step(
        &mut self,
        step: &DynamicStep,
        depth: usize,
        raw_path: &[String],
        scopes: &[usize],
    ) {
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
                let resolved_src = self.plan.resolve_ref(source, raw_path, scopes);
                let resolved_dst = self.plan.resolve_ref(destination, raw_path, scopes);
                let _ = write!(self.out, "{resolved_src} -> {resolved_dst}");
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

fn is_deployment_kind(kind: ElementKind) -> bool {
    matches!(
        kind,
        ElementKind::DeploymentEnvironment
            | ElementKind::DeploymentGroup
            | ElementKind::DeploymentNode
            | ElementKind::InfrastructureNode
            | ElementKind::ContainerInstance
            | ElementKind::SoftwareSystemInstance
    )
}

fn contains_deployment_environment(el: &Element) -> bool {
    match el.kind {
        ElementKind::DeploymentEnvironment => true,
        ElementKind::Group => el.children.iter().any(contains_deployment_environment),
        _ => false,
    }
}

fn collect_deployment_relationship_ids<'a>(
    el: &'a Element,
    in_deployment: bool,
    ids: &mut HashSet<&'a str>,
) {
    let el_is_deployment = in_deployment || is_deployment_kind(el.kind);
    if el_is_deployment {
        for rel in &el.relationships {
            if let Some(id) = &rel.id
                && !id.is_empty()
            {
                ids.insert(id.as_str());
            }
        }
    }
    for child in &el.children {
        collect_deployment_relationship_ids(child, el_is_deployment, ids);
    }
}

fn has_configuration(cfg: &Configuration) -> bool {
    cfg.scope.is_some()
        || cfg.visibility.is_some()
        || !cfg.users.is_empty()
        || !cfg.properties.is_empty()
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

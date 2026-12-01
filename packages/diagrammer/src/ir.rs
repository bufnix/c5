use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Workspace {
    pub name: Option<String>,
    pub description: Option<String>,
    pub extends: Option<String>,
    pub properties: Vec<(String, String)>,
    pub archetypes: Vec<Archetype>,
    pub elements: Vec<Element>,
    pub relationships: Vec<Relationship>,
    pub removed_relationships: Vec<RemovedRelationship>,
    pub selectors: Vec<Selector>,
    pub views: Vec<View>,
    pub styles: Styles,
    pub themes: Vec<String>,
    pub terminology: Vec<(String, String)>,
    pub view_properties: Vec<(String, String)>,
    pub configuration: Configuration,
    pub directives: Directives,
}

impl Workspace {
    pub fn element_count(&self) -> usize {
        self.elements.iter().map(Element::count_recursive).sum()
    }

    pub fn relationship_count(&self) -> usize {
        let nested: usize = self
            .elements
            .iter()
            .map(Element::relationship_count_recursive)
            .sum();
        self.relationships.len() + nested
    }

    pub fn view_count(&self) -> usize {
        self.views.len()
    }

    pub fn deployment_instance_count(&self) -> usize {
        self.elements
            .iter()
            .map(Element::deployment_instance_count_recursive)
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub technology: Option<String>,
    pub tags: Vec<String>,
    pub url: Option<String>,
    pub instances: Option<String>,
    pub instance_of: Option<String>,
    pub deployment_groups: Vec<String>,
    pub health_check: Option<HealthCheck>,
    pub group: Option<String>,
    pub properties: Vec<(String, String)>,
    pub perspectives: Vec<Perspective>,
    pub kind: ElementKind,
    pub children: Vec<Element>,
    pub relationships: Vec<Relationship>,
    pub removed_relationships: Vec<RemovedRelationship>,
    pub docs: Vec<DocsDirective>,
    pub adrs: Vec<DocsDirective>,
    pub components: Vec<ComponentsDirective>,
}

impl Element {
    pub fn new(kind: ElementKind, id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            technology: None,
            tags: Vec::new(),
            url: None,
            instances: None,
            instance_of: None,
            deployment_groups: Vec::new(),
            health_check: None,
            group: None,
            properties: Vec::new(),
            perspectives: Vec::new(),
            kind,
            children: Vec::new(),
            relationships: Vec::new(),
            removed_relationships: Vec::new(),
            docs: Vec::new(),
            adrs: Vec::new(),
            components: Vec::new(),
        }
    }

    pub fn count_recursive(&self) -> usize {
        1 + self
            .children
            .iter()
            .map(Self::count_recursive)
            .sum::<usize>()
    }

    pub fn relationship_count_recursive(&self) -> usize {
        self.relationships.len()
            + self
                .children
                .iter()
                .map(Self::relationship_count_recursive)
                .sum::<usize>()
    }

    pub fn deployment_instance_count_recursive(&self) -> usize {
        let own = usize::from(matches!(
            self.kind,
            ElementKind::ContainerInstance | ElementKind::SoftwareSystemInstance
        ));
        own + self
            .children
            .iter()
            .map(Self::deployment_instance_count_recursive)
            .sum::<usize>()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    Person,
    SoftwareSystem,
    Container,
    Component,
    DeploymentEnvironment,
    DeploymentGroup,
    DeploymentNode,
    InfrastructureNode,
    ContainerInstance,
    SoftwareSystemInstance,
    CustomElement,
    Group,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthCheck {
    pub name: String,
    pub url: String,
    pub interval: Option<u32>,
    pub timeout: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Perspective {
    pub name: String,
    pub description: Option<String>,
    pub value: Option<String>,
    pub url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    pub id: Option<String>,
    pub source: Option<String>,
    pub destination: String,
    pub archetype: Option<String>,
    pub description: Option<String>,
    pub technology: Option<String>,
    pub tags: Vec<String>,
    pub url: Option<String>,
    pub properties: Vec<(String, String)>,
    pub perspectives: Vec<Perspective>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedRelationship {
    pub source: String,
    pub destination: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchetypeKind {
    Person,
    SoftwareSystem,
    Container,
    Component,
    DeploymentNode,
    InfrastructureNode,
    CustomElement,
    Relationship,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archetype {
    pub id: String,
    pub kind: ArchetypeKind,
    pub name: Option<String>,
    pub description: Option<String>,
    pub technology: Option<String>,
    pub tags: Vec<String>,
    pub url: Option<String>,
    pub properties: Vec<(String, String)>,
    pub perspectives: Vec<Perspective>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorKind {
    Element,
    Elements,
    Relationship,
    Relationships,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    pub kind: SelectorKind,
    pub alias: Option<String>,
    pub expression: String,
    pub tags: Vec<String>,
    pub description: Option<String>,
    pub technology: Option<String>,
    pub instances: Option<String>,
    pub url: Option<String>,
    pub properties: Vec<(String, String)>,
    pub perspectives: Vec<Perspective>,
    pub relationships: Vec<Relationship>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    pub kind: ViewKind,
    pub key: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub includes: Vec<ViewSelector>,
    pub excludes: Vec<ViewSelector>,
    pub auto_layout: Option<AutoLayout>,
    pub default: bool,
    pub animations: Vec<Vec<String>>,
    pub properties: Vec<(String, String)>,
}

impl View {
    pub fn new(kind: ViewKind) -> Self {
        Self {
            kind,
            key: None,
            title: None,
            description: None,
            includes: Vec::new(),
            excludes: Vec::new(),
            auto_layout: None,
            default: false,
            animations: Vec::new(),
            properties: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewKind {
    SystemLandscape,
    SystemContext {
        scope: String,
    },
    Container {
        scope: String,
    },
    Component {
        scope: String,
    },
    Filtered {
        base_key: String,
        mode: FilterMode,
        tags: Vec<String>,
    },
    Dynamic {
        scope: ViewScope,
        steps: Vec<DynamicStep>,
    },
    Deployment {
        scope: ViewScope,
        environment: String,
    },
    Custom,
    Image {
        scope: ViewScope,
        source: Option<ImageSource>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewScope {
    Wildcard,
    Element(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterMode {
    Include,
    Exclude,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewSelector {
    Wildcard,
    ReluctantWildcard,
    Item(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoLayout {
    pub direction: Option<LayoutDirection>,
    pub rank_separation: Option<u32>,
    pub node_separation: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutDirection {
    Tb,
    Bt,
    Lr,
    Rl,
}

impl LayoutDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tb => "tb",
            Self::Bt => "bt",
            Self::Lr => "lr",
            Self::Rl => "rl",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicStep {
    pub order: Option<String>,
    pub target: DynamicStepTarget,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicStepTarget {
    Interaction {
        source: String,
        destination: String,
        technology: Option<String>,
    },
    Relationship(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSource {
    PlantUml(String),
    Mermaid(String),
    Kroki { format: String, source: String },
    Image(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Styles {
    pub rules: Vec<StyleRule>,
    pub light: Vec<StyleRule>,
    pub dark: Vec<StyleRule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleRule {
    pub kind: StyleRuleKind,
    pub tag: String,
    pub attributes: Vec<StyleAttribute>,
    pub properties: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StyleRuleKind {
    Element,
    Relationship,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleAttribute {
    pub name: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Configuration {
    pub scope: Option<WorkspaceScope>,
    pub visibility: Option<Visibility>,
    pub users: Vec<UserPermission>,
    pub properties: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceScope {
    Landscape,
    SoftwareSystem,
    None,
}

impl WorkspaceScope {
    pub fn as_official_str(self) -> &'static str {
        match self {
            Self::Landscape => "landscape",
            Self::SoftwareSystem => "softwaresystem",
            Self::None => "none",
        }
    }

    pub fn as_cdsl_str(self) -> &'static str {
        match self {
            Self::Landscape => "land",
            Self::SoftwareSystem => "sys",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Private,
    Public,
}

impl Visibility {
    pub fn as_official_str(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Public => "public",
        }
    }

    pub fn as_cdsl_str(self) -> &'static str {
        match self {
            Self::Private => "priv",
            Self::Public => "pub",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPermission {
    pub username: String,
    pub role: UserRole,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserRole {
    Read,
    Write,
}

impl UserRole {
    pub fn as_official_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
        }
    }

    pub fn as_cdsl_str(self) -> &'static str {
        match self {
            Self::Read => "r",
            Self::Write => "w",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentifierScope {
    Flat,
    Hierarchical,
}

impl IdentifierScope {
    pub fn as_official_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Hierarchical => "hierarchical",
        }
    }

    pub fn as_cdsl_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Hierarchical => "hier",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImpliedRelationships {
    Enabled,
    Disabled,
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocsDirective {
    pub path: String,
    pub fqcn: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptDirective {
    pub target: String,
    pub body: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDirective {
    pub fqcn: String,
    pub parameters: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentsDirective {
    pub parameters: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Directives {
    pub identifiers: Option<IdentifierScope>,
    pub implied_relationships: Option<ImpliedRelationships>,
    pub includes: Vec<String>,
    pub docs: Vec<DocsDirective>,
    pub adrs: Vec<DocsDirective>,
    pub scripts: Vec<ScriptDirective>,
    pub plugins: Vec<PluginDirective>,
}

pub fn normalize_color(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.first() == Some(&b'#') {
        if bytes.len() == 4 && bytes[1..].iter().all(u8::is_ascii_hexdigit) {
            let mut out = String::with_capacity(7);
            out.push('#');
            for &b in &bytes[1..] {
                let c = (b as char).to_ascii_lowercase();
                out.push(c);
                out.push(c);
            }
            return out;
        }
        if bytes.len() == 7 && bytes[1..].iter().all(u8::is_ascii_hexdigit) {
            return value.to_ascii_lowercase();
        }
    }
    value.to_owned()
}

pub fn normalize_bool(value: &str) -> Option<&'static str> {
    match value.to_ascii_lowercase().as_str() {
        "t" | "true" => Some("true"),
        "f" | "false" => Some("false"),
        _ => None,
    }
}

pub fn normalize_style_key(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "bg" | "background" => "background".to_owned(),
        "color" | "colour" => "color".to_owned(),
        "sw" | "strokewidth" => "strokeWidth".to_owned(),
        "fs" | "fontsize" => "fontSize".to_owned(),
        "stroke" => "stroke".to_owned(),
        "thickness" => "thickness".to_owned(),
        "routing" => "routing".to_owned(),
        "style" => "style".to_owned(),
        "border" => "border".to_owned(),
        "opacity" => "opacity".to_owned(),
        "metadata" => "metadata".to_owned(),
        "description" => "description".to_owned(),
        "shape" => "shape".to_owned(),
        "icon" => "icon".to_owned(),
        "width" => "width".to_owned(),
        "height" => "height".to_owned(),
        "position" => "position".to_owned(),
        "jump" => "jump".to_owned(),
        _ => name.to_owned(),
    }
}

pub fn normalize_style_attribute(name: &str, value: Option<&str>) -> StyleAttribute {
    let key = normalize_style_key(name);
    let normalized_value = value.map(|v| match key.as_str() {
        "background" | "color" | "stroke" => normalize_color(v),
        "metadata" | "description" | "jump" => {
            normalize_bool(v).map_or_else(|| v.to_owned(), str::to_owned)
        }
        _ => v.to_owned(),
    });
    StyleAttribute {
        name: key,
        value: normalized_value,
    }
}

pub fn normalize_terminology_key(key: &str) -> String {
    match key.to_ascii_lowercase().as_str() {
        "p" | "person" => "person".to_owned(),
        "sys" | "softwaresystem" => "softwareSystem".to_owned(),
        "ct" | "container" => "container".to_owned(),
        "comp" | "component" => "component".to_owned(),
        "node" | "deploymentnode" => "deploymentNode".to_owned(),
        "infra" | "infrastructurenode" => "infrastructureNode".to_owned(),
        "rel" | "relationship" => "relationship".to_owned(),
        "metadata" => "metadata".to_owned(),
        _ => key.to_owned(),
    }
}

struct CanonicalMap {
    next_element: usize,
    next_relationship: usize,
    element_paths: HashMap<String, String>,
    element_flat: HashMap<String, String>,
    scope_descendants: HashMap<String, HashMap<String, String>>,
    relationships: HashMap<String, String>,
}

impl CanonicalMap {
    fn new() -> Self {
        Self {
            next_element: 0,
            next_relationship: 0,
            element_paths: HashMap::new(),
            element_flat: HashMap::new(),
            scope_descendants: HashMap::new(),
            relationships: HashMap::new(),
        }
    }

    fn collect_workspace(&mut self, workspace: &Workspace) {
        let mut path_stack = Vec::new();
        let mut canonical_stack = Vec::new();
        for element in &workspace.elements {
            self.collect_element(element, &mut path_stack, &mut canonical_stack);
        }
        for rel in &workspace.relationships {
            self.collect_relationship(rel);
        }
    }

    fn collect_element(
        &mut self,
        element: &Element,
        path_stack: &mut Vec<String>,
        canonical_stack: &mut Vec<String>,
    ) {
        self.next_element += 1;
        let new_id = format!("e{}", self.next_element);

        let contributes_path = element.kind != ElementKind::Group && !element.id.is_empty();
        if contributes_path {
            path_stack.push(element.id.clone());
            let full_path = path_stack.join(".");
            self.element_paths
                .entry(full_path)
                .or_insert_with(|| new_id.clone());
            self.element_flat
                .entry(element.id.clone())
                .or_insert_with(|| new_id.clone());
            for ancestor_id in canonical_stack.iter() {
                self.scope_descendants
                    .entry(ancestor_id.clone())
                    .or_default()
                    .entry(element.id.clone())
                    .or_insert_with(|| new_id.clone());
            }
        }

        canonical_stack.push(new_id);
        for child in &element.children {
            self.collect_element(child, path_stack, canonical_stack);
        }
        for rel in &element.relationships {
            self.collect_relationship(rel);
        }
        canonical_stack.pop();

        if contributes_path {
            path_stack.pop();
        }
    }

    fn collect_relationship(&mut self, rel: &Relationship) {
        if let Some(id) = &rel.id {
            self.next_relationship += 1;
            let new_id = format!("r{}", self.next_relationship);
            self.relationships.entry(id.clone()).or_insert(new_id);
        }
    }

    fn resolve_element(
        &self,
        raw: &str,
        path_stack: &[String],
        canonical_stack: &[String],
    ) -> String {
        if let Some(found) = self.element_paths.get(raw) {
            return found.clone();
        }
        if !path_stack.is_empty() {
            let relative = format!("{}.{raw}", path_stack.join("."));
            if let Some(found) = self.element_paths.get(&relative) {
                return found.clone();
            }
        }
        for ancestor_id in canonical_stack.iter().rev() {
            if let Some(descendants) = self.scope_descendants.get(ancestor_id)
                && let Some(found) = descendants.get(raw)
            {
                return found.clone();
            }
        }
        if let Some(found) = self.element_flat.get(raw) {
            return found.clone();
        }
        raw.to_owned()
    }

    fn resolve_relationship(&self, raw: &str) -> String {
        self.relationships
            .get(raw)
            .cloned()
            .unwrap_or_else(|| raw.to_owned())
    }
}

pub fn canonicalize(workspace: &Workspace) -> Workspace {
    let mut map = CanonicalMap::new();
    map.collect_workspace(workspace);

    let mut out = workspace.clone();
    let mut next_el = 0usize;
    let mut path_stack = Vec::new();
    let mut canonical_stack = Vec::new();
    for element in &mut out.elements {
        rewrite_element(
            element,
            &map,
            &mut next_el,
            &mut path_stack,
            &mut canonical_stack,
        );
    }

    for rel in &mut out.relationships {
        rewrite_relationship(rel, &map, &[], &[]);
    }

    for removed in &mut out.removed_relationships {
        removed.source = map.resolve_element(&removed.source, &[], &[]);
        removed.destination = map.resolve_element(&removed.destination, &[], &[]);
    }

    for selector in &mut out.selectors {
        if let Some(alias) = &mut selector.alias {
            *alias = map.resolve_element(alias, &[], &[]);
        }
        if selector.kind == SelectorKind::Element {
            selector.expression = map.resolve_element(&selector.expression, &[], &[]);
        } else if selector.kind == SelectorKind::Relationship {
            selector.expression = map.resolve_relationship(&selector.expression);
        }
        for rel in &mut selector.relationships {
            rewrite_relationship(rel, &map, &[], &[]);
        }
    }

    for view in &mut out.views {
        rewrite_view(view, &map);
    }

    out
}

fn rewrite_element(
    element: &mut Element,
    map: &CanonicalMap,
    next_el: &mut usize,
    path_stack: &mut Vec<String>,
    canonical_stack: &mut Vec<String>,
) {
    *next_el += 1;
    let new_id = format!("e{next_el}");
    let old_id = std::mem::replace(&mut element.id, new_id.clone());

    let contributes_path = element.kind != ElementKind::Group && !old_id.is_empty();
    if contributes_path {
        path_stack.push(old_id);
    }

    if let Some(target) = &mut element.instance_of {
        *target = map.resolve_element(target, path_stack, canonical_stack);
    }
    for dg in &mut element.deployment_groups {
        *dg = map.resolve_element(dg, path_stack, canonical_stack);
    }

    canonical_stack.push(new_id);
    for child in &mut element.children {
        rewrite_element(child, map, next_el, path_stack, canonical_stack);
    }
    for rel in &mut element.relationships {
        rewrite_relationship(rel, map, path_stack, canonical_stack);
    }
    for removed in &mut element.removed_relationships {
        removed.source = map.resolve_element(&removed.source, path_stack, canonical_stack);
        removed.destination =
            map.resolve_element(&removed.destination, path_stack, canonical_stack);
    }
    canonical_stack.pop();

    if contributes_path {
        path_stack.pop();
    }
}

fn rewrite_relationship(
    rel: &mut Relationship,
    map: &CanonicalMap,
    path_stack: &[String],
    canonical_stack: &[String],
) {
    if let Some(id) = &mut rel.id {
        *id = map.resolve_relationship(id);
    }
    if let Some(source) = &mut rel.source {
        *source = map.resolve_element(source, path_stack, canonical_stack);
    }
    rel.destination = map.resolve_element(&rel.destination, path_stack, canonical_stack);
}

fn rewrite_view(view: &mut View, map: &CanonicalMap) {
    match &mut view.kind {
        ViewKind::SystemContext { scope }
        | ViewKind::Container { scope }
        | ViewKind::Component { scope } => {
            *scope = map.resolve_element(scope, &[], &[]);
        }
        ViewKind::Dynamic { scope, steps } => {
            if let ViewScope::Element(id) = scope {
                *id = map.resolve_element(id, &[], &[]);
            }
            for step in steps {
                match &mut step.target {
                    DynamicStepTarget::Interaction {
                        source,
                        destination,
                        ..
                    } => {
                        *source = map.resolve_element(source, &[], &[]);
                        *destination = map.resolve_element(destination, &[], &[]);
                    }
                    DynamicStepTarget::Relationship(rel_id) => {
                        *rel_id = map.resolve_relationship(rel_id);
                    }
                }
            }
        }
        ViewKind::Deployment { scope, .. } | ViewKind::Image { scope, .. } => {
            if let ViewScope::Element(id) = scope {
                *id = map.resolve_element(id, &[], &[]);
            }
        }
        ViewKind::SystemLandscape | ViewKind::Filtered { .. } | ViewKind::Custom => {}
    }

    for sel in &mut view.includes {
        if let ViewSelector::Item(item) = sel {
            *item = map.resolve_element(item, &[], &[]);
        }
    }
    for sel in &mut view.excludes {
        if let ViewSelector::Item(item) = sel {
            *item = map.resolve_element(item, &[], &[]);
        }
    }
    for frame in &mut view.animations {
        for item in frame {
            *item = map.resolve_element(item, &[], &[]);
        }
    }
}

pub fn first_diff(left: &Workspace, right: &Workspace) -> Option<String> {
    if left == right {
        return None;
    }
    if left.name != right.name {
        return Some(format!("name: {:?} != {:?}", left.name, right.name));
    }
    if left.description != right.description {
        return Some(format!(
            "description: {:?} != {:?}",
            left.description, right.description
        ));
    }
    if left.extends != right.extends {
        return Some(format!(
            "extends: {:?} != {:?}",
            left.extends, right.extends
        ));
    }
    if left.properties != right.properties {
        return Some(format!(
            "properties: {:?} != {:?}",
            left.properties, right.properties
        ));
    }
    if left.archetypes != right.archetypes {
        return Some(format!(
            "archetypes: {:?} != {:?}",
            left.archetypes, right.archetypes
        ));
    }
    if left.elements != right.elements {
        if left.elements.len() != right.elements.len() {
            return Some(format!(
                "elements.len: {} != {}",
                left.elements.len(),
                right.elements.len()
            ));
        }
        for (idx, (l, r)) in left.elements.iter().zip(&right.elements).enumerate() {
            if l != r {
                return Some(format!("elements[{idx}]: {l:?} != {r:?}"));
            }
        }
    }
    if left.relationships != right.relationships {
        if left.relationships.len() != right.relationships.len() {
            return Some(format!(
                "relationships.len: {} != {}",
                left.relationships.len(),
                right.relationships.len()
            ));
        }
        for (idx, (l, r)) in left
            .relationships
            .iter()
            .zip(&right.relationships)
            .enumerate()
        {
            if l != r {
                return Some(format!("relationships[{idx}]: {l:?} != {r:?}"));
            }
        }
    }
    if left.removed_relationships != right.removed_relationships {
        return Some(format!(
            "removed_relationships: {:?} != {:?}",
            left.removed_relationships, right.removed_relationships
        ));
    }
    if left.selectors != right.selectors {
        return Some(format!(
            "selectors: {:?} != {:?}",
            left.selectors, right.selectors
        ));
    }
    if left.views != right.views {
        if left.views.len() != right.views.len() {
            return Some(format!(
                "views.len: {} != {}",
                left.views.len(),
                right.views.len()
            ));
        }
        for (idx, (l, r)) in left.views.iter().zip(&right.views).enumerate() {
            if l != r {
                return Some(format!("views[{idx}]: {l:?} != {r:?}"));
            }
        }
    }
    if left.styles != right.styles {
        return Some(format!("styles: {:?} != {:?}", left.styles, right.styles));
    }
    if left.themes != right.themes {
        return Some(format!("themes: {:?} != {:?}", left.themes, right.themes));
    }
    if left.terminology != right.terminology {
        return Some(format!(
            "terminology: {:?} != {:?}",
            left.terminology, right.terminology
        ));
    }
    if left.view_properties != right.view_properties {
        return Some(format!(
            "view_properties: {:?} != {:?}",
            left.view_properties, right.view_properties
        ));
    }
    if left.configuration != right.configuration {
        return Some(format!(
            "configuration: {:?} != {:?}",
            left.configuration, right.configuration
        ));
    }
    if left.directives != right.directives {
        return Some(format!(
            "directives: {:?} != {:?}",
            left.directives, right.directives
        ));
    }
    Some("workspaces differ".to_owned())
}

pub mod cdsl;
pub mod error;
pub mod ir;
pub mod structurizr;

pub use cdsl::{parse_cdsl, print_cdsl};
pub use error::{Error, ErrorKind};
pub use ir::{
    Archetype, ArchetypeKind, AutoLayout, ComponentsDirective, Configuration, Directives,
    DocsDirective, DynamicStep, DynamicStepTarget, Element, ElementKind, FilterMode, HealthCheck,
    IdentifierScope, ImageSource, ImpliedRelationships, LayoutDirection, Perspective,
    PluginDirective, Relationship, RemovedRelationship, ScriptDirective, Selector, SelectorKind,
    StyleAttribute, StyleRule, StyleRuleKind, Styles, UserPermission, UserRole, View, ViewKind,
    ViewScope, ViewSelector, Visibility, Workspace, WorkspaceScope, canonicalize, first_diff,
};
pub use structurizr::{parse_official, print_official};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

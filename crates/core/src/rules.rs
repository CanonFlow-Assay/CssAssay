use std::collections::{BTreeMap, BTreeSet};

use cssparser::Token;

use crate::{
    Finding, Location, MissingEvidence, Policy, Severity, Source, catalog,
    policy::{Features, Support},
    syntax::{self, Declaration, Item},
};

#[derive(Default)]
pub(super) struct SourceResult {
    pub declarations: usize,
    pub findings: Vec<Finding>,
    pub gaps: Vec<MissingEvidence>,
}

pub(super) fn check_source(source: Source<'_>, policy: &Policy, data: &Features) -> SourceResult {
    let mut scanner = Scanner {
        path: source.path,
        policy,
        data,
        result: SourceResult::default(),
    };
    let css = source.css.strip_prefix('\u{feff}').unwrap_or(source.css);
    if let Err(issue) = syntax::structure(css) {
        if issue.incomplete {
            scanner.gap(Some(issue.location), issue.message);
            return scanner.result;
        }
        scanner.finding(
            issue.location,
            catalog::SYNTAX,
            Severity::Error,
            issue.message,
        );
    }
    let items = syntax::stylesheet(css);
    if items.is_empty() {
        scanner.gap(None, "Supply a stylesheet with at least one CSS rule.");
    }
    scanner.walk(
        &items,
        Frame {
            top_level: true,
            ..Frame::default()
        },
    );
    scanner.result
}

struct Scanner<'a> {
    path: &'a str,
    policy: &'a Policy,
    data: &'a Features,
    result: SourceResult,
}

#[derive(Clone, Copy, Default)]
struct Frame<'a, 'css> {
    top_level: bool,
    selector: Option<&'css str>,
    guard: Option<Guard<'a, 'css>>,
}

#[derive(Clone, Copy)]
struct Guard<'a, 'css> {
    condition: &'css str,
    earlier_rules: Option<&'a BTreeMap<&'css str, Bases<'a, 'css>>>,
}

// Keep the last declaration at the strongest priority for each admitted
// property. Resets participate in the same ordering as literal bases.
#[derive(Default)]
struct Bases<'a, 'css>(BTreeMap<&'static str, &'a Declaration<'css>>);

impl<'a, 'css> Bases<'a, 'css> {
    fn record(&mut self, property: &'static str, declaration: &'a Declaration<'css>) {
        if declaration.important || !self.0.get(property).is_some_and(|prior| prior.important) {
            self.0.insert(property, declaration);
        }
    }

    fn observe(&mut self, declaration: &'a Declaration<'css>) {
        const PROPERTIES: &[&str] = &[
            "display",
            "color",
            "background-color",
            "border-color",
            "width",
            "height",
            "min-width",
            "min-height",
            "max-width",
            "max-height",
            "content-visibility",
        ];
        let name = declaration.name.to_ascii_lowercase();
        for &property in PROPERTIES {
            if name == property
                || name == "all"
                || shorthand_sets(&name, property)
                || (property == "border-color" && resets_border_side(&name))
            {
                self.record(property, declaration);
            }
        }
    }
}

fn resets_border_side(name: &str) -> bool {
    let Some(side) = name.strip_prefix("border-") else {
        return false;
    };
    matches!(
        side.strip_suffix("-color").unwrap_or(side),
        "top"
            | "right"
            | "bottom"
            | "left"
            | "inline"
            | "inline-start"
            | "inline-end"
            | "block"
            | "block-start"
            | "block-end"
    )
}

impl Scanner<'_> {
    fn walk<'a, 'css>(
        &mut self,
        items: &'a [Item<'css>],
        frame: Frame<'_, 'css>,
    ) -> Bases<'a, 'css> {
        let mut can_import = frame.top_level;
        let mut bases = Bases::default();
        let mut prior_rules = BTreeMap::new();
        let collect_rules = frame.guard.is_none()
            && frame.selector.is_none()
            && items
                .iter()
                .any(|item| matches!(item, Item::At {name, ..} if name == "supports"));
        let mut previous = None;
        for item in items {
            match item {
                Item::Declaration(declaration) => {
                    self.result.declarations += 1;
                    self.check_declaration(declaration, previous, &bases, frame);
                    bases.observe(declaration);
                }
                Item::Invalid { location, input } => {
                    if syntax::is_star_hack(input) {
                        self.legacy(
                            *location,
                            "Remove the star-prefixed Internet Explorer declaration.",
                        );
                    } else {
                        self.finding(
                            *location,
                            catalog::SYNTAX,
                            Severity::Error,
                            "Check the syntax of this rule or declaration.",
                        );
                    }
                }
                Item::Style {
                    selector,
                    children,
                    location,
                } => {
                    let mut features = BTreeSet::new();
                    if frame.selector.is_some() {
                        features.insert("nesting");
                    }
                    syntax::visit_tokens(selector, |token| match token {
                        Token::Function(name) if name.eq_ignore_ascii_case("has") => {
                            features.insert("has");
                        }
                        _ => {}
                    });
                    let tokens = syntax::direct_tokens(selector);
                    if tokens.windows(2).any(|pair| matches!(pair,
                        [Token::Colon, Token::Ident(name)] if name.eq_ignore_ascii_case("focus-visible")))
                    {
                        features.insert("focus-visible");
                    }
                    for feature in features {
                        self.check_feature(feature, *location, frame.guard, None);
                    }
                    let child_bases = self.walk(
                        children,
                        Frame {
                            top_level: false,
                            selector: Some(selector),
                            guard: frame.guard.map(|mut guard| {
                                if frame.selector.is_some() {
                                    guard.earlier_rules = None;
                                }
                                guard
                            }),
                        },
                    );
                    if collect_rules {
                        let prior = prior_rules.entry(*selector).or_insert_with(Bases::default);
                        for (property, declaration) in child_bases.0 {
                            prior.record(property, declaration);
                        }
                    }
                    self.check_layout(children);
                }
                Item::At {
                    name,
                    prelude,
                    children,
                    location,
                } => {
                    if name == "import" {
                        self.check_import(prelude, *location, can_import, children.is_some());
                    }
                    if let Some(feature) = at_feature(name, prelude) {
                        self.check_feature(feature, *location, frame.guard, None);
                    }
                    if let Some(children) = children {
                        let guard = if name == "supports" {
                            Some(Guard {
                                condition: prelude,
                                earlier_rules: collect_rules.then_some(&prior_rules),
                            })
                        } else {
                            frame.guard.map(|guard| Guard {
                                earlier_rules: None,
                                ..guard
                            })
                        };
                        self.walk(
                            children,
                            Frame {
                                top_level: false,
                                guard,
                                ..frame
                            },
                        );
                        if frame.selector.is_some() {
                            self.check_layout(children);
                        }
                    }
                }
            }
            previous = as_declaration(item);
            can_import &= matches!(item, Item::At { name, children: None, .. } if name == "layer" || name == "import");
        }
        bases
    }

    fn check_import(
        &mut self,
        prelude: &str,
        location: Location,
        can_import: bool,
        has_block: bool,
    ) {
        if !can_import || has_block {
            self.finding(
                location,
                catalog::IMPORT,
                Severity::Error,
                "Place this import before style rules and block at-rules.",
            );
        } else if !has_import_url(prelude) {
            self.finding(
                location,
                catalog::SYNTAX,
                Severity::Error,
                "Supply a URL or quoted file name for this import.",
            );
        } else {
            self.gap(Some(location), "Imported CSS was not resolved. Check a bundled stylesheet to observe the import closure.");
        }
    }

    fn check_declaration(
        &mut self,
        declaration: &Declaration<'_>,
        previous: Option<&Declaration<'_>>,
        bases: &Bases<'_, '_>,
        frame: Frame<'_, '_>,
    ) {
        if declaration.name.starts_with("--") {
            return;
        }
        let name = declaration.name.to_ascii_lowercase();
        let tokens = syntax::direct_tokens(declaration.value);
        let keywords = single_keyword(&tokens);
        if is_legacy(&name, &tokens, declaration.value) {
            self.legacy(
                declaration.location,
                "Replace this Internet Explorer syntax with a standard CSS declaration.",
            );
            return;
        }
        if tokens.is_empty() || (name == "display" && invalid_display(&tokens)) {
            self.finding(
                declaration.location,
                catalog::SYNTAX,
                Severity::Error,
                format!("Supply a valid value for {name}."),
            );
            return;
        }
        for feature in declaration_features(&name, &tokens, declaration.value) {
            self.check_feature(
                feature,
                declaration.location,
                frame.guard,
                Some(DeclarationContext {
                    declaration,
                    base: bases.0.get(name.as_str()).copied(),
                    selector: frame.selector,
                }),
            );
        }
        if matches!(
            name.as_str(),
            "margin-left" | "margin-right" | "padding-left" | "padding-right"
        ) {
            self.warn(
                declaration.location,
                catalog::LOGICAL,
                "Use logical spacing if this edge should follow the writing direction.",
            );
        }
        if matches!(
            name.as_str(),
            "height" | "min-height" | "block-size" | "min-block-size"
        ) && matches!(tokens.as_slice(), [Token::Dimension { value, unit, .. }] if (*value - 100.0).abs() < f32::EPSILON && unit.eq_ignore_ascii_case("vh"))
        {
            self.warn(declaration.location, catalog::VIEWPORT, "For a full-height panel, consider svh for stable fit or dvh to follow browser controls.");
        }
        if name == "font-size"
            && matches!(tokens.as_slice(), [Token::Dimension { unit, .. }] if is_viewport(unit))
        {
            self.warn(
                declaration.location,
                catalog::TYPE,
                "Add a font-relative component and verify the result at zoom.",
            );
        }
        if (name == "order"
            && matches!(tokens.as_slice(), [Token::Number { int_value: Some(value), .. }] if *value != 0))
            || (name == "flex-direction"
                && matches!(keywords.as_deref(), Some("row-reverse" | "column-reverse")))
            || (name == "grid-auto-flow" && has_ident(&tokens, "dense"))
        {
            self.warn(
                declaration.location,
                catalog::ORDER,
                "Check reading order and keyboard navigation after visual reordering.",
            );
        }
        if let Some(previous) = previous.filter(|previous| {
            (!previous.important || declaration.important)
                && shorthand_sets(&name, &previous.name.to_ascii_lowercase())
        }) {
            self.warn(
                declaration.location,
                catalog::SHORTHAND,
                format!(
                    "This {name} shorthand sets the earlier {} value in the same rule.",
                    previous.name
                ),
            );
        }
    }

    fn check_layout(&mut self, items: &[Item<'_>]) {
        let find = |name| last_declaration(items, name);
        if let Some(float) = find("float")
            && matches!(
                keyword(float.value).as_deref(),
                Some("left" | "right" | "inline-start" | "inline-end")
            )
            && find("width")
                .or_else(|| find("inline-size"))
                .is_some_and(|decl| {
                    matches!(
                        syntax::direct_tokens(decl.value).as_slice(),
                        [Token::Percentage { .. }]
                    )
                })
        {
            self.warn(
                float.location,
                catalog::FLOAT,
                "If these floats form columns, use Grid or Flexbox and gap.",
            );
        }
        if let Some(height) = find("height").or_else(|| find("block-size"))
            && is_fixed_length(height.value)
            && find("overflow")
                .or_else(|| find("overflow-y"))
                .is_some_and(|decl| {
                    matches!(keyword(decl.value).as_deref(), Some("hidden" | "clip"))
                })
        {
            self.warn(
                height.location,
                catalog::CLIPPING,
                "Check for clipped text and controls at narrow sizes and zoom.",
            );
        }
        if let Some(sizing) = find("box-sizing")
            && keyword(sizing.value).as_deref() == Some("content-box")
            && find("width")
                .or_else(|| find("inline-size"))
                .is_some_and(|decl| is_fixed_length(decl.value))
            && find("padding")
                .or_else(|| find("padding-inline"))
                .is_some_and(|decl| {
                    syntax::direct_tokens(decl.value).iter().any(
                        |token| matches!(token, Token::Dimension { value, .. } if *value > 0.0),
                    )
                })
        {
            self.warn(sizing.location, catalog::BOX, "The padding can increase the outside size. Use border-box if the size should include padding.");
        }
    }

    fn check_feature(
        &mut self,
        id: &str,
        location: Location,
        guard: Option<Guard<'_, '_>>,
        context: Option<DeclarationContext<'_, '_>>,
    ) {
        let Some(feature) = self.data.get(id) else {
            self.gap(
                Some(location),
                format!("No compatibility entry is available for {id}."),
            );
            return;
        };
        let reason = match self.policy.support(feature) {
            Support::Supported => return,
            Support::Unknown(reason) => {
                self.gap(Some(location), format!("{}: {reason}.", feature.name));
                return;
            }
            Support::BelowTarget(reason) => reason,
        };
        if let Some(guard) = guard {
            if !context.is_some_and(|context| self.has_guarded_fallback(context, guard)) {
                self.gap(Some(location), format!("{}: {reason}. No supported base declaration was established for this feature query.", feature.name));
            }
        } else if !context.is_some_and(|context| {
            context
                .base
                .is_some_and(|base| self.has_fallback(context.declaration, base))
        }) {
            self.finding(
                location,
                catalog::TARGET,
                self.policy.profile.policy_severity(),
                format!(
                    "{} is {reason}. Provide a supported base style for the target.",
                    feature.name
                ),
            );
        }
    }

    fn has_guarded_fallback(
        &self,
        context: DeclarationContext<'_, '_>,
        guard: Guard<'_, '_>,
    ) -> bool {
        let Some(selector) = context.selector else {
            return false;
        };
        let Some((property, value)) = syntax::supports_test(guard.condition) else {
            return false;
        };
        if !property.eq_ignore_ascii_case(&context.declaration.name)
            || value != context.declaration.value
        {
            return false;
        }
        guard
            .earlier_rules
            .and_then(|rules| rules.get(selector))
            .and_then(|bases| bases.0.get(property.as_str()))
            .is_some_and(|candidate| self.has_fallback(context.declaration, candidate))
    }

    fn has_fallback(&self, current: &Declaration<'_>, candidate: &Declaration<'_>) -> bool {
        if candidate.important != current.important
            || !candidate.name.eq_ignore_ascii_case(&current.name)
        {
            return false;
        }
        let name = current.name.to_ascii_lowercase();
        let tokens = syntax::direct_tokens(candidate.value);
        is_fallback_value(&name, &tokens)
            && declaration_features(&name, &tokens, candidate.value)
                .iter()
                .all(|id| {
                    self.data.get(*id).is_some_and(|feature| {
                        matches!(self.policy.support(feature), Support::Supported)
                    })
                })
    }

    fn warn(&mut self, location: Location, rule: &'static str, message: impl Into<String>) {
        self.finding(location, rule, Severity::Warning, message);
    }

    fn legacy(&mut self, location: Location, message: &'static str) {
        self.finding(
            location,
            catalog::LEGACY,
            self.policy.profile.policy_severity(),
            message,
        );
    }

    fn finding(
        &mut self,
        location: Location,
        rule: &'static str,
        severity: Severity,
        message: impl Into<String>,
    ) {
        self.result.findings.push(Finding {
            path: self.path.into(),
            location,
            rule,
            severity,
            message: message.into(),
        });
    }

    fn gap(&mut self, location: Option<Location>, reason: impl Into<String>) {
        self.result.gaps.push(MissingEvidence {
            path: self.path.into(),
            location,
            reason: reason.into(),
        });
    }
}

#[derive(Clone, Copy)]
struct DeclarationContext<'a, 'css> {
    declaration: &'a Declaration<'css>,
    base: Option<&'a Declaration<'css>>,
    selector: Option<&'css str>,
}

fn as_declaration<'a, 'css>(item: &'a Item<'css>) -> Option<&'a Declaration<'css>> {
    match item {
        Item::Declaration(declaration) => Some(declaration),
        _ => None,
    }
}

fn last_declaration<'a, 'css>(
    items: &'a [Item<'css>],
    name: &str,
) -> Option<&'a Declaration<'css>> {
    items
        .iter()
        .filter_map(as_declaration)
        .filter(|declaration| declaration.name.eq_ignore_ascii_case(name))
        .max_by_key(|declaration| declaration.important)
}

fn at_feature(name: &str, prelude: &str) -> Option<&'static str> {
    match name {
        "container" if !syntax::direct_tokens(prelude).iter().any(|token| matches!(
            token, Token::Function(name) if name.eq_ignore_ascii_case("style") || name.eq_ignore_ascii_case("scroll-state")
        )) => Some("container"),
        "layer" => Some("layer"),
        "scope" => Some("scope"),
        "starting-style" => Some("starting-style"),
        _ => None,
    }
}

fn has_import_url(prelude: &str) -> bool {
    cssparser::Parser::new(prelude)
        .expect_url_or_string()
        .is_ok()
}

fn declaration_features(name: &str, tokens: &[Token<'_>], raw: &str) -> BTreeSet<&'static str> {
    let mut features = BTreeSet::new();
    let value = single_keyword(tokens);
    let primary = match (name, value.as_deref()) {
        ("display", Some("grid")) => Some("grid"),
        ("display", Some("inline-grid")) => Some("inline-grid"),
        ("display", Some("flex")) => Some("flex"),
        ("display", Some("inline-flex")) => Some("inline-flex"),
        ("display", Some("flow-root")) => Some("flow-root"),
        ("grid-template-columns", _) if has_ident(tokens, "subgrid") => Some("subgrid-columns"),
        ("grid-template-rows", _) if has_ident(tokens, "subgrid") => Some("subgrid-rows"),
        ("container-type", Some("size" | "inline-size" | "normal")) => Some("container-type"),
        ("aspect-ratio", _) => Some("aspect-ratio"),
        ("content-visibility", Some("auto")) => Some("content-visibility"),
        ("anchor-name", _) => Some("anchor-name"),
        ("text-wrap", Some("balance")) => Some("text-wrap-balance"),
        _ => None,
    };
    features.extend(primary);
    syntax::visit_tokens(raw, |token| match token {
        Token::Function(function) => {
            features.extend(match function.to_ascii_lowercase().as_str() {
                "oklch" => Some("oklch"),
                "oklab" => Some("oklab"),
                "color-mix" => Some("color-mix"),
                "light-dark" => Some("light-dark"),
                "scroll" if name == "animation-timeline" => Some("scroll-timeline"),
                "view" if name == "animation-timeline" => Some("view-timeline"),
                _ => None,
            });
        }
        Token::Dimension { unit, .. }
            if is_viewport(unit)
                && !matches!(
                    unit.to_ascii_lowercase().as_str(),
                    "vw" | "vh" | "vmin" | "vmax"
                ) =>
        {
            features.insert("viewport-units");
        }
        _ => {}
    });
    features
}

fn is_legacy(name: &str, tokens: &[Token<'_>], raw: &str) -> bool {
    if name.starts_with("-ms-grid")
        || matches!(
            name,
            "_width" | "_height" | "_margin" | "_padding" | "_zoom"
        )
        || (name == "display"
            && matches!(
                single_keyword(tokens).as_deref(),
                Some("-ms-grid" | "-ms-inline-grid" | "-ms-flexbox" | "-ms-inline-flexbox")
            ))
    {
        return true;
    }
    let mut expression = false;
    syntax::visit_tokens(raw, |token| {
        expression |=
            matches!(token, Token::Function(name) if name.eq_ignore_ascii_case("expression"));
    });
    expression
        || (matches!(name, "filter" | "-ms-filter")
            && matches!(tokens.first(), Some(Token::Ident(progid)) if progid.eq_ignore_ascii_case("progid")))
}

fn invalid_display(tokens: &[Token<'_>]) -> bool {
    matches!(
        single_keyword(tokens).as_deref(),
        Some("gird" | "flxe" | "bolck" | "inline-felx")
    ) || matches!(
        tokens,
        [Token::Number { .. }
            | Token::Dimension { .. }
            | Token::Percentage { .. }
            | Token::QuotedString(_)]
    )
}

fn is_fallback_value(property: &str, tokens: &[Token<'_>]) -> bool {
    match property {
        "display" => matches!(
            single_keyword(tokens).as_deref(),
            Some(
                "block"
                    | "inline"
                    | "inline-block"
                    | "grid"
                    | "inline-grid"
                    | "flex"
                    | "inline-flex"
                    | "flow-root"
            )
        ),
        "color" | "background-color" | "border-color" => {
            matches!(tokens, [Token::Hash(value) | Token::IDHash(value)]
                if matches!(value.len(), 3 | 6) && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
                || matches!(
                    single_keyword(tokens).as_deref(),
                    Some(
                        "transparent"
                            | "black"
                            | "white"
                            | "red"
                            | "green"
                            | "blue"
                            | "rebeccapurple"
                    )
                )
        }
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height" => {
            matches!(tokens, [Token::Dimension { value, unit, .. }] if *value >= 0.0 && unit.eq_ignore_ascii_case("px"))
                || matches!(tokens, [Token::Percentage { unit_value, .. }] if *unit_value >= 0.0)
        }
        "content-visibility" => matches!(single_keyword(tokens).as_deref(), Some("visible")),
        _ => false,
    }
}

fn is_fixed_length(css: &str) -> bool {
    matches!(syntax::direct_tokens(css).as_slice(), [Token::Dimension { unit, .. }]
        if matches!(unit.to_ascii_lowercase().as_str(), "px" | "rem" | "em" | "cm" | "mm" | "pt" | "in"))
}

fn is_viewport(unit: &str) -> bool {
    let unit = unit.to_ascii_lowercase();
    let base = unit.strip_prefix(['s', 'l', 'd']).unwrap_or(&unit);
    matches!(base, "vw" | "vh" | "vmin" | "vmax" | "vi" | "vb")
}

fn keyword(css: &str) -> Option<String> {
    single_keyword(&syntax::direct_tokens(css))
}

fn single_keyword(tokens: &[Token<'_>]) -> Option<String> {
    match tokens {
        [Token::Ident(value)] => Some(value.to_ascii_lowercase()),
        _ => None,
    }
}

fn has_ident(tokens: &[Token<'_>], value: &str) -> bool {
    tokens
        .iter()
        .any(|token| matches!(token, Token::Ident(ident) if ident.eq_ignore_ascii_case(value)))
}

fn shorthand_sets(shorthand: &str, longhand: &str) -> bool {
    match shorthand {
        "margin" | "padding" => longhand
            .strip_prefix(shorthand)
            .is_some_and(|suffix| matches!(suffix, "-top" | "-right" | "-bottom" | "-left")),
        "background" => matches!(
            longhand,
            "background-color"
                | "background-image"
                | "background-size"
                | "background-position"
                | "background-repeat"
                | "background-clip"
                | "background-origin"
                | "background-attachment"
        ),
        "font" => matches!(
            longhand,
            "font-family" | "font-weight" | "font-size" | "font-style" | "line-height"
        ),
        "border" => matches!(
            longhand,
            "border-color"
                | "border-style"
                | "border-width"
                | "border-top-color"
                | "border-bottom-color"
                | "border-left-color"
                | "border-right-color"
        ),
        _ => false,
    }
}

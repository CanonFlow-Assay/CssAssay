use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Rule {
    pub id: &'static str,
    pub title: &'static str,
    pub modern_level: &'static str,
    pub explanation: &'static str,
}

pub const LEGACY: &str = "legacy-browser-syntax";
pub const SYNTAX: &str = "invalid-css";
pub const IMPORT: &str = "import-position";
pub const TARGET: &str = "browser-target";
pub const FALLBACK: &str = "fallback";
pub const LOGICAL: &str = "logical-edges";
pub const FLOAT: &str = "float-columns";
pub const BOX: &str = "box-sizing";
pub const CLIPPING: &str = "fixed-height-clipping";
pub const VIEWPORT: &str = "viewport-height";
pub const TYPE: &str = "viewport-font-size";
pub const ORDER: &str = "visual-order";
pub const SHORTHAND: &str = "shorthand-reset";

pub fn catalog() -> &'static [Rule] {
    &[
        Rule {
            id: LEGACY,
            title: "Retired browser syntax",
            modern_level: "error",
            explanation: "Flags named Internet Explorer hacks such as expression(), *zoom, and -ms-grid. Standard properties and interoperable prefixes are allowed.",
        },
        Rule {
            id: SYNTAX,
            title: "Invalid CSS",
            modern_level: "error",
            explanation: "Reports structural parse errors, empty standard declarations, and selected invalid display values.",
        },
        Rule {
            id: IMPORT,
            title: "Import placement",
            modern_level: "error",
            explanation: "Imports belong at the start of a stylesheet, after any charset and layer-order statements.",
        },
        Rule {
            id: TARGET,
            title: "Browser target",
            modern_level: "error",
            explanation: "Checks the supported syntax catalogue against the pinned Baseline snapshot or declared browser versions.",
        },
        Rule {
            id: FALLBACK,
            title: "Fallback evidence",
            modern_level: "inconclusive",
            explanation: "For selected declarations, accepts a supported earlier value in the same block or a matching base rule before an exact @supports test.",
        },
        Rule {
            id: LOGICAL,
            title: "Writing direction",
            modern_level: "warning",
            explanation: "Suggests logical spacing where an edge should follow writing direction.",
        },
        Rule {
            id: FLOAT,
            title: "Float columns",
            modern_level: "warning",
            explanation: "Suggests Grid or Flexbox for floated elements with percentage widths.",
        },
        Rule {
            id: BOX,
            title: "Box sizing",
            modern_level: "warning",
            explanation: "Explains the effect of padding on a fixed content-box size.",
        },
        Rule {
            id: CLIPPING,
            title: "Fixed height and clipping",
            modern_level: "warning",
            explanation: "Asks authors to check long text and zoom when a fixed height is combined with clipping.",
        },
        Rule {
            id: VIEWPORT,
            title: "Mobile viewport height",
            modern_level: "warning",
            explanation: "Explains when to consider small or dynamic viewport units for 100vh.",
        },
        Rule {
            id: TYPE,
            title: "Viewport-only font size",
            modern_level: "warning",
            explanation: "Suggests a font-relative component and a zoom test for text sized solely with viewport units.",
        },
        Rule {
            id: ORDER,
            title: "Visual order",
            modern_level: "warning",
            explanation: "Asks authors to verify visual, reading, and keyboard order when items are rearranged.",
        },
        Rule {
            id: SHORTHAND,
            title: "Shorthand reset",
            modern_level: "warning",
            explanation: "Points out a shorthand that sets the preceding longhand in the same rule.",
        },
    ]
}

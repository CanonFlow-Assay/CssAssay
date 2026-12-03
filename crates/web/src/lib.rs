use cssassay_core::{Policy, Source, catalog, check};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn check_css(css: &str, profile: &str, target: &str) -> Result<String, JsError> {
    let profile = profile
        .parse()
        .map_err(|error: String| JsError::new(&error))?;
    let targets = target.split_ascii_whitespace().collect::<Vec<_>>();
    let policy = Policy::new(profile, &targets).map_err(|error| JsError::new(&error))?;
    let source = Source {
        path: "playground.css",
        css,
    };
    let receipt = check(vec![source], &policy, Vec::new());
    serde_json::to_string_pretty(&receipt).map_err(|error| JsError::new(&error.to_string()))
}

#[wasm_bindgen]
pub fn rule_catalog() -> Result<String, JsError> {
    serde_json::to_string(catalog()).map_err(|error| JsError::new(&error.to_string()))
}

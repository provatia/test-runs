// The content of the item of `red-planet-item.xml`: a choice between Venus,
// A, and Mars, B, the correct one, scored by the match_correct template. An
// example includes it as an expression, with `let content = include!(...)`.
provatia_qti_runtime::ItemContent::new(provatia_qti::AssessmentItem::read(include_str!(
    concat!(env!("CARGO_MANIFEST_DIR"), "/doc/red-planet-item.xml")
))?)?

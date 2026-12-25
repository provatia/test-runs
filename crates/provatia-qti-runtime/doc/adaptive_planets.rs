// The setup of the adaptive section examples: the test of
// `adaptive-planets-test.xml`, whose adaptive section `S` holds the
// references `Q1` and `Q2`, both naming the item of `red-planet-item.xml`;
// the time a session of it starts; the section's identifier; and the
// identifiers of its references. An example includes it as an expression,
// with `let (content, start, section, q1, q2) = include!(...)`.
{
    use std::collections::BTreeMap;

    use provatia_qti::{AssessmentItem, AssessmentTest, Identifier};
    use provatia_qti_runtime::{TestContent, Timestamp};

    let item = AssessmentItem::read(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/doc/red-planet-item.xml"
    )))?;
    let test = AssessmentTest::read(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/doc/adaptive-planets-test.xml"
    )))?;
    let (q1, q2) = (Identifier::from_static("Q1"), Identifier::from_static("Q2"));
    let content = TestContent::new(
        test,
        &BTreeMap::new(),
        BTreeMap::from([(q1.clone(), item.clone()), (q2.clone(), item)]),
    )?;
    (
        content,
        Timestamp::from_unix_milliseconds(0),
        Identifier::from_static("S"),
        q1,
        q2,
    )
}

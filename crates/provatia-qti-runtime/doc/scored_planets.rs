// The setup of the test session examples: the test of
// `scored-planets-test.xml`, whose references `I1` and `I2` both name the item
// of `red-planet-item.xml`, the time a session of it starts, the keys of
// its items, and `mars`, a response that selects the item's correct choice.
// An example includes it as an expression, with
// `let (content, start, i1, i2, mars) = include!(...)`.
{
    use std::collections::BTreeMap;

    use provatia_qti::{AssessmentItem, AssessmentTest, Identifier, Single, VariableValue};
    use provatia_qti_runtime::{ItemKey, TestContent, Timestamp};

    let item = AssessmentItem::read(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/doc/red-planet-item.xml"
    )))?;
    let test = AssessmentTest::read(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/doc/scored-planets-test.xml"
    )))?;
    let (i1, i2) = (Identifier::from_static("I1"), Identifier::from_static("I2"));
    let content = TestContent::new(
        test,
        &BTreeMap::new(),
        BTreeMap::from([(i1.clone(), item.clone()), (i2.clone(), item)]),
    )?;
    let mars = BTreeMap::from([(
        Identifier::from_static("RESPONSE"),
        VariableValue::Single(Single::Identifier(Identifier::from_static("B"))),
    )]);
    (
        content,
        Timestamp::from_unix_milliseconds(0),
        ItemKey::from(i1),
        ItemKey::from(i2),
        mars,
    )
}

//! The items a session presents, as the selection and ordering rules of its
//! sections decide them from the seed.

use std::collections::BTreeSet;

use provatia_qti::{Identifier, VariableValue};
use provatia_qti_runtime::{TestContent, TestSession};

use crate::support::{at, constant, item_ref, points, rule, section, test, test_part, test_with};

/// The keys of the items `session` presents, as their fixtures write them.
fn presented(session: &TestSession, content: &TestContent) -> Vec<String> {
    session
        .presented_items(content)
        .map(|(key, _)| key.to_string())
        .collect()
}

/// qti/test-processing#Same seed, same assembly
#[test]
fn two_sessions_created_with_the_same_seed_present_the_same_items_in_the_same_order() {
    for fixture in ["selection/four-of-ten", "ordering/invisible-section-mixed"] {
        let content = test(fixture);
        for seed in 0..20 {
            assert_eq!(
                presented(&TestSession::new(&content, at(0), seed), &content),
                presented(&TestSession::new(&content, at(0), seed), &content),
                "{fixture} with seed {seed}"
            );
        }
        let assemblies: BTreeSet<Vec<String>> = (0..20)
            .map(|seed| presented(&TestSession::new(&content, at(0), seed), &content))
            .collect();
        assert!(assemblies.len() > 1, "{fixture} varies with the seed");
    }
}

#[test]
fn each_instance_of_a_reference_selected_with_replacement_draws_its_own_template_values() {
    let content = test("selection/with-replacement");
    let session = TestSession::new(&content, at(0), 3);
    let values: Vec<Option<VariableValue>> = session
        .presented_items(&content)
        .map(|(key, _)| {
            session
                .item_session(&content, key)
                .and_then(|item| item.variable(&Identifier::from_static("N")))
        })
        .collect();
    assert!(
        values.iter().any(|value| *value != values[0]),
        "each instance draws its own template values: {values:?}"
    );
}

/// qti/test-processing#Invisible section shuffled with its parent
#[test]
fn an_invisible_section_that_does_not_keep_together_mixes_its_items_with_its_parents() {
    let content = test("ordering/invisible-section-mixed");
    let parted = (0..100).any(|seed| {
        let order = presented(&TestSession::new(&content, at(0), seed), &content);
        let at = |key| order.iter().position(|presented| presented == key);
        at("I3")
            .zip(at("I4"))
            .is_some_and(|(i3, i4)| i3.abs_diff(i4) > 1)
    });
    assert!(parted, "a seed presents another item between I3 and I4");
    // An invisible section is kept together unless it says otherwise.
    let kept = test_with("ordering/invisible-section-mixed", |test| {
        test.replace(r#" keep-together="false""#, "")
    });
    for seed in 0..100 {
        let order = presented(&TestSession::new(&kept, at(0), seed), &kept);
        let at = |key| order.iter().position(|presented| presented == key);
        assert_eq!(
            at("I4"),
            at("I3").map(|i3| i3 + 1),
            "seed {seed}: {order:?}"
        );
    }
}

/// `I3` stands between the items of the hidden section where the two mix.
/// The test of interpretation INT-133 of the conformance suite.
///
/// qti/test-processing#Invisible section with a time limit
#[test]
fn a_linear_part_keeps_together_a_section_it_enters_and_leaves_as_one() {
    let (linear, nonlinear) = (["linear", "individual"], ["nonlinear", "individual"]);
    let limits = r#"<qti-time-limits max-time="60"/>"#;
    let holds = constant("boolean", "true");
    let condition = rule("qti-pre-condition", "", &holds);
    let exit = rule("qti-branch-rule", r#"target="EXIT_SECTION""#, &holds);
    let [plain, exiting] = ["", exit.as_str()].map(|held| item_ref("I1", held));
    for (modes, held, mixes) in [
        (linear, plain.clone(), true),
        (linear, limits.to_owned() + &plain, false),
        (linear, condition + &plain, false),
        (linear, exit.clone() + &plain, false),
        (linear, exiting.clone(), false),
        (linear, section("W", &exiting), true),
        (linear, section("W", &(exit.clone() + &plain)), false),
        (nonlinear, limits.to_owned() + &plain, true),
    ] {
        let hidden = section("V", &(held.clone() + &item_ref("I2", ""))).replacen(
            r#"visible="true""#,
            r#"visible="false" keep-together="false""#,
            1,
        );
        let shuffled = r#"<qti-ordering shuffle="true"/>"#.to_owned() + &hidden;
        let part = test_part(
            "P1",
            modes,
            &section("S", &(shuffled + &item_ref("I3", ""))),
        );
        let content = points(&[part]);
        let is_mixed = (0..50)
            .any(|seed| presented(&TestSession::new(&content, at(0), seed), &content)[1] == "I3");
        assert_eq!(is_mixed, mixes, "{modes:?} {held}");
    }
}

/// `I1` is in a section that selects with replacement, and `I2` is not.
#[test]
fn only_the_references_of_a_section_that_selects_with_replacement_are_numbered() {
    let selection = r#"<qti-selection select="2" with-replacement="true"/>"#;
    let required = item_ref("I1", "").replacen(' ', r#" required="true" "#, 1);
    let held = [
        section("S1", &format!("{selection}{required}")),
        section("S2", &item_ref("I2", "")),
    ];
    let content = points(&[test_part("P1", ["linear", "individual"], &held.concat())]);
    let session = TestSession::new(&content, at(0), 3);
    assert_eq!(presented(&session, &content), ["I1[1]", "I1[2]", "I2"]);
}

#[test]
fn a_required_section_is_selected_and_a_fixed_one_kept_in_place_whatever_the_seed() {
    let required = test("selection/required-section");
    let fixed = test("ordering/fixed-section");
    let mut orders = BTreeSet::new();
    for seed in 0..64 {
        assert_eq!(
            presented(&TestSession::new(&required, at(0), seed), &required),
            ["b1", "d1", "e1"],
            "seed {seed}: the selection of three takes the required sections"
        );
        let order = presented(&TestSession::new(&fixed, at(0), seed), &fixed);
        assert_eq!(
            [&order[0], &order[2], &order[4]],
            ["a1", "c1", "e1"],
            "seed {seed}"
        );
        orders.insert(order);
    }
    assert_eq!(
        orders.len(),
        6,
        "the three sections that are not fixed are shuffled"
    );
}

/// The fallback of an inclusion that was not resolved stands in its place.
#[test]
fn an_inclusion_among_the_members_of_a_section_gives_its_fallback() {
    let include = format!(
        r#"<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="absent.xml"><xi:fallback>{}</xi:fallback></xi:include>"#,
        item_ref("I2", "")
    );
    let held = [item_ref("I1", ""), include, item_ref("I3", "")].concat();
    let modes = ["linear", "individual"];
    let content = points(&[test_part("P1", modes, &section("S1", &held))]);
    let session = TestSession::new(&content, at(0), 3);
    assert_eq!(presented(&session, &content), ["I1", "I2", "I3"]);
}

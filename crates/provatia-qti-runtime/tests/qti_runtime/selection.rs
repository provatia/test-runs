//! The items a session presents, as the selection and ordering rules of its
//! sections decide them from the seed.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::{Identifier, VariableValue};
use provatia_qti_runtime::{Context, Exposure, ExposureLimit, TestContent, TestSession, TestSetup};

use crate::support::{at, by_reference, item_ref, points, section, test, test_part, test_with};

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

/// qti/test-processing#Section document in the place of its reference
#[test]
fn a_section_document_is_ordered_as_the_section_in_the_place_of_its_reference() {
    let inline = test("ordering/invisible-section-mixed");
    let s2 = Identifier::from_static("S2");
    for reference in ["S2", "R"] {
        let reference = Identifier::from_static(reference);
        let included = by_reference(&inline, &s2, &reference, |test| test);
        for seed in 0..50 {
            assert_eq!(
                presented(&TestSession::new(&included, at(0), seed), &included),
                presented(&TestSession::new(&inline, at(0), seed), &inline),
                "{reference} with seed {seed}"
            );
        }
    }
}

/// `I1` is in a section that selects with replacement, and `I2` is not.
#[test]
fn only_the_references_of_a_section_that_selects_with_replacement_are_numbered() {
    let selection = r#"<qti-selection select="2" with-replacement="true"/>"#;
    let held = [
        section("S1", &format!("{selection}{}", item_ref("I1", ""))),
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

/// The fixture `selection/four-of-ten`, whose one section selects `select`
/// of its references `Q01` to `Q10`, `Q07` required only when `required`.
fn pool(select: usize, required: bool) -> TestContent {
    test_with("selection/four-of-ten", |test| {
        let test = test.replace(r#"select="4""#, &format!(r#"select="{select}""#));
        if required {
            test
        } else {
            test.replace(r#" required="true""#, "")
        }
    })
}

/// The references a session of `content` created with `seed` presents,
/// with `sessions` earlier sessions each of which drew `drawn`, within an
/// exposure limit of 40 per cent.
fn drawn_within(
    content: &TestContent,
    seed: u64,
    sessions: u64,
    drawn: &[&'static str],
) -> BTreeSet<String> {
    let exposure = Exposure {
        limit: ExposureLimit::new(40).expect("40 is within 1 to 99"),
        sessions,
        drawn: drawn
            .iter()
            .map(|reference| (Identifier::from_static(reference), sessions))
            .collect::<BTreeMap<_, _>>(),
    };
    let setup = TestSetup {
        seed,
        context: Context::default(),
        additional_time: None,
        unit_additional_time: BTreeMap::new(),
        exposure: Some(exposure),
        part_schedule: BTreeMap::new(),
    };
    let session = TestSession::with_setup(content, at(0), setup).expect("no context is given");
    presented(&session, content).into_iter().collect()
}

/// The references `Q01` to `Q10` named by their numbers.
fn references(numbers: impl IntoIterator<Item = u8>) -> BTreeSet<String> {
    numbers
        .into_iter()
        .map(|number| format!("Q{number:02}"))
        .collect()
}

/// The test of interpretation INT-099 of the conformance suite.
///
/// qti/test-processing#Items of the first session left out
#[test]
fn a_session_within_an_exposure_limit_leaves_out_the_items_of_the_first() {
    let content = pool(4, false);
    for seed in 0..32 {
        let drawn = drawn_within(&content, seed, 1, &["Q01", "Q03", "Q05", "Q08"]);
        assert_eq!(drawn.len(), 4, "seed {seed}");
        assert!(
            drawn.is_subset(&references([2, 4, 6, 7, 9, 10])),
            "seed {seed}: {drawn:?}"
        );
    }
}

/// qti/test-processing#Too few items within the limit
#[test]
fn a_session_adds_items_over_the_limit_where_too_few_remain_within_it() {
    let content = pool(6, false);
    for seed in 0..32 {
        let drawn = drawn_within(
            &content,
            seed,
            1,
            &["Q01", "Q02", "Q03", "Q04", "Q05", "Q06"],
        );
        assert_eq!(drawn.len(), 6, "seed {seed}");
        assert!(
            drawn.is_superset(&references(7..=10)),
            "seed {seed}: {drawn:?}"
        );
    }
}

/// qti/test-processing#Item drawn by two of three sessions
#[test]
fn an_item_drawn_by_two_of_three_sessions_is_over_a_limit_of_40_per_cent() {
    let content = pool(4, false);
    for seed in 0..32 {
        let drawn = drawn_within(&content, seed, 2, &["Q01", "Q02", "Q03", "Q04"]);
        assert!(
            drawn.is_disjoint(&references(1..=4)),
            "seed {seed}: {drawn:?}"
        );
    }
}

/// A limit that preferred the items fewest sessions drew, over others within
/// it, would let a candidate foresee the next items from the last.
#[test]
fn the_items_within_the_limit_are_drawn_alike_however_often_they_were_drawn() {
    let content = pool(4, false);
    let setup = |seed| TestSetup {
        seed,
        context: Context::default(),
        additional_time: None,
        unit_additional_time: BTreeMap::new(),
        exposure: Some(Exposure {
            limit: ExposureLimit::new(40).expect("40 is within 1 to 99"),
            sessions: 4,
            drawn: BTreeMap::from(
                ["Q01", "Q02", "Q03"].map(|drawn| (Identifier::from_static(drawn), 1)),
            ),
        }),
        part_schedule: BTreeMap::new(),
    };
    let drawn_again = (0..32).any(|seed| {
        let session = TestSession::with_setup(&content, at(0), setup(seed)).expect("no context");
        presented(&session, &content)
            .iter()
            .any(|drawn| references(1..=3).contains(drawn))
    });
    assert!(
        drawn_again,
        "40 per cent of 5 sessions lets 2 draw an item, and 1 drew these"
    );
}

/// qti/test-processing#Required reference over the limit
#[test]
fn a_required_reference_is_drawn_over_the_limit() {
    let content = pool(4, true);
    for seed in 0..32 {
        let drawn = drawn_within(&content, seed, 1, &["Q01", "Q02", "Q03", "Q07"]);
        assert!(drawn.contains("Q07"), "seed {seed}: {drawn:?}");
        assert!(
            drawn.is_disjoint(&references(1..=3)),
            "seed {seed}: {drawn:?}"
        );
    }
}

/// qti/test-processing#Replaying a session drawn within an exposure limit
#[test]
fn two_sessions_with_the_same_seed_and_counts_draw_the_same_items_in_the_same_order() {
    let content = test_with("selection/four-of-ten", |test| {
        test.replace(r#" required="true""#, "").replace(
            "<qti-selection select=\"4\"/>",
            r#"<qti-selection select="4"/><qti-ordering shuffle="true"/>"#,
        )
    });
    let session = |seed| {
        let setup = TestSetup {
            seed,
            context: Context::default(),
            additional_time: None,
            unit_additional_time: BTreeMap::new(),
            exposure: Some(Exposure {
                limit: ExposureLimit::new(40).expect("40 is within 1 to 99"),
                sessions: 1,
                drawn: BTreeMap::from([(Identifier::from_static("Q01"), 1)]),
            }),
            part_schedule: BTreeMap::new(),
        };
        let session = TestSession::with_setup(&content, at(0), setup).expect("no context");
        presented(&session, &content)
    };
    for seed in 0..20 {
        assert_eq!(session(seed), session(seed), "seed {seed}");
    }
}

#[test]
fn an_exposure_limit_is_a_whole_share_from_1_to_99_per_cent() {
    assert_eq!(ExposureLimit::new(0), None);
    assert_eq!(ExposureLimit::new(1).map(ExposureLimit::percent), Some(1));
    assert_eq!(ExposureLimit::new(99).map(ExposureLimit::percent), Some(99));
    assert_eq!(ExposureLimit::new(100), None);
}

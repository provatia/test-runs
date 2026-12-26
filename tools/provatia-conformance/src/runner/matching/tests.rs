//! Tests of the comparison rules, one for each rule of the suite's guide.

use serde_json::json;

use super::*;

fn run(expected: &Value, actual: &Value) -> Result<(), String> {
    check(
        expected,
        Some(actual),
        &Location::default().member("report"),
        &Unordered::default(),
        &mut Captures::default(),
    )
}

#[test]
fn objects_match_partially_and_arrays_in_order() {
    let actual =
        json!({ "state": "closed", "variables": { "SCORE": { "base": { "float": 1 } }, "X": 1 } });
    assert_eq!(
        run(
            &json!({ "variables": { "SCORE": { "base": { "float": 1.0 } } } }),
            &actual
        ),
        Ok(())
    );
    assert_eq!(
        run(&json!({ "variables": { "Y": 1 } }), &actual),
        Err("report.variables.Y: expected 1, but it was not reported".to_owned())
    );
    assert_eq!(
        run(&json!(["A", "B"]), &json!(["B", "A"])),
        Err(r#"report[0]: expected "A", reported "B""#.to_owned())
    );
}

#[test]
fn an_empty_container_and_an_empty_string_match_null() {
    let null_cases = [
        (
            json!({ "list": null }),
            json!({ "list": { "identifier": [] } }),
        ),
        (json!({ "base": null }), json!({ "base": { "string": "" } })),
        (json!({ "record": null }), json!({ "record": [] })),
    ];
    for (null, empty) in null_cases {
        assert_eq!(run(&null, &empty), Ok(()));
        assert_eq!(run(&empty, &null), Ok(()));
    }
    for malformed in [
        json!({ "list": [] }),
        json!({ "list": { "identifier": [], "integer": [] } }),
    ] {
        assert!(run(&json!({ "list": null }), &malformed).is_err());
    }
    assert_eq!(
        run(
            &json!({ "base": null }),
            &json!({ "base": { "identifier": "" } })
        ),
        Err(r#"report.base: expected null, reported {"identifier":""}"#.to_owned())
    );
    assert_eq!(
        run(
            &json!({ "list": null }),
            &json!({ "list": { "string": [""] } })
        ),
        Err(r#"report.list: expected null, reported {"string":[""]}"#.to_owned())
    );
}

#[test]
fn a_multiple_value_matches_as_a_multiset_and_an_ordered_one_in_order() {
    let mut unordered = Unordered::default();
    unordered.insert(
        Location::default()
            .member("report")
            .member("variables")
            .member("TALLY"),
    );
    let check_tally = |expected: Value, actual: Value| {
        check(
            &json!({ "variables": { "TALLY": expected } }),
            Some(&json!({ "variables": { "TALLY": actual } })),
            &Location::default().member("report"),
            &unordered,
            &mut Captures::default(),
        )
    };
    assert_eq!(
        check_tally(
            json!({ "list": { "integer": [3, 1, 3] } }),
            json!({ "list": { "integer": [1, 3, 3] } })
        ),
        Ok(())
    );
    assert_eq!(
        check_tally(
            json!({ "list": { "duration": ["PT1M", "PT1H"] } }),
            json!({ "list": { "duration": ["PT3600S", "PT60S"] } })
        ),
        Ok(())
    );
    assert_eq!(
        check_tally(
            json!({ "list": { "integer": [3, 1, 3] } }),
            json!({ "list": { "integer": [1, 1, 3] } })
        ),
        Err(r#"report.variables.TALLY: expected {"list":{"integer":[3,1,3]}}, reported {"list":{"integer":[1,1,3]}}"#.to_owned())
    );
    assert_eq!(
        check_tally(
            json!({ "list": { "integer": [3, 1] } }),
            json!({ "list": { "float": [1.0, 3.0] } })
        ),
        Err(r#"report.variables.TALLY: expected {"list":{"integer":[3,1]}}, reported {"list":{"float":[1.0,3.0]}}"#.to_owned())
    );
    assert_eq!(
        run(
            &json!({ "variables": { "PODIUM": { "list": { "identifier": ["gold", "silver"] } } } }),
            &json!({ "variables": { "PODIUM": { "list": { "identifier": ["silver", "gold"] } } } })
        ),
        Err(
            r#"report.variables.PODIUM.list.identifier[0]: expected "gold", reported "silver""#
                .to_owned()
        )
    );
}

#[test]
fn a_pair_matches_in_either_order_and_a_directed_pair_in_order() {
    assert_eq!(
        run(
            &json!({ "base": { "pair": ["A", "B"] } }),
            &json!({ "base": { "pair": ["B", "A"] } })
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "list": { "pair": [["A", "B"], ["C", "D"]] } }),
            &json!({ "list": { "pair": [["B", "A"], ["D", "C"]] } })
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "base": { "pair": ["A", "B"] } }),
            &json!({ "base": { "pair": ["A", "C"] } })
        ),
        Err(r#"report.base: expected {"pair":["A","B"]}, reported {"pair":["A","C"]}"#.to_owned())
    );
    assert_eq!(
        run(
            &json!({ "base": { "directedPair": ["A", "B"] } }),
            &json!({ "base": { "directedPair": ["B", "A"] } })
        ),
        Err(r#"report.base.directedPair[0]: expected "A", reported "B""#.to_owned())
    );
}

#[test]
fn a_record_matches_field_by_field_in_any_order() {
    let expected = json!({ "record": [
        { "name": "rating", "base": { "integer": 4 } },
        { "name": "comment", "base": { "string": "Clear" } },
    ]});
    assert_eq!(
        run(
            &expected,
            &json!({ "record": [
                { "name": "comment", "base": { "string": "Clear" } },
                { "name": "rating", "base": { "integer": 4 } },
            ]})
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &expected,
            &json!({ "record": [
                { "name": "comment", "base": { "string": "Vague" } },
                { "name": "rating", "base": { "integer": 4 } },
            ]})
        ),
        Err(r#"report.comment.base.string: expected "Clear", reported "Vague""#.to_owned())
    );
    assert_eq!(
        run(
            &expected,
            &json!({ "record": [{ "name": "rating", "base": { "integer": 4 } }] })
        ),
        Err(r#"report: expected {"record":[{"base":{"integer":4},"name":"rating"},{"base":{"string":"Clear"},"name":"comment"}]}, reported {"record":[{"base":{"integer":4},"name":"rating"}]}"#.to_owned())
    );
}

/// A modal feedback of `FEEDBACK` with the identifier `correct`, shown
/// or hidden as `show_hide` says.
fn modal(show_hide: &str) -> Value {
    json!({
        "element": "qti-modal-feedback",
        "outcome": "FEEDBACK",
        "identifier": "correct",
        "showHide": show_hide,
    })
}

/// The check of `actual` against `expected`, both whole expectations,
/// as the runner checks a report.
fn item_run(expected: &Value, actual: &Value) -> Result<(), String> {
    check(
        expected,
        Some(actual),
        &Location::default(),
        &Unordered::default(),
        &mut Captures::default(),
    )
}

#[test]
fn feedback_matches_as_a_multiset_of_feedback_elements() {
    assert_eq!(
        item_run(
            &json!({ "item": { "feedback": [modal("show"), modal("hide") ] } }),
            &json!({ "item": { "feedback": [modal("hide"), modal("show") ] } })
        ),
        Ok(())
    );
    assert_eq!(
        item_run(
            &json!({ "item": { "feedback": [modal("hide") ] } }),
            &json!({ "item": { "feedback": [modal("show") ] } })
        ),
        Err(format!(
            "item.feedback: expected {}, reported {}",
            json!([modal("hide")]),
            json!([modal("show")])
        ))
    );
    assert_eq!(
        item_run(
            &json!({ "item": { "feedback": [modal("show") ] } }),
            &json!({ "item": { "feedback": [modal("show"), modal("show") ] } })
        ),
        Err(format!(
            "item.feedback: expected {}, reported {}",
            json!([modal("show")]),
            json!([modal("show"), modal("show")])
        ))
    );
}

#[test]
fn the_variables_of_an_item_result_match_as_a_multiset() {
    let results = |names: &[&str]| {
        let variables: Vec<Value> = names
            .iter()
            .map(|name| json!({ "identifier": name }))
            .collect();
        json!({ "test": { "stageRequest": { "itemResults": [{ "outcomeVariables": variables }] } } })
    };
    let expected = results(&["SCORE", "duration"]);
    assert_eq!(
        item_run(&expected, &results(&["duration", "SCORE"])),
        Ok(())
    );
    assert!(item_run(&expected, &results(&["duration", "SCORE", "THETA"])).is_err());
}

#[test]
fn presented_content_matches_by_its_text_and_an_omitted_element_by_null() {
    let actual = json!({ "presented": {
        "sum": { "element": "span", "text": "What is 3 + 4?" },
        "hint": null,
        "orbit": { "element": "object", "text": "", "parameters": { "radius": "3" } },
    }});
    assert_eq!(
        run(
            &json!({ "presented": {
                "sum": { "text": "What is 3 + 4?" },
                "hint": null,
                "orbit": { "parameters": { "radius": "3" } },
            }}),
            &actual
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "presented": { "sum": { "text": "What is 3 +4?" } } }),
            &actual
        ),
        Err(
            r#"report.presented.sum.text: expected "What is 3 +4?", reported "What is 3 + 4?""#
                .to_owned()
        )
    );
    assert_eq!(
        run(&json!({ "presented": { "hint": { "text": "" } } }), &actual),
        Err(r#"report.presented.hint: expected {"text":""}, reported null"#.to_owned())
    );
    assert_eq!(
        run(&json!({ "presented": { "sum": null } }), &actual),
        Err(
            r#"report.presented.sum: expected null, reported {"element":"span","text":"What is 3 + 4?"}"#
                .to_owned()
        )
    );
}

#[test]
fn integers_match_only_when_equal() {
    assert_eq!(
        run(
            &json!({ "base": { "integer": 9_007_199_254_740_993_i64 } }),
            &json!({ "base": { "integer": 9_007_199_254_740_993_i64 } })
        ),
        Ok(())
    );
    for (expected, reported) in [
        (
            json!({ "base": { "integer": 2_147_483_647 } }),
            json!({ "base": { "integer": 2_147_483_646 } }),
        ),
        (
            json!({ "base": { "integer": 9_007_199_254_740_993_i64 } }),
            json!({ "base": { "integer": 9_007_199_254_740_992_i64 } }),
        ),
        (
            json!({ "base": { "integer": 3 } }),
            json!({ "base": { "integer": 3.0 } }),
        ),
        (
            json!({ "list": { "integer": [1, 2_147_483_647] } }),
            json!({ "list": { "integer": [1, 2_147_483_646] } }),
        ),
    ] {
        assert_eq!(
            run(&expected, &reported),
            Err(format!("report: expected {expected}, reported {reported}"))
        );
    }
    assert_eq!(
        run(
            &json!({ "base": { "float": 2_147_483_647 } }),
            &json!({ "base": { "float": 2_147_483_647.000_001 } })
        ),
        Ok(()),
        "a float keeps its tolerance"
    );
}

#[test]
fn a_record_field_holding_an_integer_matches_only_when_equal() {
    let rating =
        |value: i64| json!({ "record": [{ "name": "rating", "base": { "integer": value } }] });
    assert_eq!(run(&rating(2_147_483_647), &rating(2_147_483_647)), Ok(()));
    assert_eq!(
        run(&rating(2_147_483_647), &rating(2_147_483_646)),
        Err(r#"report.rating: expected {"base":{"integer":2147483647}}, reported {"base":{"integer":2147483646}}"#.to_owned())
    );
}

#[test]
fn a_capture_inside_a_multiple_value_is_recorded() {
    let location = Location::default().member("variables").member("PICKED");
    let mut unordered = Unordered::default();
    unordered.insert(location.clone());
    let mut captures = Captures::default();
    check(
        &json!({ "variables": { "PICKED": { "list": { "identifier": ["B", { "$capture": "other" }] } } } }),
        Some(&json!({ "variables": { "PICKED": { "list": { "identifier": ["A", "B"] } } } })),
        &Location::default(),
        &unordered,
        &mut captures,
    )
    .expect("the value matches");
    assert_eq!(
        substitute(&json!({ "$captured": "other" }), &captures),
        Ok(json!("A"))
    );
}

#[test]
fn an_identifier_holding_a_full_stop_is_one_step_of_a_location() {
    let mut unordered = Unordered::default();
    unordered.insert(Location::default().member("variables").member("A.B"));
    let expected = json!({ "variables": {
        "A.B": { "list": { "integer": [3, 1] } },
        "A": { "list": { "integer": [3, 1] } },
    }});
    assert_eq!(
        check(
            &expected,
            Some(&json!({ "variables": {
                "A.B": { "list": { "integer": [1, 3] } },
                "A": { "list": { "integer": [3, 1] } },
            }})),
            &Location::default(),
            &unordered,
            &mut Captures::default(),
        ),
        Ok(())
    );
    assert_eq!(
        check(
            &expected,
            Some(&json!({ "variables": {
                "A.B": { "list": { "integer": [3, 1] } },
                "A": { "list": { "integer": [1, 3] } },
            }})),
            &Location::default(),
            &unordered,
            &mut Captures::default(),
        ),
        Err(r#"variables.A: expected {"list":{"integer":[3,1]}}, reported {"list":{"integer":[1,3]}}"#.to_owned())
    );
}

#[test]
fn durations_match_by_length_and_numbers_within_tolerance() {
    assert_eq!(
        run(
            &json!({ "base": { "duration": "PT60S" } }),
            &json!({ "base": { "duration": "PT1M" } })
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "base": { "duration": "PT60S" } }),
            &json!({ "base": { "duration": "PT61S" } })
        ),
        Err(r#"report: expected {"base":{"duration":"PT60S"}}, reported {"base":{"duration":"PT61S"}}"#.to_owned())
    );
    assert_eq!(run(&json!(0.3), &json!(0.1 + 0.2)), Ok(()));
    assert_eq!(
        run(&json!(0.3), &json!(0.300_001)),
        Err("report: expected 0.3, reported 0.300001".to_owned())
    );
}

/// The built-in `duration` variable is a duration value under a member
/// of the same name.
#[test]
fn the_duration_variable_matches_by_length_and_by_matcher() {
    let actual = json!({ "variables": { "duration": { "base": { "duration": "PT1M" } } } });
    assert_eq!(
        run(
            &json!({ "variables": { "duration": { "base": { "duration": "PT60S" } } } }),
            &actual
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "variables": { "duration": { "base": { "duration": "PT61S" } } } }),
            &actual
        ),
        Err(r#"report.variables.duration: expected {"base":{"duration":"PT61S"}}, reported {"base":{"duration":"PT1M"}}"#.to_owned())
    );
    assert_eq!(
        run(
            &json!({ "variables": { "duration": { "$capture": "spent" } } }),
            &actual
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "list": { "duration": ["PT1H", "P1D"] } }),
            &json!({ "list": { "duration": ["PT3600S", "PT24H"] } })
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "base": { "duration": "P1Y" } }),
            &json!({ "base": { "duration": "P1Y" } })
        ),
        Ok(())
    );
    assert_eq!(
        run(
            &json!({ "base": { "duration": "INF" } }),
            &json!({ "base": { "duration": "INF" } })
        ),
        Ok(()),
        "a duration that is not finite is compared as written"
    );
}

/// qti/conformance-suite#Choices left unshuffled
#[test]
fn a_reordered_permutation_is_not_the_listed_order() {
    let matcher = json!({ "$permutationOf": ["A", "B", "C"], "$reordered": true });
    assert_eq!(run(&matcher, &json!(["B", "A", "C"])), Ok(()));
    assert_eq!(
        run(&matcher, &json!(["A", "B", "C"])),
        Err(r#"report: expected another order than ["A", "B", "C"]"#.to_owned())
    );
}

#[test]
fn permutation_keeps_fixed_identifiers_in_place() {
    let matcher = json!({ "$permutationOf": ["A", "B", "C", "D"], "$fixed": ["D"] });
    assert_eq!(run(&matcher, &json!(["C", "A", "B", "D"])), Ok(()));
    assert_eq!(
        run(&matcher, &json!(["D", "A", "B", "C"])),
        Err(r#"report: expected D in its place of ["A", "B", "C", "D"], reported ["D", "A", "B", "C"]"#.to_owned())
    );
    assert_eq!(
        run(&matcher, &json!(["A", "B", "C"])),
        Err(
            r#"report: expected a permutation of ["A", "B", "C", "D"], reported ["A", "B", "C"]"#
                .to_owned()
        )
    );
}

#[test]
fn a_matcher_that_cannot_hold_or_be_read_fails() {
    assert_eq!(
        run(
            &json!({ "$permutationOf": ["A", "B"], "$fixed": ["C"] }),
            &json!(["B", "A"])
        ),
        Err(r#"report: expected C in its place of ["A", "B"], reported ["B", "A"]"#.to_owned())
    );
    let unread = run(&json!({ "$permutation": ["A"] }), &json!(["A"]))
        .expect_err("a matcher of an unknown member is no expectation");
    assert!(
        unread.starts_with("report: cannot read the matcher: unknown field `$permutation`"),
        "{unread}"
    );
}

#[test]
fn subset_has_its_size_its_required_members_and_the_order_of_the_list() {
    let matcher = json!({ "$subsetOf": ["I1", "I2", "I3", "I4"], "$size": 2, "$includes": ["I4"] });
    assert_eq!(run(&matcher, &json!(["I2", "I4"])), Ok(()));
    assert_eq!(
        run(&matcher, &json!(["I4", "I2"])),
        Err(
            r#"report: expected the order of ["I1", "I2", "I3", "I4"], reported ["I4", "I2"]"#
                .to_owned()
        )
    );
    assert_eq!(
        run(&matcher, &json!(["I1", "I2"])),
        Err(r#"report: expected I4 among ["I1", "I2"]"#.to_owned())
    );
    assert_eq!(
        run(&matcher, &json!(["I4", "I4"])),
        Err(r#"report: expected distinct identifiers drawn from ["I1", "I2", "I3", "I4"], reported ["I4", "I4"]"#.to_owned())
    );
    assert_eq!(
        run(&matcher, &json!(["I4", "I9"])),
        Err(r#"report: expected distinct identifiers drawn from ["I1", "I2", "I3", "I4"], reported ["I4", "I9"]"#.to_owned())
    );
}

#[test]
fn range_applies_to_single_numeric_values() {
    let matcher = json!({ "$range": [1, 10] });
    assert_eq!(run(&matcher, &json!({ "base": { "integer": 7 } })), Ok(()));
    assert_eq!(
        run(&matcher, &json!({ "base": { "integer": 11 } })),
        Err("report: expected a number in [1, 10], reported 11".to_owned())
    );
    assert_eq!(
        run(&matcher, &json!({ "base": { "identifier": "A" } })),
        Err(
            r#"report: expected a single number in [1, 10], reported {"base":{"identifier":"A"}}"#
                .to_owned()
        )
    );
}

#[test]
fn a_variable_named_feedback_matches_as_any_value() {
    let variable = json!({ "base": { "identifier": "correct" } });
    assert_eq!(
        item_run(
            &json!({ "item": { "variables": { "feedback": variable } } }),
            &json!({ "item": { "variables": { "feedback": variable } } })
        ),
        Ok(())
    );
    assert_eq!(
        item_run(
            &json!({ "test": { "items": { "I1": { "feedback": [modal("show"), modal("hide")] } } } }),
            &json!({ "test": { "items": { "I1": { "feedback": [modal("hide"), modal("show")] } } } })
        ),
        Ok(()),
        "the feedback of an item of a test matches as a multiset"
    );
}

#[test]
fn a_captured_value_matches_only_an_equal_value() {
    let mut captures = Captures::default();
    let location = Location::default().member("presented");
    let capture = json!({ "$capture": "choice" });
    let shown = json!({ "element": "span", "text": "A" });
    check(
        &capture,
        Some(&shown),
        &location,
        &Unordered::default(),
        &mut captures,
    )
    .expect("any value is captured");
    let more = json!({ "element": "span", "text": "A", "parameters": { "p": "1" } });
    assert_eq!(
        check(
            &json!({ "$captured": "choice" }),
            Some(&more),
            &location,
            &Unordered::default(),
            &mut captures
        ),
        Err(r#"presented.parameters: expected {"p":"1"}, but it was not reported"#.to_owned())
    );
}

#[test]
fn captured_values_are_checked_and_substituted() {
    let mut captures = Captures::default();
    let capture = json!({ "$capture": "order", "$permutationOf": ["A", "B"] });
    check(
        &capture,
        Some(&json!(["B", "A"])),
        &Location::default().member("order"),
        &Unordered::default(),
        &mut captures,
    )
    .expect("the value matches");
    let again = json!({ "$captured": "order" });
    assert_eq!(
        check(
            &again,
            Some(&json!(["B", "A"])),
            &Location::default().member("order"),
            &Unordered::default(),
            &mut captures
        ),
        Ok(())
    );
    assert_eq!(
        check(
            &again,
            Some(&json!(["A", "B"])),
            &Location::default().member("order"),
            &Unordered::default(),
            &mut captures
        ),
        Err(r#"order[0]: expected "B", reported "A""#.to_owned())
    );
    let input = json!({ "type": "respond", "responses": { "R": [{ "$captured": "order" }] } });
    assert_eq!(
        substitute(&input, &captures),
        Ok(json!({ "type": "respond", "responses": { "R": [["B", "A"]] } }))
    );
    assert_eq!(
        substitute(&json!({ "$captured": "missing" }), &captures),
        Err(r#"no value was captured as "missing""#.to_owned())
    );
}

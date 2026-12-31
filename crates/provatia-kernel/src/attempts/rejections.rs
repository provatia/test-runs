//! The problems of a request that an attempt's state or its test session
//! refuses.

use provatia_qti_runtime::{
    BrokenConstraint, InvalidResponse, ItemInputError, ItemKey, RefusedResponse, TestInputError,
    Violation,
};
use provatia_service::log;
use serde_json::json;

use crate::api::problem::{ApiError, Code, Invalid, ResponseConstraint};

/// An input the kernel gives an attempt's test session, whose rejection
/// [`input_rejected`] maps to a problem.
#[derive(Debug, Clone, Copy)]
pub(super) enum Input<'a> {
    /// Beginning the current item, when it is first presented.
    Begin,
    /// Saving responses to the item.
    Save(&'a ItemKey),
    /// Submitting the item.
    Submission(&'a ItemKey),
    /// A move to another item, or out of the test part.
    Move,
    /// Ending the test.
    End,
}

/// The problem of `input`, which the runtime rejected with `rejection`.
/// Restoring the attempt checks its stored state against the content it is
/// restored with, so a rejection for content that is not the state's own is
/// stored state that cannot be used, whatever the input.
pub(super) fn input_rejected(input: Input<'_>, rejection: &TestInputError) -> ApiError {
    let reason = || [("reason", json!(log::chain(rejection)))];
    match (input, rejection) {
        (_, TestInputError::OtherContent) => {
            ApiError::unusable_stored("attempt", &log::chain(rejection))
        }
        (_, TestInputError::AwaitingStage) => awaiting_stage(),
        (_, TestInputError::AwaitingOpening) => awaiting_opening(),
        // It is at no item, as while it awaits a stage too.
        (Input::Save(_), TestInputError::Suspended) => suspended(),
        (Input::Begin, _) => ApiError::internal("the current item cannot begin", reason()),
        (_, TestInputError::Closed) => {
            ApiError::new(Code::AttemptNotInProgress, "the test has ended")
        }
        (_, TestInputError::MinimumTime(wait)) => {
            ApiError::new(Code::MinimumTimeNotElapsed, rejection.to_string())
                .with_seconds_until_allowed(*wait)
        }
        (_, TestInputError::Comment(_)) => {
            ApiError::new(Code::CommentNotAllowed, rejection.to_string())
        }
        // The plan is wanting only where a time limit elapsed while a save
        // waited for the attempt's record, which the next request applies.
        (
            Input::Save(item) | Input::Submission(item),
            TestInputError::Item(ItemInputError::WrongState { .. })
            | TestInputError::NotCurrent(_)
            | TestInputError::PlanNotRestored,
        ) => item_not_open(item),
        (Input::Save(_), TestInputError::Item(error)) => match refused_entries(error) {
            Some(errors) => ApiError::new(
                Code::InvalidResponse,
                "responses are not values the item accepts; errors lists each",
            )
            .with_errors(errors),
            None => ApiError::new(Code::InvalidResponse, error.to_string()),
        },
        (Input::Save(_), _) => ApiError::new(Code::InvalidResponse, rejection.to_string()),
        (Input::Submission(_), TestInputError::Simultaneous) => {
            ApiError::new(Code::SimultaneousSubmission, rejection.to_string())
        }
        (
            Input::Submission(_),
            TestInputError::Item(ItemInputError::NoEndAttempt(_) | ItemInputError::Hidden(_)),
        ) => ApiError::invalid_request(vec![Invalid::field("interaction", log::chain(rejection))]),
        // A move on in a linear test part with individual submission
        // submits the item left.
        (
            Input::Submission(_) | Input::Move,
            TestInputError::Item(ItemInputError::Constraints(broken)),
        ) => ApiError::new(
            Code::InvalidResponse,
            "responses break constraints their interactions declare; errors lists each",
        )
        .with_errors(broken.iter().map(broken_entry)),
        (Input::Submission(_), TestInputError::Skipped(_)) => {
            ApiError::new(Code::InvalidResponse, log::chain(rejection))
        }
        (Input::Submission(_), _) => ApiError::internal("a submission was rejected", reason()),
        (Input::Move, _) => ApiError::new(Code::MoveNotAvailable, rejection.to_string()),
        (Input::End, _) => ApiError::internal("ending the test was rejected", reason()),
    }
}

/// The problem of a change to an item that is not presented, or is closed.
pub(super) fn item_not_open(key: &ItemKey) -> ApiError {
    ApiError::new(
        Code::ItemNotOpen,
        format!("the item {key} is not presented, or is closed"),
    )
}

/// The problem of a change to a completed attempt.
pub(super) fn completed() -> ApiError {
    ApiError::new(Code::AttemptNotInProgress, "the attempt is completed")
}

/// The problem of a request for the item of an attempt that awaits a stage.
pub(super) fn awaiting_stage() -> ApiError {
    ApiError::new(
        Code::AwaitingStage,
        "the attempt awaits the next stage of an adaptive section, so it presents no item until the stage arrives",
    )
}

/// The problem of a request for the item of an attempt that awaits the
/// opening of a test part.
pub(super) fn awaiting_opening() -> ApiError {
    ApiError::new(
        Code::AwaitingOpening,
        "the attempt awaits the opening of a test part, so it presents no item until the part opens",
    )
}

/// The problem of a change to a suspended attempt.
pub(super) fn suspended() -> ApiError {
    ApiError::new(
        Code::AttemptSuspended,
        "the attempt is suspended, so it accepts no change until it is resumed",
    )
}

/// The entries naming each response a save's `error` refuses, or `None`
/// when it refuses none.
fn refused_entries(error: &ItemInputError) -> Option<Vec<Invalid>> {
    match error {
        ItemInputError::Responses(refused) => Some(refused.iter().map(refused_entry).collect()),
        ItemInputError::UnknownResponse(variable)
        | ItemInputError::Unbound(variable)
        | ItemInputError::Hidden(variable)
        | ItemInputError::WrongType { variable, .. } => Some(vec![Invalid::response(
            variable.as_str(),
            None,
            error.to_string(),
        )]),
        _ => None,
    }
}

/// The entry naming the response of `refused`, with the constraint it goes
/// past, if any: none for a response that is no value its interaction
/// gives.
fn refused_entry(refused: &RefusedResponse) -> Invalid {
    let constraint = match refused.invalid {
        InvalidResponse::TooManyChoices(_) | InvalidResponse::TooManyPoints(_) => {
            Some(ResponseConstraint::MaxChoices)
        }
        InvalidResponse::TooManyAssociations(_) => Some(ResponseConstraint::MaxAssociations),
        InvalidResponse::OverusedChoice { .. } => Some(ResponseConstraint::MatchMax),
        InvalidResponse::TooManyStrings(_) => Some(ResponseConstraint::MaxStrings),
        InvalidResponse::NotAChoice(_)
        | InvalidResponse::RepeatedChoice(_)
        | InvalidResponse::NoStringValue
        | InvalidResponse::RecordField(_)
        | InvalidResponse::UntypedNumber
        | InvalidResponse::UnknownAssociation(_)
        | InvalidResponse::ExcludedAssociation(_)
        | InvalidResponse::RepeatedAssociation(_)
        | InvalidResponse::OutsideBounds
        | InvalidResponse::OffStep
        | InvalidResponse::MediaType(_)
        | InvalidResponse::PlayCount
        | InvalidResponse::EndAttempt => None,
    };
    Invalid::response(refused.variable.as_str(), constraint, refused.to_string())
}

/// The entry naming the response and the constraint of `broken`.
fn broken_entry(broken: &BrokenConstraint) -> Invalid {
    let constraint = match broken.violation {
        Violation::TooFewChoices(_) => ResponseConstraint::MinChoices,
        Violation::TooFewPairs(_) => ResponseConstraint::MinAssociations,
        Violation::ChoiceUnderused { .. } => ResponseConstraint::MatchMin,
        Violation::UnfilledGap(_) => ResponseConstraint::RequiredGap,
        Violation::TooFewStrings(_) => ResponseConstraint::MinStrings,
        Violation::PatternMask => ResponseConstraint::PatternMask,
        Violation::TooFewPlays(_) => ResponseConstraint::MinPlays,
    };
    Invalid::response(
        broken.variable.as_str(),
        Some(constraint),
        broken.to_string(),
    )
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use provatia_qti::Identifier;

    use super::*;

    #[test]
    fn an_input_rejected_for_content_other_than_its_state_is_an_internal_error() {
        let item = ItemKey::from(Identifier::from_static("I1"));
        let rejection = TestInputError::OtherContent;
        for input in [
            Input::Begin,
            Input::Save(&item),
            Input::Submission(&item),
            Input::Move,
            Input::End,
        ] {
            let response = input_rejected(input, &rejection).into_response();
            assert_eq!(
                response.status(),
                StatusCode::INTERNAL_SERVER_ERROR,
                "{input:?}"
            );
        }
    }
}

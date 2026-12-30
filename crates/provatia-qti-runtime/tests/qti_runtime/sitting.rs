//! A session beside the content it runs, for tests that state what follows
//! from a few inputs. An input that is refused fails the test.

use provatia_qti::{Identifier, VariableValue};
use provatia_qti_runtime::{
    ExternalScore, Move, Restored, TestContent, TestInputError, TestSession,
};

use crate::support::{at, choice, key, standing};

pub(crate) struct Sitting {
    pub(crate) content: TestContent,
    pub(crate) session: TestSession,
}

impl Sitting {
    pub(crate) fn new(content: TestContent, seed: u64) -> Self {
        let session = TestSession::new(&content, at(0), seed);
        Self { content, session }
    }

    /// Goes to `item`, unless it is the current one, and begins it.
    pub(crate) fn open(mut self, item: &str) -> Self {
        if standing(&self.session, &self.content).as_deref() != Some(item) {
            let to = Move::To(key(item));
            self.session.navigate(&self.content, at(0), to).expect(item);
        }
        self.session.begin(&self.content, at(0)).expect(item);
        self
    }

    /// Opens `item`, and gives it the choice `answer`.
    pub(crate) fn answer(mut self, item: &str, answer: &'static str) -> Self {
        self = self.open(item);
        let given = choice(answer);
        self.session
            .respond(&self.content, at(0), &key(item), given)
            .expect(item);
        self
    }

    pub(crate) fn submit(mut self, item: &str) -> Self {
        self.session
            .submit(&self.content, at(0), &key(item))
            .expect(item);
        self
    }

    pub(crate) fn end(mut self) -> Self {
        self.session
            .end_test(&self.content, at(0))
            .expect("the test ends");
        self
    }

    /// Gives `value` to `outcome` of `item`, or of the test for no item.
    pub(crate) fn score(mut self, item: &str, outcome: &str, value: VariableValue) -> Self {
        self.try_score(&[(item, outcome, value)]).expect(outcome);
        self
    }

    pub(crate) fn try_score(
        &mut self,
        scores: &[(&str, &str, VariableValue)],
    ) -> Result<(), TestInputError> {
        let scores = scores.iter().map(|(item, outcome, value)| ExternalScore {
            key: (!item.is_empty()).then(|| key(item)),
            outcome: name(outcome),
            value: value.clone(),
        });
        self.session
            .score_externally(&self.content, at(0), scores.collect::<Vec<_>>())
    }

    pub(crate) fn restored(&self) -> TestSession {
        TestSession::restore(&self.content, &self.session.save(), Restored::All)
            .expect("it restores")
    }

    /// The value of the test's outcome `outcome`.
    pub(crate) fn outcome(&self, outcome: &str) -> VariableValue {
        self.session
            .outcome(&name(outcome))
            .cloned()
            .expect(outcome)
    }

    /// The outcomes that rest on an awaited score.
    pub(crate) fn unsettled(&self) -> Vec<&str> {
        let resting = self.session.unsettled_outcomes(&self.content);
        resting.into_iter().map(Identifier::as_str).collect()
    }

    /// The test outcomes whose external score is awaited.
    pub(crate) fn awaited(&self) -> Vec<&str> {
        let awaited = self.session.awaiting_external_test_scores(&self.content);
        awaited.into_iter().map(Identifier::as_str).collect()
    }
}

pub(crate) fn name(text: &str) -> Identifier {
    text.parse().expect("an identifier")
}

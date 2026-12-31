//! A model of the attempts of one candidate in one delivery of the planets
//! test, who is granted breaks: what `specs/kernel/attempts`, `breaks`,
//! `candidate-session`, `results`, and `events` say each request does and
//! answers, in the state it finds.
//!
//! The model holds no clock: a time limit that elapses is the subject of
//! `deadlines`.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::support::choice;

/// The items of the planets test, in order.
pub(crate) const ITEMS: [&str; 3] = ["I1", "I2", "I3"];

/// The choice that scores 1 at each of [`ITEMS`].
const CORRECT: [&str; 3] = ["ChoiceB", "ChoiceC", "ChoiceA"];

/// A delivery of the planets test, with the attempts its one candidate made.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Delivery {
    /// Whether the test part is linear rather than nonlinear. Its items are
    /// submitted individually, each once.
    linear: bool,
    open: bool,
    pub(crate) attempts: Vec<Attempt>,
    /// The attempt that the request with each idempotency key applied to.
    keys: BTreeMap<usize, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Attempt {
    state: State,
    version: i64,
    position: usize,
    items: [Item; ITEMS.len()],
    /// The moves made.
    moves: BTreeSet<usize>,
    /// The requests for a break that were answered, each of which starts at
    /// most one, and the break the candidate is on.
    breaks: BTreeSet<usize>,
    on_break: Option<usize>,
    /// The kind of each entry, with the item and the revision it names.
    trail: Vec<Value>,
    events: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    InProgress,
    Suspended,
    Completed,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Item {
    presented: bool,
    /// The revision of its session, once it was presented or left.
    revision: Option<i64>,
    answer: Option<&'static str>,
    /// The saves and submissions recorded.
    saves: BTreeSet<usize>,
    closed: bool,
}

/// A request, with everything its sender states: a repeat is the same value.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Request {
    /// A start with this idempotency key.
    Start(usize),
    Close,
    /// A request to the attempt at this place in the order of their starts.
    To(usize, Action),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Action {
    View,
    Save {
        /// What identifies the save.
        save: usize,
        item: usize,
        revision: i64,
        answer: &'static str,
    },
    Submit {
        /// What identifies the submission.
        save: usize,
        item: usize,
        revision: i64,
    },
    Move {
        /// What identifies the move.
        save: usize,
        from: usize,
        to: Destination,
    },
    /// A request for a break, by what identifies it.
    TakeBreak(usize),
    /// A return from the break identified so.
    ReturnFrom(usize),
    End,
    /// An intervention, with its idempotency key.
    Intervene(Intervention, usize),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Destination {
    Next,
    Previous,
    Item(usize),
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Intervention {
    Suspend,
    Resume,
    GrantTime,
    Terminate,
}

/// What a request is answered with: the attempt a start returns, and the
/// members the body has to hold, or the code of the problem and its members.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Answer {
    pub(crate) refused: bool,
    pub(crate) attempt: Option<usize>,
    pub(crate) body: Value,
}

impl Answer {
    fn accepted(body: Value) -> Self {
        Self {
            refused: false,
            attempt: None,
            body,
        }
    }
}

fn refused(code: &str) -> Answer {
    Answer {
        refused: true,
        attempt: None,
        body: json!({ "code": code }),
    }
}

impl Delivery {
    pub(crate) fn new(linear: bool) -> Self {
        Self {
            linear,
            open: true,
            attempts: Vec::new(),
            keys: BTreeMap::new(),
        }
    }

    /// Applies `request`, and returns its answer. A refused request changes
    /// nothing.
    pub(crate) fn apply(&mut self, request: Request) -> Answer {
        let answer = match request {
            Request::Start(key) => self.start(key),
            Request::Close => {
                self.open = false;
                Ok(Answer::accepted(json!({ "state": "closed" })))
            }
            Request::To(attempt, Action::Intervene(intervention, key)) => {
                self.intervene(attempt, intervention, key)
            }
            Request::To(attempt, action) => self.attempts[attempt].act(action, self.linear),
        };
        answer.unwrap_or_else(|refusal| refusal)
    }

    /// The types of the events published of the delivery itself.
    pub(crate) fn events(&self) -> &[&'static str] {
        let both = &["delivery.created", "delivery.closed"];
        if self.open { &both[..1] } else { both }
    }

    /// Returns the open attempt, or starts one while the delivery is open.
    fn start(&mut self, key: usize) -> Result<Answer, Answer> {
        let open = self
            .attempts
            .iter()
            .position(|attempt| attempt.state != State::Completed);
        let attempt = match self.keys.get(&key).copied().or(open) {
            Some(attempt) => attempt,
            None if self.open => {
                self.attempts.push(Attempt::started());
                self.attempts.len() - 1
            }
            None => return Err(refused("delivery_closed")),
        };
        self.keys.insert(key, attempt);
        Ok(Answer {
            attempt: Some(attempt),
            ..Answer::accepted(json!({ "attempt": self.attempts[attempt].observed() }))
        })
    }

    /// Makes `intervention`, unless `key` made it before.
    fn intervene(
        &mut self,
        attempt: usize,
        intervention: Intervention,
        key: usize,
    ) -> Result<Answer, Answer> {
        let intervened = &mut self.attempts[attempt];
        if let Entry::Vacant(unused) = self.keys.entry(key) {
            intervened.intervene(intervention)?;
            unused.insert(attempt);
        }
        Ok(Answer::accepted(intervened.observed()))
    }
}

impl Attempt {
    fn started() -> Self {
        Self {
            state: State::InProgress,
            version: 0,
            position: 0,
            items: Default::default(),
            moves: BTreeSet::new(),
            breaks: BTreeSet::new(),
            on_break: None,
            trail: Vec::new(),
            events: vec!["attempt.started"],
        }
    }

    /// The candidate's `action`, in a test part that is `linear` or not.
    fn act(&mut self, action: Action, linear: bool) -> Result<Answer, Answer> {
        // A save recorded before is answered with the item as it stands,
        // whatever changed since, and a submission while the candidate may
        // see the item.
        match action {
            Action::Save { save, item, .. } if self.items[item].saves.contains(&save) => {
                return Ok(self.answered(item));
            }
            Action::Submit { save, item, .. }
                if self.state == State::InProgress && self.items[item].saves.contains(&save) =>
            {
                return Ok(self.answered(item));
            }
            _ => {}
        }
        // A break asked for or ended before is answered with the attempt.
        let answered = match action {
            _ if self.completed() => false,
            Action::TakeBreak(save) => {
                if self.on_break.is_some() {
                    self.breaks.insert(save);
                }
                self.breaks.contains(&save)
            }
            Action::ReturnFrom(ended) if self.on_break == Some(ended) => {
                self.change_state(State::InProgress, json!({ "reason": "break" }));
                true
            }
            Action::ReturnFrom(_) => self.on_break.is_some() || self.state == State::InProgress,
            _ => false,
        };
        if answered {
            return Ok(Answer::accepted(self.status()));
        }
        match self.state {
            State::InProgress => {}
            // A client suspended the attempt less than 90 seconds ago, as the
            // model holds no clock.
            State::Suspended
                if self.on_break.is_none() && matches!(action, Action::Save { .. }) => {}
            State::Suspended => return Err(refused("attempt_suspended")),
            State::Completed => return Err(refused("attempt_not_in_progress")),
        }
        match action {
            Action::View => Ok(self.present()),
            Action::Save {
                save,
                item,
                revision,
                answer,
            } => {
                self.change(item, revision, "response_saved")?;
                self.items[item].answer = Some(answer);
                self.items[item].saves.insert(save);
                Ok(self.answered(item))
            }
            Action::Submit {
                save,
                item,
                revision,
            } => {
                self.change(item, revision, "item_submitted")?;
                self.items[item].saves.insert(save);
                self.items[item].closed = true;
                Ok(self.answered(item))
            }
            // A move made before is answered with where the candidate is.
            Action::Move { save, .. } if self.moves.contains(&save) => Ok(self.present()),
            Action::Move { save, from, to } => {
                if from != self.position {
                    return Err(refused("stale_position"));
                }
                let moved = self.go(to, linear)?;
                self.moves.insert(save);
                Ok(moved)
            }
            Action::End => {
                self.complete();
                Ok(Answer::accepted(self.status()))
            }
            Action::TakeBreak(save) => {
                let item = ITEMS[self.position];
                self.change_state(State::Suspended, json!({ "item": item, "reason": "break" }));
                self.breaks.insert(save);
                self.on_break = Some(save);
                Ok(Answer::accepted(self.status()))
            }
            Action::ReturnFrom(_) => unreachable!("a return is answered in any state but these"),
            Action::Intervene(..) => unreachable!("the delivery makes the interventions"),
        }
    }

    /// Counts a change of `item`, based on `revision`, which the trail
    /// records as `kind`.
    fn change(&mut self, item: usize, revision: i64, kind: &str) -> Result<(), Answer> {
        let changed = &mut self.items[item];
        let current = changed.revision.ok_or_else(|| refused("item_not_open"))?;
        if revision != current {
            let mut stale = refused("stale_revision");
            stale.body["current_revision"] = json!(current);
            return Err(stale);
        }
        if changed.closed {
            return Err(refused("item_not_open"));
        }
        changed.revision = Some(current + 1);
        self.trail
            .push(json!({ "kind": kind, "item": ITEMS[item], "revision": current + 1 }));
        Ok(())
    }

    /// Moves the candidate `to` another item. In a linear part they can only
    /// go on, which submits the item they leave, and past the last item ends
    /// the test.
    fn go(&mut self, to: Destination, linear: bool) -> Result<Answer, Answer> {
        let last = ITEMS.len() - 1;
        let target = match to {
            Destination::Next if linear => {
                let left = self.position;
                // An item left without having been presented is closed, and
                // nothing of it is submitted.
                match self.items[left].revision {
                    Some(revision) if !self.items[left].closed => {
                        self.change(left, revision, "item_submitted")?;
                    }
                    Some(_) => {}
                    None => self.items[left].revision = Some(0),
                }
                self.items[left].closed = true;
                (left < last).then_some(left + 1)
            }
            Destination::Next if self.position < last => Some(self.position + 1),
            Destination::Previous if !linear && self.position > 0 => Some(self.position - 1),
            Destination::Item(item) if !linear => Some(item),
            _ => return Err(refused("move_not_available")),
        };
        let Some(target) = target else {
            self.trail.push(json!({ "kind": "navigated" }));
            self.complete();
            return Ok(Answer::accepted(self.status()));
        };
        if target != self.position {
            self.position = target;
            self.version += 1;
        }
        self.trail
            .push(json!({ "kind": "navigated", "item": ITEMS[target] }));
        Ok(self.present())
    }

    /// Shows the candidate the item they are at.
    fn present(&mut self) -> Answer {
        let position = self.position;
        self.items[position].presented = true;
        let revision = *self.items[position].revision.get_or_insert(0);
        self.trail
            .push(json!({ "kind": "item_viewed", "item": ITEMS[position], "revision": revision }));
        self.answered(position)
    }

    fn intervene(&mut self, intervention: Intervention) -> Result<(), Answer> {
        match (intervention, self.state) {
            (_, State::Completed) => return Err(refused("attempt_not_in_progress")),
            (Intervention::Suspend, State::Suspended) if self.on_break.is_none() => {
                return Err(refused("attempt_suspended"));
            }
            // The suspension of an attempt on a break takes it over.
            (Intervention::Suspend, _) => {
                self.change_state(State::Suspended, json!({ "reason": null }));
            }
            (Intervention::Resume, State::InProgress) => {
                return Err(refused("attempt_not_suspended"));
            }
            (Intervention::Resume, State::Suspended) => {
                let reason = self.on_break.map(|_| "break");
                self.change_state(State::InProgress, json!({ "reason": reason }));
            }
            (Intervention::GrantTime, _) => {
                self.version += 1;
                self.trail.push(json!({ "kind": "time_granted" }));
            }
            (Intervention::Terminate, _) => {
                self.trail.push(json!({ "kind": "terminated" }));
                self.complete();
            }
        }
        Ok(())
    }

    /// Suspends or resumes the attempt, which ends a break the candidate is
    /// on, and records it with the members of `entry` in the trail.
    fn change_state(&mut self, state: State, mut entry: Value) {
        let (kind, event) = match state {
            State::Suspended => ("suspended", "attempt.suspended"),
            _ => ("resumed", "attempt.resumed"),
        };
        self.state = state;
        self.on_break = None;
        self.version += 1;
        entry["kind"] = json!(kind);
        self.trail.push(entry);
        self.events.push(event);
    }

    fn complete(&mut self) {
        self.state = State::Completed;
        self.on_break = None;
        self.version += 1;
        for item in &mut self.items {
            // The end closes the session, which is a change of it.
            item.revision = item.revision.map(|revision| revision + 1);
            item.closed = true;
        }
        self.trail.push(json!({ "kind": "attempt_completed" }));
        self.events
            .extend(["attempt.completed", "result.created", "result.finalized"]);
    }

    /// What an answer to the candidate says of the attempt.
    fn status(&self) -> Value {
        json!({
            "state": self.state(),
            "version": self.version,
            "position": self.current(),
            "breaks": (!self.completed())
                .then(|| json!({ "current": self.on_break.map(break_save) })),
        })
    }

    /// What an answer to the candidate says of the attempt and of `item`.
    fn answered(&self, item: usize) -> Answer {
        let mut body = self.status();
        body["item"] = json!(ITEMS[item]);
        body["revision"] = json!(self.items[item].revision);
        body["responses"] = responses(self.items[item].answer);
        Answer::accepted(body)
    }

    /// The attempt as a client observes it.
    pub(crate) fn observed(&self) -> Value {
        let presented = self.items.iter().filter(|item| item.presented);
        let responded = self.items.iter().filter(|item| item.answer.is_some());
        json!({
            "state": self.state(),
            "position": self.current(),
            "suspension_reason": self.on_break.map(|_| "break"),
            "items_presented": presented.count(),
            "items_responded": responded.count(),
        })
    }

    pub(crate) fn completed(&self) -> bool {
        self.state == State::Completed
    }

    /// The trail a client retrieves.
    pub(crate) fn trail(&self) -> &[Value] {
        &self.trail
    }

    /// The types of the events published of the attempt and its result.
    pub(crate) fn events(&self) -> &[&'static str] {
        &self.events
    }

    /// The result of the attempt, completed.
    pub(crate) fn result(&self) -> Value {
        let score = |scored: f64| json!({ "SCORE": { "base": { "float": scored } } });
        let mut total = 0.0;
        let mut items = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            if !item.presented {
                continue;
            }
            let scored = f64::from(u8::from(item.answer == Some(CORRECT[index])));
            total += scored;
            items.push(json!({
                "key": ITEMS[index],
                "responses": responses(item.answer),
                "outcomes": score(scored),
            }));
        }
        json!({
            "status": "final",
            "revision": 1,
            "test_outcomes": score(total),
            "items": items,
        })
    }

    fn state(&self) -> &'static str {
        match self.state {
            State::InProgress => "in_progress",
            State::Suspended => "suspended",
            State::Completed => "completed",
        }
    }

    /// The key of the item the candidate is at, which a completed attempt
    /// has none of.
    fn current(&self) -> Option<&'static str> {
        (!self.completed()).then_some(ITEMS[self.position])
    }

    /// The break a browser that read the attempt last returns from: the one
    /// the candidate is on, or else the last they took.
    pub(crate) fn last_break(&self) -> Option<usize> {
        self.on_break.or_else(|| self.breaks.last().copied())
    }

    /// The revision a browser that read the attempt last states for `item`,
    /// and the item it shows: what a request that is not late carries.
    pub(crate) fn seen(&self, item: usize) -> (i64, usize) {
        (self.items[item].revision.unwrap_or(0), self.position)
    }
}

/// What a request for the break that `number` identifies names it by.
pub(crate) fn break_save(number: usize) -> String {
    format!("break-{number}")
}

fn responses(answer: Option<&str>) -> Value {
    answer.map_or_else(|| json!({ "RESPONSE": { "base": null } }), choice)
}

//! Suspensions and resumptions of one attempt that staff ask for one after the
//! other, in every order in which they can reach the kernel.

use futures_util::future::join_all;
use provatia_kernel_testing::recording::RecordingProxy;
use reqwest::StatusCode;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use crate::interventions::{
    act_with, in_one_room, observed_entry, of_one_room, refuse_as_lost, settle,
};
use crate::support::Published;

/// What becomes of a request to the kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// The kernel has it once the test lets it go on.
    Arrives,
    /// The kernel never has it.
    Lost,
    /// The kernel has it at once, and its answer is lost later.
    AnswerLost,
}

/// A request of staff for a suspension or a resumption: its path below the
/// examination, its body, and what becomes of what the kernel is asked for it.
#[derive(Debug, Clone)]
struct Act {
    path: String,
    body: Value,
    fate: Fate,
}

/// Acts asked for one after the other, which begin once those of `before` are
/// answered, and how the attempt then stands: its state, and with whom it is
/// suspended.
struct Sequence {
    before: Vec<Act>,
    acts: Vec<Act>,
    stands: &'static str,
}

/// Each order in which `count` acts are asked for, `a` before `b` before `c`,
/// and reach the kernel, each as its capital.
fn orders(count: u8) -> Vec<String> {
    let asked: Vec<char> = (0..count).map(|at| char::from(b'a' + at)).collect();
    (0..2 * count).fold(vec![String::new()], |orders, _| {
        let longer = |order: String| {
            let next = asked.iter().copied().find(|act| !order.contains(*act));
            let arriving = order.chars().map(|act| act.to_ascii_uppercase());
            let steps: Vec<char> = arriving
                .filter(|act| !order.contains(*act))
                .chain(next)
                .collect();
            steps.into_iter().map(move |step| format!("{order}{step}"))
        };
        orders.into_iter().flat_map(longer).collect()
    })
}

/// Has staff ask for `acts`, and the kernel have each, in `order`, and returns
/// once each is answered. The kernel is not asked for a resumption that leaves
/// the attempt as it is.
async fn overlap((proxy, published): (&RecordingProxy, &Published), order: &str, acts: &[Act]) {
    let turns: Vec<Semaphore> = acts.iter().map(|_| Semaphore::new(0)).collect();
    let answers: Vec<Semaphore> = acts.iter().map(|_| Semaphore::new(0)).collect();
    let asked = acts.iter().enumerate().map(async |(at, act)| {
        turns[at].acquire().await.expect("its turn").forget();
        act_with(published, &published.session, &act.path, &act.body).await;
        answers[at].add_permits(1);
    });
    let steps = async {
        let mut under_way = vec![None; acts.len()];
        for step in order.chars() {
            let at = usize::from(step.to_ascii_lowercase() as u8 - b'a');
            let fate = acts[at].fate;
            if step.is_lowercase() {
                let (_, kind) = acts[at]
                    .path
                    .rsplit_once('/')
                    .unwrap_or(("", &acts[at].path));
                let path_end = format!("/{kind}");
                let hold = if fate == Fate::AnswerLost {
                    proxy.hold_answer(&path_end)
                } else {
                    proxy.hold_change(&path_end)
                };
                turns[at].add_permits(1);
                tokio::select! {
                    () = hold.arrived() => under_way[at] = Some(hold),
                    answered = answers[at].acquire() => drop(answered),
                }
            } else {
                match under_way[at].take() {
                    Some(hold) if fate == Fate::Arrives => hold.release(),
                    Some(hold) => refuse_as_lost(&hold),
                    None => {}
                }
                answers[at].acquire().await.expect("its answer").forget();
            }
        }
        // Nothing waits for a request that was not sent.
        drop(proxy.hold("/nowhere"));
    };
    tokio::join!(join_all(asked), steps);
}

/// The state of the one attempt, and with whom it is suspended, as the kernel
/// and the assessment platform hold them now.
async fn state(published: &Published) -> String {
    let entry = observed_entry(published, &format!("entries/{}", published.entry())).await;
    let attempt = &entry["attempt"];
    let state = attempt["state"].as_str().expect("its state");
    let extent = attempt["suspended_by"]["extent"].as_str();
    format!("{state} {}", extent.unwrap_or("-"))
}

/// The acts that the sequences are made of, on the one attempt of an
/// examination whose entry is `entry`.
struct Acts {
    entry: String,
}

impl Acts {
    fn of(path: &str, body: Value) -> Act {
        Act {
            path: path.to_owned(),
            body,
            fate: Fate::Arrives,
        }
    }

    fn pause() -> Act {
        Self::of("suspension", json!({}))
    }

    fn resume() -> Act {
        Self::of("resumption", json!({}))
    }

    /// The resumption of everyone but whoever is suspended with fewer.
    fn resume_leaving() -> Act {
        Self::of("resumption", json!({ "leave_narrower": true }))
    }

    fn pause_room() -> Act {
        Self::of("suspension", json!({ "room": "Lab 2" }))
    }

    fn resume_room() -> Act {
        Self::of("resumption", json!({ "room": "Lab 2" }))
    }

    fn pause_alone(&self) -> Act {
        Self::of(&format!("entries/{}/suspension", self.entry), json!({}))
    }

    fn resume_alone(&self) -> Act {
        Self::of(&format!("entries/{}/resumption", self.entry), json!({}))
    }

    fn resume_named(&self) -> Act {
        Self::of("resumption", json!({ "entries": [self.entry] }))
    }
}

/// Walks every order of the sequence that `sequence` makes for an attempt, and
/// returns each after which it stands otherwise, or does once everyone but
/// whoever is suspended with fewer is resumed. Where a request or its answer is
/// lost, the first is not looked at: the queue settles it before the second.
async fn walked(sequence: impl Fn(&Acts) -> Sequence) -> Vec<String> {
    let proxy = RecordingProxy::start().await;
    let published = in_one_room(&proxy, 1).await;
    let of = Acts {
        entry: published.entry().to_string(),
    };
    let Sequence {
        before,
        acts,
        stands,
    } = sequence(&of);
    let ask = async |act: Act| act_with(&published, &published.session, &act.path, &act.body).await;
    let is_any_lost = acts.iter().any(|act| act.fate != Fate::Arrives);
    let mut otherwise = Vec::new();
    for order in orders(u8::try_from(acts.len()).expect("a few acts")) {
        for act in &before {
            ask(act.clone()).await;
        }
        overlap((&proxy, &published), &order, &acts).await;
        let first = state(&published).await;
        if is_any_lost {
            settle(&published).await;
        }
        ask(Acts::resume_leaving()).await;
        let then = state(&published).await;

        // Whoever was told that their suspension failed has none, unless the
        // kernel suspended the attempt for it.
        let holds = match acts[0].fate {
            Fate::Arrives => true,
            Fate::Lost => false,
            Fate::AnswerLost => order.find('a') < order.find('B'),
        };
        let stays = if stands == "suspended examination" || !holds {
            "in_progress -"
        } else {
            stands
        };
        if then != stays || !is_any_lost && first != stands {
            let paths: Vec<&str> = acts.iter().map(|act| act.path.as_str()).collect();
            otherwise.push(format!("{order} of {paths:?}: {first}, then {then}"));
        }
        ask(Acts::resume()).await;
        ask(of.resume_named()).await;
    }
    otherwise
}

/// The attempt stands as the act asked for last says, and stays suspended by
/// itself or with its room as everyone is resumed.
///
/// platform/invigilation#Suspensions and resumptions in every order of arrival
#[tokio::test]
async fn the_last_asked_for_decides_in_whichever_order_the_kernel_has_them() {
    type Made = fn(&Acts) -> Sequence;
    let sequences: [Made; 17] = [
        |_| Sequence {
            before: vec![Acts::pause()],
            acts: vec![Acts::resume(), Acts::resume(), Acts::pause()],
            stands: "suspended examination",
        },
        |_| Sequence {
            before: vec![],
            acts: vec![Acts::pause(), Acts::pause(), Acts::resume()],
            stands: "in_progress -",
        },
        |_| Sequence {
            before: vec![Acts::pause()],
            acts: vec![Acts::resume(), Acts::pause(), Acts::resume()],
            stands: "in_progress -",
        },
        |_| Sequence {
            before: vec![],
            acts: vec![Acts::pause(), Acts::resume(), Acts::pause()],
            stands: "suspended examination",
        },
        |of| Sequence {
            before: vec![],
            acts: vec![of.pause_alone(), Acts::pause(), Acts::resume_leaving()],
            stands: "suspended entry",
        },
        |of| Sequence {
            before: vec![],
            acts: vec![Acts::pause(), of.pause_alone(), Acts::resume_leaving()],
            stands: "suspended entry",
        },
        |_| Sequence {
            before: vec![],
            acts: vec![Acts::pause_room(), Acts::pause(), Acts::resume_leaving()],
            stands: "suspended room",
        },
        |_| Sequence {
            before: vec![],
            acts: vec![Acts::pause_room(), Acts::pause(), Acts::resume_room()],
            stands: "in_progress -",
        },
        |_| Sequence {
            before: vec![],
            acts: vec![Acts::pause_room(), Acts::resume_room(), Acts::pause()],
            stands: "suspended examination",
        },
        |of| Sequence {
            before: vec![],
            acts: vec![of.pause_alone(), of.resume_alone(), Acts::pause()],
            stands: "suspended examination",
        },
        |of| Sequence {
            before: vec![of.pause_alone()],
            acts: vec![of.resume_alone(), of.resume_alone(), Acts::pause()],
            stands: "suspended examination",
        },
        |of| Sequence {
            before: vec![],
            acts: vec![of.pause_alone(), of.resume_alone(), of.pause_alone()],
            stands: "suspended entry",
        },
        |of| Sequence {
            before: vec![],
            acts: vec![of.pause_alone(), Acts::resume_leaving()],
            stands: "suspended entry",
        },
        |of| Sequence {
            before: vec![],
            acts: vec![of.pause_alone(), of.resume_named()],
            stands: "in_progress -",
        },
        |of| Sequence {
            before: vec![],
            acts: vec![Acts::pause(), of.resume_named(), of.pause_alone()],
            stands: "suspended entry",
        },
        |of| Sequence {
            before: vec![of.pause_alone()],
            acts: vec![Acts::pause(), of.resume_named()],
            stands: "in_progress -",
        },
        |of| Sequence {
            before: vec![of.pause_alone()],
            acts: vec![of.resume_named(), Acts::pause()],
            stands: "suspended examination",
        },
    ];
    let otherwise = join_all(sequences.map(|made| Box::pin(walked(made))))
        .await
        .concat();
    assert!(otherwise.is_empty(), "{otherwise:#?}");
}

/// platform/invigilation#Attempt suspended by itself by a request that is lost
#[tokio::test]
async fn a_suspension_by_itself_that_was_lost_or_made_is_settled_as_the_kernel_holds_it() {
    let fates = [
        (Fate::Lost, Fate::Arrives),
        (Fate::AnswerLost, Fate::Arrives),
        (Fate::Arrives, Fate::Lost),
        (Fate::Arrives, Fate::AnswerLost),
    ];
    let walks = fates.map(|(alone, wide)| {
        Box::pin(walked(move |of| {
            let mut acts = vec![of.pause_alone(), Acts::pause(), Acts::resume_leaving()];
            (acts[0].fate, acts[1].fate) = (alone, wide);
            Sequence {
                before: vec![],
                acts,
                stands: "suspended entry",
            }
        }))
    });
    let otherwise = join_all(walks).await.concat();
    assert!(otherwise.is_empty(), "{otherwise:#?}");
}

/// The kernel starts each attempt as the examination is suspended, so the
/// assessment platform suspends it. Everyone is resumed before that is
/// answered, and the attempt is then suspended by staff.
///
/// platform/invigilation#Attempt suspended by staff after the suspension it started in
#[tokio::test]
async fn what_staff_ask_for_last_holds_over_the_suspension_that_a_start_brought() {
    let proxy = RecordingProxy::start().await;
    let published = of_one_room(&proxy, 6).await;
    for (place, (entry, _)) in published.codes.iter().enumerate() {
        let alone = format!("entries/{entry}/suspension");
        let (path, body, extent) = match place % 3 {
            0 => (alone.as_str(), json!({}), "entry"),
            1 => ("suspension", json!({ "room": "Lab 2" }), "room"),
            _ => ("suspension", json!({}), "examination"),
        };
        let token = published.enter(*entry).await;
        published.admit(*entry).await.json_with(StatusCode::OK);
        let start = proxy.hold("/attempts");

        let (started, ()) = tokio::join!(published.start(&token), async {
            start.arrived().await;
            published.act("suspension").await;
            let by_the_platform = if place < 3 {
                proxy.hold_answer("/suspension")
            } else {
                proxy.hold_change("/suspension")
            };
            start.release();
            by_the_platform.arrived().await;
            published.act("resumption").await;
            act_with(&published, &published.session, path, &body).await;
            by_the_platform.release();
        });

        assert_eq!(started.status(), StatusCode::OK, "{}", started.text());
        let observed = observed_entry(&published, &format!("entries/{entry}")).await;
        let attempt = &observed["attempt"];
        assert_eq!(
            (&attempt["state"], &attempt["suspended_by"]["extent"]),
            (&json!("suspended"), &json!(extent)),
            "{place}"
        );
        published.act("resumption").await;
    }
}

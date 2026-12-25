// Generated from docs/kernel-api/openapi.json by scripts/generate-types.ts. Do not edit.

export interface paths {
    readonly "/v1/assets": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create an asset
         * @description Stores the body as an asset at a path of a root, in the media type the request declares, with which it is served.
         */
        readonly post: operations["create_asset"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/assets/{grant}/{root}/{path}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Load an asset of a delivery
         * @description Serves an asset of a delivery's content to a candidate's browser, without credentials. The URL comes from the candidate view of an item; it is valid for the validity window it was issued in and the next, and the response may be cached until then. Every response permits any origin to read it. A `Range` of one byte range is served as RFC 9110 section 14 states, so that media can be seeked; a `Range` of several ranges, of another unit, or sent with `If-Range` is answered with the whole asset.
         */
        readonly get: operations["get_asset"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve an attempt
         * @description The attempt as it stands: its state, the candidate's position, the time left in each active timed unit, how many of its items have been presented and responded to, and the PNP document it was started with.
         */
        readonly get: operations["get_attempt"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/break": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take a break
         * @description Suspends the attempt in progress for a break, where its PNP document grants the candidate breaks: its time stops, and it refuses every request of the candidate but reading its state and returning. The break ends when the candidate returns, when a client resumes or suspends the attempt, or when the breaks of the attempt add up to the delivery's `break_seconds`. It carries an identifier: a request sent again with it, and one sent during a break, start no other and are answered with the attempt as it stands.
         */
        readonly post: operations["take_break"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/candidate-session-tokens": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Issue a candidate session token
         * @description Issues a new candidate session token for an attempt, open or completed. Tokens issued earlier stay valid until they expire, unless the request asks to revoke them, which the transaction that issues the new token does. A request may send no body.
         */
        readonly post: operations["issue_candidate_session_token"];
        /**
         * Revoke the candidate session tokens of an attempt
         * @description Revokes every candidate session token of an attempt, open or completed, and changes nothing else of it: a request made with one of them after the answer is refused as unauthenticated. A request of the candidate already waiting returns when its wait ends. Revoking the tokens of an attempt that has none succeeds.
         */
        readonly delete: operations["revoke_candidate_session_tokens"];
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End the attempt
         * @description Ends the test: every item session closes, outcome processing runs, and the attempt is completed, which it stays.
         */
        readonly post: operations["end_attempt"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/files/{file}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Download a candidate file
         * @description A file uploaded in the attempt, as a download in the media type its upload declared.
         */
        readonly get: operations["get_candidate_file"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/item": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve the current item
         * @description The item the candidate is at, as the candidate sees it, while the attempt is in progress. Retrieving an item presents it: its session begins the first time.
         */
        readonly get: operations["get_current_item"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/items/{item_key}/comment": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Save a comment
         * @description Saves the candidate's comment on a presented item, in place of any saved before, where the item's session control allows comments. The comment states the revision of the item session it is based on, and carries an identifier, as a save does.
         */
        readonly post: operations["save_comment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/items/{item_key}/files": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Upload a file
         * @description Records the body, a file in the media type the request declares, as the response to an upload or drawing interaction, or a recording of type `audio` of the recording interaction `urn:provatia:interaction:recording`, of a presented item that is not closed, as a save records responses: the upload states the revision of the item session it is based on and carries an identifier. The file is kept under the attempt, and the response names it by its identifier.
         */
        readonly post: operations["upload_file"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/items/{item_key}/plays": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Play media
         * @description Counts a play of the media of a media interaction of a presented item that is not closed, which in a nonlinear part need not be the current item: the interaction's response is the number of plays, and a play beyond its `max-plays` is refused. The play states the revision of the item session it is based on, and carries an identifier, as a save does.
         */
        readonly post: operations["play_media"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/items/{item_key}/responses": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Save responses
         * @description Records responses to a presented item that is not closed, which in a nonlinear part need not be the current item. The save states the revision of the item session it is based on, and carries an identifier: a save sent again with the identifier is acknowledged without being applied again, whatever changed the item since and whichever revision it states.
         */
        readonly post: operations["save_responses"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/items/{item_key}/submission": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Submit an item
         * @description Ends the candidate's attempt at a presented item that is not closed, in a test part whose items are submitted individually, directly or through an end-attempt interaction: response processing computes the item's outcomes, and the test's outcome processing runs. The submission states the revision of the item session it is based on, and is refused when the item's session control forbids it. One sent again with its identifier is not made again, and is refused once the attempt is suspended or completed. The answer carries the feedback the candidate may see after it.
         */
        readonly post: operations["submit_item"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/moves": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Move to another item
         * @description Moves the candidate to the next or previous item, or to an item it names, or out of the current test part, as the test's navigation allows. In a linear test part with individual submission, a move to the next item first submits the item left. The move states the item the candidate was at, and is refused when that is no longer the current position. It carries an identifier: a move sent again with the identifier is answered with the item the candidate is at by then, without moving them again. The answer is the item moved to, presented, or, for a move out of the last test part, the attempt, completed.
         */
        readonly post: operations["move_candidate"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/result": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve an attempt's result
         * @description The result of a completed attempt, as of its current revision: the test's outcomes and, for each item presented, its outcomes, the candidate's responses and comment, its template values, the number of attempts, and the duration; and the PNP document the attempt was started with.
         */
        readonly get: operations["get_result"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/result/items/{item_key}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve an item of a result in a role's view
         * @description An item the completed attempt presented, as the version the candidate was delivered, in the QTI view the query names, which is not the candidate's: the rubric blocks of that view, and the item's declarations, processing, and feedback; with the candidate's responses, the values template processing drew for the attempt, the item's outcomes, and those awaiting an external score.
         */
        readonly get: operations["get_result_item"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/result/revisions/{revision}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a revision of an attempt's result
         * @description The result of a completed attempt as of one of its revisions, from the first, written at completion, to the current one, which the result gives. A revision never changes.
         */
        readonly get: operations["get_result_revision"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/result/scores": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Supply external scores
         * @description Takes the scores a person or another program gave outcomes that items of the result, or its test where a score names no item, declare externally scored, `human` or `externalMachine`, with who gave them, all or none; NULL settles an outcome of the test with no value. The test's outcomes are processed again, and the result gains one revision, `external_score`, or `external_score_corrected` when one of the outcomes had a score supplied before; the revision that supplies the last missing score makes the result final.
         */
        readonly post: operations["supply_external_scores"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/resumption": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Resume an attempt
         * @description Resumes the suspended attempt, which ends a break of its candidate: its time runs again from where it stopped, and the candidate continues at the same item, or awaits the stage of an adaptive section it awaited, or continues at the stage that arrived meanwhile.
         */
        readonly post: operations["resume_attempt"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/return": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Return from a break
         * @description Ends the break the request names, whichever of the attempt's candidate session tokens started it: the attempt's time runs again from where it stopped, and the candidate continues at the same item, or awaits the stage of an adaptive section it awaited, or continues at the stage that arrived meanwhile. A request that names a break that has ended changes nothing.
         */
        readonly post: operations["return_from_break"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/review": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Review the completed attempt
         * @description What the candidate may see of the completed attempt: the test feedback with access `atEnd` the test's outcomes make visible, and the items the review policy that holds for the attempt, as it is now, its own or else its delivery's, and each item's session control allow. Under `responses`, an item whose effective `allow-review` is true is shown with the candidate's responses; under `responses_and_solutions`, also its correct responses and outcomes where `show-solution` is true, and its feedback where `show-feedback` is true or the item is adaptive.
         */
        readonly get: operations["get_attempt_review"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/review-policy": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        /**
         * Give a completed attempt its own review policy
         * @description Gives the completed attempt a review policy of its own, which holds for its review in the place of its delivery's, whatever the delivery's becomes. The same request repeated changes nothing more.
         */
        readonly put: operations["set_attempt_review_policy"];
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/state": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Follow the attempt's state
         * @description The attempt's state and the candidate's position. With `seen` and `wait`, the request returns at once if the state has changed since the version seen, and otherwise stays open until the state or the position changes or the wait elapses. An open request holds no database connection.
         */
        readonly get: operations["get_attempt_state"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/suspension": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Suspend an attempt
         * @description Suspends the attempt in progress: its time stops, and it refuses every request of the candidate but reading its state until it is resumed. The suspension of an attempt on its candidate's break ends the break, and the candidate waits for a client to resume the attempt. A request may send no body, or give the reason of the suspension.
         */
        readonly post: operations["suspend_attempt"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/termination": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Terminate an attempt
         * @description Completes the open attempt, in progress or suspended, with the responses recorded so far: every item session closes, outcome processing runs, and the result is created.
         */
        readonly post: operations["terminate_attempt"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/time": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Grant time
         * @description Adds time to the maximum time of one timed unit of the open attempt, in progress or suspended, on top of any granted before. A unit that has ended, that the candidate has left for good, or that the attempt does not present is granted none. A grant after which the unit's time would end past the end of the year 9999, counted from now with the time left in a unit the candidate is in and with the whole maximum time of one the candidate is not in, is refused.
         */
        readonly post: operations["grant_time"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/attempts/{attempt}/trail": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve an attempt's activity trail
         * @description Every action in the attempt, in the order it occurred, with the kernel's time, a page at a time.
         */
        readonly get: operations["get_attempt_trail"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/candidate-session": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve the candidate session
         * @description The attempt the candidate session token is for, as the candidate follows it, and the attempt's PNP document with the supports it activates, offers, and prohibits.
         */
        readonly get: operations["get_candidate_session"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/content": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List content objects
         * @description The tenant's items, tests, sections, and stimuli, in the order asked for, a page at a time, limited to those every filter given matches.
         */
        readonly get: operations["list_content"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/content/{content}/references": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List what refers to a content object
         * @description The content objects whose latest versions refer to a version of the content object, oldest first, a page at a time: the tests that pin it, also through a section document or an item, the sections that hold a reference to an item or a section, and the items that present a stimulus.
         */
        readonly get: operations["list_content_references"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/credential": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Read the API credential of the request
         * @description The API credential the request carries, whatever its scopes: its identifier, tenant, scopes, and expiry time, without its secret, so that a client learns what it may do before it acts.
         */
        readonly get: operations["get_request_credential"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/deliveries": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List deliveries
         * @description The tenant's deliveries, oldest first, a page at a time, limited to those the filters given match.
         */
        readonly get: operations["list_deliveries"];
        readonly put?: never;
        /**
         * Create a delivery
         * @description Makes a test version available to candidates. The delivery is open, and takes the title of the test version and the review policy `none` unless the request gives others. With `end_waits_for_answers`, a candidate's end waits until every question is answered; with `answers_final_when_chosen`, the first option chosen in a question of one choice is the final answer; with `time_warning_minutes`, its candidates are warned that many minutes before the end of a time limit, 5 unless it states another; with `exposure_limit_percent`, each attempt draws first the items that fewer than that share of its attempts drew; and with `break_seconds`, the breaks a candidate takes may take that long together. With `part_schedule`, no attempt enters a test part before it opens, each part closes for an attempt at its time, later by the attempt's additional time and the time it was suspended or granted in the part, and no attempt starts once the last has closed. With `safe_exam_browser`, each candidate request of its open attempts carries the hashes of its keys, and one that does not is refused and suspends the attempt. With `ends_at`, the kernel closes it at that time and completes every attempt of it then open. For a test with adaptive sections, the request gives the credentials of each CAT engine they reference, and each section is created on its engine, its item pool verified, before the delivery is. A schedule that does not name each test part of the test once, in its order, is refused.
         */
        readonly post: operations["create_delivery"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/deliveries/{delivery}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a delivery
         * @description The delivery, with its title, pinned test version, state, review policy, and end, the item versions its rescorings put in the place of those the test version pins, the progress of its rescoring while one runs, and the references of the CAT engines its adaptive sections are created on, never their credentials.
         */
        readonly get: operations["get_delivery"];
        readonly put?: never;
        readonly post?: never;
        /**
         * Delete a delivery
         * @description Deletes the delivery, whose attempts must all be completed, with every attempt, response, candidate file, activity trail, and result of it. The delivery and its attempts are no longer retrievable once the request is accepted, which the event `delivery.deleted` records; their data is removed in the background, in a time that grows with the number of attempts and files, and the event `delivery.removed` about the delivery records when it is.
         */
        readonly delete: operations["delete_delivery"];
        readonly options?: never;
        readonly head?: never;
        /**
         * Update a delivery
         * @description Changes the delivery's title, its review policy, its end, the schedule of its test parts, its keys of Safe Exam Browser, or several of them, as a JSON merge patch gives them: a member the body omits keeps its value, and `ends_at` as `null` removes the end. Nothing else of a delivery changes, its test version included. The end and the keys of a closed delivery, one whose end has passed included, do not change, and the schedule changes only until an attempt of the delivery starts, under the checks of its creation. The change is made on the delivery as the client read it: `If-Match` names the `ETag` of its `GET` or of its last change.
         */
        readonly patch: operations["update_delivery"];
        readonly trace?: never;
    };
    readonly "/v1/deliveries/{delivery}/attempts": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List the attempts of a delivery
         * @description The delivery's attempts, oldest first, a page at a time, limited to those the filters given match, each as it stands, without the PNP document it was started with.
         */
        readonly get: operations["list_attempts"];
        readonly put?: never;
        /**
         * Start an attempt
         * @description Starts an attempt of the open delivery for a candidate, and issues a candidate session token for it. The environment identifier and the context values, with the test's QTI identifier and the candidate's identifier, are the context every item session of the attempt reads, and the PNP document applies to the attempt alone. When the candidate already has an open attempt in the delivery, whether the delivery is open or closed, that attempt is returned instead, with a new token, and the request's environment identifier, context values, PNP document, additional seconds, and `preview` are ignored: the attempt stays as it was started.
         */
        readonly post: operations["start_attempt"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/deliveries/{delivery}/close": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Close a delivery
         * @description Closes the delivery: it starts no new attempt, while the attempts open in it run to completion. Closing a closed delivery changes nothing.
         */
        readonly post: operations["close_delivery"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/deliveries/{delivery}/rescoring": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Rescore a delivery
         * @description Replaces the version of one of the delivery's items with another version of it, which the kernel accepts when its response variables have the identifiers, cardinalities, and base types of the version the delivery delivers, and its externally scored outcomes the identifiers, cardinalities, base types, and `external-scored` values of that version's, which binds a portable custom interaction to each response that version binds one to, and which refers only to stimuli the delivery's test version pins. In the background, the recorded responses to the item in every completed attempt are re-evaluated against the replacement and outcome processing runs again; each attempt whose outcomes change gains a result revision, `rescored`, and one whose stored state cannot be re-evaluated is skipped. The delivery lists the replacement, and reports the rescoring's progress until it ends, which the event `delivery.rescored` records.
         */
        readonly post: operations["rescore_delivery"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/deliveries/{delivery}/results": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List the results of a delivery
         * @description The results of the delivery's completed attempts, oldest first, a page at a time, each as of its current revision, limited to those the filters given match. A page ends before its `limit` once its results take 8 MiB, with a `next_cursor` as any page that others follow. The results of preview attempts are left out.
         */
        readonly get: operations["list_results"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/erasures": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Erase a candidate
         * @description Erases every attempt of the candidate within the tenant, open or completed, with its responses, candidate files, activity trail, and result. The attempts are no longer retrievable once the request is accepted, and their candidate session tokens no longer valid, which the event `candidate.erased` records; their data is removed in the background, in a time that grows with their number and their files, and the event `candidate.removed` records when it is, after which the kernel holds nothing derived from the candidate's identifier or from the attempts' PNP documents, the idempotency keys of their starts included. Both events name the erasure by the identifier the answer gives. Events about the attempts stay.
         */
        readonly post: operations["erase_candidate"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/events": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Read the event log
         * @description The tenant's events after a position, in the order they were recorded, none omitted. An event is kept for 90 days. With `wait`, a read that finds no later event stays open until one is recorded or the wait elapses.
         */
        readonly get: operations["list_events"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/exports": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Export content as a package
         * @description Writes a test version, with the sections, items, and stimuli it pins, or a set of item versions, as a QTI 3 content package: each document byte for byte as stored at its path, with the parts and assets of its root, and those of an item or a section placed in the test's root under the directory it is placed in, or the first when the test holds what its root stored in several. A reference of a test or a section names the document where the package holds it. A file of a root an import created is declared by the resource that declared it in the package, with its metadata, unless it is a document's version the import did not store; when every document is a version one import stored, the package's identifier and metadata name the export. The QTI metadata of an item's resource gains what the item's document states and the package it was imported with did not. The topic of an item is a classification of the purpose `discipline` in the LOM metadata of its resource.
         */
        readonly post: operations["export_content"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/files/{file}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Download a candidate file
         * @description A file a candidate of the tenant uploaded, as a download in the media type its upload declared.
         */
        readonly get: operations["get_file"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/items": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create an item
         * @description Creates an item from its QTI document, as its first version, at a path of a root.
         */
        readonly post: operations["create_item"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/items/{item}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve an item
         * @description The item as of its latest version.
         */
        readonly get: operations["get_item"];
        readonly put?: never;
        readonly post?: never;
        /**
         * Delete an item
         * @description Deletes the item and every version of it, permanently, unless a delivery or a test version references one.
         */
        readonly delete: operations["delete_item"];
        readonly options?: never;
        readonly head?: never;
        /**
         * Update an item
         * @description Changes the item's topic as a JSON merge patch gives it, and creates no version. The change is made on the item as the client read it: `If-Match` names the `ETag` of its `GET` or of its last change.
         */
        readonly patch: operations["update_item"];
        readonly trace?: never;
    };
    readonly "/v1/items/{item}/versions": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create an item version
         * @description Stores a QTI document of the item as its next version, at a path of a root: the item's path, or a path that holds nothing. The document declares the item's QTI identifier.
         */
        readonly post: operations["create_item_version"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/items/{item}/versions/{version}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve an item version
         * @description The version's QTI document, byte for byte as it was submitted, through the API or in a package, its inclusions and template location as written.
         */
        readonly get: operations["get_item_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/items/{item}/versions/{version}/description": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Describe an item version
         * @description What the version declares and uses, read without executing it: its outcome variables with their declared ranges, the interactions it uses, the features of the QTI 3 Conformance Certification Guide it uses, and its uses of elements whose behaviour QTI leaves to a vendor.
         */
        readonly get: operations["describe_item_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/openapi.json": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve this description
         * @description The OpenAPI 3.1 description of the API, which needs no credential.
         */
        readonly get: operations["get_openapi_description"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/packages": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Import a content package
         * @description Creates a root holding the package's tests, sections, items, and stimuli, each as the package holds it, its parts, and its assets at their paths in the package. A document becomes a new version of the content object of its kind with its QTI identifier, or a new content object when the tenant has none. An item without a topic is given the first entry of the first classification of the purpose `discipline` in the LOM metadata of its resource. Everything is stored, or nothing is.
         */
        readonly post: operations["import_package"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/roots": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create a root
         * @description Creates a root, in which documents and assets are then created at paths: an empty one, or one that holds versions of items and sections stored in other roots, each at the path the response gives. A reference to that path resolves to that version, whatever versions the item or the section gains, and its own references resolve in the root that stored it. A request may send no body.
         */
        readonly post: operations["create_root"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/roots/{root}/file": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve the file at a path of a root
         * @description Returns the document, part, or asset at the path: a document's latest version in the root, or the version of an item or a section placed at the path, as stored, or a part's or an asset's bytes, in the media type its extension gives a part.
         */
        readonly get: operations["get_root_file"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/sections": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create a section
         * @description Creates a section from its QTI document, as its first version, at a path of a root.
         */
        readonly post: operations["create_section"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/sections/{section}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a section
         * @description The section as of its latest version.
         */
        readonly get: operations["get_section"];
        readonly put?: never;
        readonly post?: never;
        /**
         * Delete a section
         * @description Deletes the section and every version of it, permanently, unless a delivery or a test version references one.
         */
        readonly delete: operations["delete_section"];
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/sections/{section}/versions": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create a section version
         * @description Stores a QTI document of the section as its next version, at a path of a root: the section's path, or a path that holds nothing. The document declares the section's QTI identifier.
         */
        readonly post: operations["create_section_version"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/sections/{section}/versions/{version}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a section version
         * @description The version's QTI document, byte for byte as it was submitted, through the API or in a package, its inclusions and template location as written.
         */
        readonly get: operations["get_section_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/sections/{section}/versions/{version}/description": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Describe a section version
         * @description What the version declares and uses, read without executing it: the interactions of the items its references name, by path within its root, its adaptive sections with the CAT engine each references, those of the section documents its references name included, the features of the QTI 3 Conformance Certification Guide it uses, and its uses of elements whose behaviour QTI leaves to a vendor.
         */
        readonly get: operations["describe_section_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/stimuli": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create a stimulus
         * @description Creates a stimulus from its QTI document, as its first version, at a path of a root.
         */
        readonly post: operations["create_stimulus"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/stimuli/{stimulus}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a stimulus
         * @description The stimulus as of its latest version.
         */
        readonly get: operations["get_stimulus"];
        readonly put?: never;
        readonly post?: never;
        /**
         * Delete a stimulus
         * @description Deletes the stimulus and every version of it, permanently, unless a delivery or a test version references one.
         */
        readonly delete: operations["delete_stimulus"];
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/stimuli/{stimulus}/versions": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create a stimulus version
         * @description Stores a QTI document of the stimulus as its next version, at a path of a root: the stimulus's path, or a path that holds nothing. The document declares the stimulus's QTI identifier.
         */
        readonly post: operations["create_stimulus_version"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/stimuli/{stimulus}/versions/{version}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a stimulus version
         * @description The version's QTI document, byte for byte as it was submitted, through the API or in a package, its inclusions and template location as written.
         */
        readonly get: operations["get_stimulus_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/stimuli/{stimulus}/versions/{version}/description": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Describe a stimulus version
         * @description What the version declares and uses, read without executing it: its identifier and title, and the features of the QTI 3 Conformance Certification Guide it uses.
         */
        readonly get: operations["describe_stimulus_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List tenants
         * @description Every tenant of the installation, oldest first, a page at a time.
         */
        readonly get: operations["list_tenants"];
        readonly put?: never;
        /**
         * Create a tenant
         * @description Creates a tenant whose data the database named in the request holds, and records it in the tenant directory.
         */
        readonly post: operations["create_tenant"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants/{tenant}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a tenant
         * @description The tenant, with its name and the database that holds its data.
         */
        readonly get: operations["get_tenant"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants/{tenant}/credentials": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List a tenant's API credentials
         * @description The tenant's API credentials, revoked and expired ones included, oldest first, a page at a time, without their secrets.
         */
        readonly get: operations["list_credentials"];
        readonly put?: never;
        /**
         * Issue an API credential
         * @description Issues the tenant an API credential with the scopes given, which authenticates until it is revoked or reaches its expiry time. Only this response holds its secret. The credential is committed before the idempotency key, so a request answered with `internal_error` may have issued a credential whose secret no response held, which the tenant's list of credentials shows.
         */
        readonly post: operations["issue_credential"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants/{tenant}/credentials/{credential}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve an API credential
         * @description The API credential, with its scopes, expiry time, and revocation, without its secret.
         */
        readonly get: operations["get_credential"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants/{tenant}/credentials/{credential}/revocation": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Revoke an API credential
         * @description Revokes the API credential, which authenticates no request from then on. A credential already revoked keeps the time of its first revocation.
         */
        readonly post: operations["revoke_credential"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants/{tenant}/reinstatement": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Reinstate a tenant
         * @description Ends the tenant's suspension: its API credentials and candidate session tokens are accepted again.
         */
        readonly post: operations["reinstate_tenant"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants/{tenant}/suspension": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Suspend a tenant
         * @description Suspends the tenant: within 5 seconds every kernel instance refuses every request made with its API credentials or candidate session tokens. Its data is kept.
         */
        readonly post: operations["suspend_tenant"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tenants/{tenant}/usage": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Read the use of a tenant
         * @description How many attempts of the tenant started in a month, and how many bytes the tenant stores now, by which an operator bills it. It names no candidate, content, or delivery.
         */
        readonly get: operations["get_tenant_usage"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tests": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create a test
         * @description Creates a test from its QTI document, as its first version, at a path of a root. The version pins the version that the path each of its references names within the root holds: the section documents of its section references, at any depth, the items of its item references and of those of its section documents, and the stimuli of those items.
         */
        readonly post: operations["create_test"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tests/{test}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a test
         * @description The test as of its latest version, or of the one the request names, with what that version pins.
         */
        readonly get: operations["get_test"];
        readonly put?: never;
        readonly post?: never;
        /**
         * Delete a test
         * @description Deletes the test and every version of it, permanently, unless a delivery references one.
         */
        readonly delete: operations["delete_test"];
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tests/{test}/versions": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Create a test version
         * @description Stores a QTI document of the test as its next version, at a path of a root: the test's path, or a path that holds nothing. The document declares the test's QTI identifier, and the version pins what its references resolve to, as a test's first version does.
         */
        readonly post: operations["create_test_version"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tests/{test}/versions/{version}": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Retrieve a test version
         * @description The version's QTI document, byte for byte as it was submitted, through the API or in a package, its inclusions and template location as written.
         */
        readonly get: operations["get_test_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/tests/{test}/versions/{version}/description": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Describe a test version
         * @description What the version declares and uses, read without executing it: its outcome variables with their declared ranges, the interactions of the items it pins, its adaptive sections with the CAT engine each references, those of the section documents it pins included, the features of the QTI 3 Conformance Certification Guide it uses, and its uses of elements whose behaviour QTI leaves to a vendor.
         */
        readonly get: operations["describe_test_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/v1/topics": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * List the topics of items
         * @description Each topic that at least one item has, in the order in which they were first given, a page at a time.
         */
        readonly get: operations["list_topics"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /** @description A section whose items a CAT engine chooses. */
        readonly AdaptiveSectionDescription: {
            /**
             * @description The `href` of its `qti-adaptive-engine-ref`, which names the CAT
             *     engine, as written.
             */
            readonly engine: string;
            /** @description The `identifier` of its `qti-assessment-section`. */
            readonly identifier: string;
        };
        /**
         * @description An API credential of a tenant, without its secret, which is shown only
         *     when it is issued.
         */
        readonly ApiCredential: {
            /**
             * Format: date-time
             * @description When it was issued.
             */
            readonly created_at: string;
            /**
             * Format: date-time
             * @description When it stops authenticating, if it was issued with an expiry time.
             */
            readonly expires_at?: string | null;
            /** @description The credential's identifier, which events name as their actor. */
            readonly id: components["schemas"]["CredentialId"];
            /**
             * Format: date-time
             * @description When it was revoked, if it was.
             */
            readonly revoked_at?: string | null;
            /** @description What the credential allows. */
            readonly scopes: readonly components["schemas"]["Scope"][];
        };
        /** @description An asset, at a path in a root. */
        readonly Asset: {
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /** @description The asset's identifier. */
            readonly id: components["schemas"]["AssetId"];
            /** @description Its media type. */
            readonly media_type: string;
            /** @description Its path within the root. */
            readonly path: string;
            /** @description The root it is in. */
            readonly root: components["schemas"]["RootId"];
            /**
             * Format: int64
             * @description Its size in bytes.
             */
            readonly size: number;
        };
        /** @description The identifier of an asset. */
        readonly AssetId: string;
        /** @description An attempt, as it stands. */
        readonly Attempt: components["schemas"]["AttemptSummary"] & {
            /** @description The PNP document of the attempt's start, unchanged. */
            readonly pnp_document?: string;
        };
        /** @description The identifier of an attempt. */
        readonly AttemptId: string;
        /** @description The result of an attempt, as of one of its revisions. */
        readonly AttemptResult: {
            readonly attempt: components["schemas"]["AttemptId"];
            /**
             * @description The test's outcomes declared externally scored that await their
             *     score, in the order declared.
             */
            readonly awaiting_scores: readonly string[];
            /** @description The candidate's identifier. */
            readonly candidate: string;
            readonly change?: components["schemas"]["RevisionChange"] | null;
            /**
             * Format: date-time
             * @description When the attempt completed.
             */
            readonly created_at: string;
            readonly delivery: components["schemas"]["DeliveryId"];
            readonly id: components["schemas"]["ResultId"];
            /**
             * @description The items presented, in the order the test presents them. Only a list
             *     asked for without items leaves them out.
             */
            readonly items?: readonly components["schemas"]["ItemResult"][];
            /**
             * @description Whether the test's outcome processing would have taken more work than
             *     one run may, and stopped, so that `test_outcomes` is not what the
             *     outcomes of the items give.
             */
            readonly outcome_processing_stopped: boolean;
            /** @description The PNP document of the attempt the result is of. */
            readonly pnp_document?: string;
            /** @description Whether its attempt is a preview. */
            readonly preview: boolean;
            /** @description Why the revision was made. */
            readonly reason: components["schemas"]["RevisionReason"];
            /**
             * Format: date-time
             * @description When the revision was made.
             */
            readonly revised_at: string;
            /**
             * Format: int32
             * @description The number of the revision, counted from 1.
             */
            readonly revision: number;
            /**
             * @description The QTI identifiers of the adaptive sections a CAT engine failure
             *     cut short, in the order cut: the engine failed for the whole retry
             *     period, and the section ended with the items it had presented.
             */
            readonly sections_cut_short: readonly string[];
            /**
             * @description Whether it awaited a score from outside the kernel as of the
             *     revision.
             */
            readonly status: components["schemas"]["ResultStatus"];
            /**
             * @description The test's outcome variables, by identifier, each in the JSON binding
             *     of QTI values.
             */
            readonly test_outcomes: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * @description The test's outcomes whose value rests on a score still awaited, of an
             *     item or of the test, in the order declared: those of
             *     `awaiting_scores`, and each that a rule of outcome processing reads
             *     from such a score, or sets where one decides whether it does. An item
             *     whose processing stopped awaits its scores, and where outcome
             *     processing stopped, every outcome does.
             */
            readonly unsettled_outcomes: readonly string[];
        };
        /** @description What the candidate may see of a completed attempt. */
        readonly AttemptReview: components["schemas"]["AttemptStatus"] & {
            /**
             * Format: int64
             * @description How many seconds after this response the asset URLs of the review
             *     remain valid, as in the item view.
             */
            readonly asset_urls_valid_seconds: number;
            /**
             * @description The cards of the catalogs of `test_feedback` that the attempt's PNP
             *     document selects, as the item view selects them, each naming its
             *     feedback; absent for an attempt without a PNP document.
             */
            readonly catalog_cards?: readonly components["schemas"]["CatalogCard"][];
            /**
             * @description The items presented in the attempt that the review policy and each
             *     item's session control let the candidate review, in the order of
             *     their numbers: none under the review policy `none`.
             */
            readonly items: readonly components["schemas"]["ReviewedItem"][];
            /**
             * @description The numbers of the questions of the items the candidate could have
             *     opened and did not, and could review had they: none under the review
             *     policy `none`. An item that a pre-condition or a branch rule passed
             *     over has no number, and the review says nothing of it.
             */
            readonly not_presented: readonly number[];
            /**
             * @description The numbers of the questions of the items whose effective
             *     `allow-review` is false, which the review leaves out whether the
             *     attempt presented them or not: none under the review policy `none`.
             */
            readonly not_reviewable: readonly number[];
            /**
             * @description The review policy that holds for the attempt, which decides what
             *     `items` holds: the one a client gave the attempt, or else its
             *     delivery's.
             */
            readonly review_policy: components["schemas"]["ReviewPolicy"];
            /**
             * @description The test feedback with access `atEnd` that the test's outcomes make
             *     visible, of the test and then of each test part, each as QTI XML
             *     with path-absolute asset URLs.
             */
            readonly test_feedback: readonly string[];
        };
        /** @description A review policy a client gives one completed attempt. */
        readonly AttemptReviewPolicy: {
            /**
             * @description The review policy, which holds for the attempt in the place of its
             *     delivery's.
             */
            readonly review_policy: components["schemas"]["ReviewPolicy"];
        };
        /**
         * @description Where an attempt stands.
         * @enum {string}
         */
        readonly AttemptState: "in_progress" | "suspended" | "completed";
        /**
         * @description The attempt as the candidate follows it, which every JSON response to
         *     the candidate carries.
         */
        readonly AttemptStatus: {
            readonly attempt: components["schemas"]["AttemptId"];
            /**
             * @description Whether the attempt awaits the next stage of an adaptive section from
             *     its CAT engine, suspended or not: the next item is not yet available,
             *     and the attempt has no position until the stage arrives, which
             *     changes the version.
             */
            readonly awaiting_stage: boolean;
            /**
             * @description The scheduled test part whose opening the attempt awaits, suspended
             *     or not: the attempt has no position until the part opens, which
             *     changes the version.
             */
            readonly awaiting_test_part?: components["schemas"]["AwaitedTestPart"];
            /**
             * @description The breaks the candidate may take, where the attempt's PNP document
             *     grants them any, while the attempt is open.
             */
            readonly breaks?: components["schemas"]["CandidateBreaks"];
            /**
             * @description The key of the item the candidate is at, as the item view gives it,
             *     while the attempt is in progress.
             */
            readonly position?: string;
            /** @description Why the position last changed, the end of the attempt included. */
            readonly position_change: components["schemas"]["PositionChange"];
            /**
             * @description The time left in each active timed unit the candidate sees: the
             *     test, the current test part, the sections holding the current item,
             *     outermost first, and its item reference, in that order, where a
             *     maximum time applies. A section whose `visible` is false is left out,
             *     though its time limits apply.
             */
            readonly remaining_times: readonly components["schemas"]["RemainingTime"][];
            /**
             * Format: double
             * @description The seconds left, to the millisecond, before the delivery's end, by
             *     the kernel's clock, which no suspension stops, while the attempt is
             *     open and its delivery states an end.
             */
            readonly seconds_until_delivery_end?: number;
            /**
             * Format: double
             * @description The seconds left, to the millisecond, before that part opens, by the
             *     kernel's clock.
             */
            readonly seconds_until_opening?: number;
            readonly state: components["schemas"]["AttemptState"];
            /**
             * @description The scheduled test parts that closed before the attempt started,
             *     which it never enters, and for which no time is added.
             */
            readonly test_parts_closed_before_start?: readonly components["schemas"]["NamedTestPart"][];
            /**
             * Format: int32
             * @description The minutes before the end of a time limit at which the delivery has
             *     the candidate warned.
             */
            readonly time_warning_minutes: number;
            /**
             * Format: int32
             * @description The version of the attempt's state, which increases with every change
             *     that ends a wait: a change of its state, of the candidate's position,
             *     the arrival of an adaptive stage included, the end of a timed unit,
             *     or a change of a time limit other than by the passage of time, as when
             *     time is granted; a later request states it as `seen`.
             */
            readonly version: number;
        };
        /**
         * @description An attempt as it stands, as a list shows it: without its PNP document,
         *     of up to 64 KiB, which a monitor of an examination needs no more than
         *     the clients of the API do.
         */
        readonly AttemptSummary: {
            /** @description The break its candidate is on, while it is suspended for one. */
            readonly break?: components["schemas"]["CurrentBreak"];
            /** @description The candidate's identifier, as the client gave it. */
            readonly candidate: string;
            /**
             * Format: date-time
             * @description When it was started.
             */
            readonly created_at: string;
            /** @description The delivery it belongs to. */
            readonly delivery: components["schemas"]["DeliveryId"];
            readonly id: components["schemas"]["AttemptId"];
            /**
             * Format: int32
             * @description How many of its items have been presented to the candidate.
             */
            readonly items_presented: number;
            /**
             * Format: int32
             * @description How many of its items hold a response the candidate gave.
             */
            readonly items_responded: number;
            /**
             * @description The key of the item the candidate is at, as the item view gives it,
             *     while the attempt is open.
             */
            readonly position?: string;
            /**
             * @description Whether the client started it as a preview, which marks its result
             *     and its events; for the candidate it is like any other.
             */
            readonly preview: boolean;
            /**
             * @description The time left in each active timed unit, in the order and with the
             *     titles the candidate is told them, a section whose `visible` is false
             *     included, since time is granted to any unit.
             */
            readonly remaining_times: readonly components["schemas"]["RemainingTime"][];
            readonly state: components["schemas"]["AttemptState"];
            /**
             * @description Why it is suspended, while it is and where its suspension gave a
             *     reason.
             */
            readonly suspension_reason?: components["schemas"]["SuspensionReason"];
        };
        /** @description The moves available at the candidate's position. */
        readonly AvailableMoves: {
            /**
             * @description The keys of the items that hold a response the candidate gave, among
             *     them and the current one: a response that still holds its default is
             *     one once the candidate has saved it.
             */
            readonly answered: readonly string[];
            /**
             * @description The labels of the choices the candidate chose, in the order the item
             *     presents its choices, of each of the `answered` items whose only
             *     interaction is a choice interaction of the class
             *     `qti-labels-decimal`, `qti-labels-lower-alpha`, or
             *     `qti-labels-upper-alpha`, by key: each label as the item shows it,
             *     without its suffix.
             */
            readonly chosen_labels: {
                readonly [key: string]: readonly string[];
            };
            /**
             * @description The keys of the items, among `items`, that ask for an answer, hold
             *     none, and are closed, so that they take none any more and the end
             *     does not wait for them. Empty where the delivery's end waits for no
             *     answer.
             */
            readonly closed_unanswered: readonly string[];
            /** @description Whether the candidate may end the test. */
            readonly end_test: boolean;
            /**
             * @description Whether a test part follows the current one, to which the candidate
             *     may move. A minimum time may hold that move back for now: its refusal
             *     gives the seconds, since the time passes without another view.
             */
            readonly end_test_part: boolean;
            /**
             * @description The number of the first question of `items`, counted as the item's
             *     `number`, which the rest follow. An item is one question, but for
             *     those `questions` and `titles` name. Absent where `items` holds none.
             */
            readonly first_number?: number;
            /**
             * @description The keys of the items the candidate may move to directly, in the order
             *     of their numbers.
             */
            readonly items: readonly string[];
            /** @description Whether the candidate may move to the next item. */
            readonly next: boolean;
            /**
             * @description Whether a move to the next item ends the test once it is available:
             *     in a test part navigated in linear mode, where no item follows the
             *     current one, nor an adaptive section that may present another.
             *     Elsewhere a branch rule or the pre-conditions of the items ahead may
             *     end it all the same.
             */
            readonly next_ends_test: boolean;
            /**
             * @description Whether the move to the next item waits until the candidate has
             *     answered the current one: where it submits an item whose session
             *     control does not allow skipping, or has its responses validated
             *     against a constraint that no response breaks, and where it ends the
             *     test part and the delivery's end waits for every answer.
             */
            readonly next_needs_response: boolean;
            /**
             * @description Whether a move to the next item submits the current item, as it
             *     does in a test part navigated in linear mode with individual
             *     submission.
             */
            readonly next_submits: boolean;
            /** @description Whether the candidate may move to the previous item. */
            readonly previous: boolean;
            /**
             * @description The questions of each of `items` that stands for several, as its
             *     `data-questions` states, by key. Absent where none does.
             */
            readonly questions?: {
                readonly [key: string]: components["schemas"]["ItemQuestions"];
            };
            /**
             * @description The title of each of `items`, and of the current one, that stands for
             *     no question and so has no number, as its `data-questions` states, by
             *     key. Absent where none does.
             */
            readonly titles?: {
                readonly [key: string]: string;
            };
            /**
             * @description The keys of the items, among `items`, that hold no interaction, such
             *     as a page of instructions: they ask the candidate for no answer.
             */
            readonly without_interaction: readonly string[];
        };
        /** @description The scheduled test part whose opening an attempt awaits. */
        readonly AwaitedTestPart: components["schemas"]["NamedTestPart"] & {
            /**
             * Format: date-time
             * @description When it opens.
             */
            readonly opens_at: string;
        };
        /** @enum {string} */
        readonly BaseType: "boolean" | "directedPair" | "duration" | "file" | "float" | "identifier" | "integer" | "pair" | "point" | "string" | "uri";
        /** @description The breaks of a candidate who is granted them. */
        readonly CandidateBreaks: {
            /**
             * @description While the candidate is on a break, the `save` of the request that
             *     started it, by which the return from it names it.
             */
            readonly current?: string;
            /**
             * Format: double
             * @description The seconds left, to the millisecond, of the time the breaks of the
             *     attempt may take together, where the delivery limits it.
             */
            readonly seconds_left?: number;
        };
        /**
         * @description What a candidate session token authorises: its attempt, as the
         *     candidate follows it.
         */
        readonly CandidateSession: components["schemas"]["AttemptStatus"] & {
            /**
             * @description The attempt's PNP document, whose element of each support gives the
             *     support's parameters.
             */
            readonly pnp_document?: string;
            /** @description The supports the PNP document names in its support sets. */
            readonly supports: components["schemas"]["Supports"];
        };
        /**
         * @description A candidate session token: the secret with which a candidate takes part
         *     in one attempt, shown only once.
         */
        readonly CandidateSessionToken: {
            /** @description The token, which the candidate's requests carry as a bearer token. */
            readonly token: string;
        };
        /**
         * @description The document of an item view or a review that holds a catalog card: the
         *     item, or the one at `index`, counted from 0, in the `stimuli`,
         *     `rubric_blocks`, or `test_feedback` beside the card.
         */
        readonly CardDocument: {
            /** @enum {string} */
            readonly kind: "item";
        } | {
            readonly index: number;
            /** @enum {string} */
            readonly kind: "stimulus";
        } | {
            readonly index: number;
            /** @enum {string} */
            readonly kind: "rubric_block";
        } | {
            readonly index: number;
            /** @enum {string} */
            readonly kind: "test_feedback";
        };
        /** @enum {string} */
        readonly Cardinality: "multiple" | "ordered" | "record" | "single";
        /** @description The CAT engine credentials a client gives for one engine. */
        readonly CatEngineCredentials: {
            /**
             * @description The OAuth 2.0 client identifier the engine registered the kernel
             *     with, of 1 to 255 characters.
             */
            readonly client_id: string;
            /** @description The client's secret, of 1 to 1024 characters. */
            readonly client_secret: string;
            /**
             * @description The engine reference: the `href` of the `qti-adaptive-engine-ref`
             *     that names the engine, of 1 to 2048 characters.
             */
            readonly engine: string;
            /**
             * Format: uri
             * @description The `http` or `https` URL of the token endpoint that grants the
             *     client access tokens, of at most 2048 characters.
             */
            readonly token_endpoint: string;
        };
        /**
         * @description A catalog card that an attempt's PNP document selects in a document of
         *     an item view or of a review.
         */
        readonly CatalogCard: {
            /**
             * @description The card, as the XML of its `qti-card`, whose asset references are
             *     replaced as the document's are.
             */
            readonly card: string;
            /**
             * @description The `id` of the catalog that holds the card, by which the document's
             *     content refers to the catalog in `data-catalog-idref`.
             */
            readonly catalog: string;
            /**
             * @description The document of the item view or review whose content refers to the
             *     catalog.
             */
            readonly document: components["schemas"]["CardDocument"];
        };
        /**
         * @description The reasons a client suspends an attempt for.
         * @enum {string}
         */
        readonly ClientSuspensionReason: "safe_exam_browser_required";
        /**
         * @description The stable, machine-readable condition of a problem. Each code has one
         *     status, and the codes are ordered by status.
         * @enum {string}
         */
        readonly Code: "malformed_request" | "unauthenticated" | "missing_scope" | "tenant_suspended" | "grant_expired" | "safe_exam_browser_required" | "breaks_not_granted" | "not_found" | "method_not_allowed" | "tenant_deleting" | "path_in_use" | "qti_identifier_in_use" | "content_in_use" | "delivery_closed" | "delivery_in_use" | "attempt_started" | "attempt_not_in_progress" | "attempt_suspended" | "attempt_not_suspended" | "breaks_used_up" | "timed_unit_ended" | "stale_revision" | "stale_position" | "stale_version" | "item_not_open" | "answer_final" | "move_not_available" | "minimum_time_not_elapsed" | "items_unanswered" | "simultaneous_submission" | "comment_not_allowed" | "attempt_not_completed" | "awaiting_stage" | "awaiting_opening" | "position_expired" | "precondition_failed" | "body_too_large" | "unsupported_media_type" | "invalid_request" | "invalid_content" | "content_not_deliverable" | "cat_engine_refused" | "item_pool_mismatch" | "invalid_response" | "idempotency_key_reused" | "precondition_required" | "internal_error" | "cat_engine_failed" | "temporarily_unavailable";
        /** @description What a content version declares and uses, read without executing it. */
        readonly ContentDescription: {
            /**
             * @description The sections whose items a CAT engine chooses, in document order,
             *     those of the section documents a test version pins or a section
             *     document's references name included; empty for an item or a
             *     stimulus.
             */
            readonly adaptive_sections: readonly components["schemas"]["AdaptiveSectionDescription"][];
            /**
             * @description Its context variables, in order of first declaration: for a test,
             *     its own and then those of the items its version pins, and for a
             *     section document, those of the items its references name. A variable
             *     declared with another cardinality or base type elsewhere is listed
             *     with each.
             */
            readonly context_variables: readonly components["schemas"]["ContextVariableDescription"][];
            /**
             * @description The features of the QTI 3 Conformance Certification Guide its
             *     document uses, those of the documents it refers to left to theirs.
             */
            readonly features: readonly components["schemas"]["Feature"][];
            /**
             * @description Each kind of interaction it uses, in order of first use: the name of
             *     its element, such as `qti-choice-interaction`, followed for a
             *     portable custom interaction by a colon and its
             *     `custom-interaction-type-identifier`. Those of a test are those of
             *     the items its version pins, and those of a section document those of
             *     the items its references name.
             */
            readonly interactions: readonly string[];
            /**
             * @description The QTI identifier of each item a test version pins, those of the
             *     section documents it pins included, in order, each once; empty for
             *     another kind of content.
             */
            readonly items: readonly string[];
            /** @description The kind of content. */
            readonly kind: components["schemas"]["ContentKind"];
            /**
             * @description Each processing rule of its document that never gives its variable a
             *     value, since its expression gives none the variable can hold, in
             *     document order; empty for a section document or a stimulus.
             */
            readonly misfit_rules: readonly components["schemas"]["MisfitRuleDescription"][];
            /** @description Its outcome variables, in the order declared. */
            readonly outcomes: readonly components["schemas"]["OutcomeDescription"][];
            /** @description The version's path within the root. */
            readonly path: string;
            /** @description The QTI identifier the version declares. */
            readonly qti_identifier: string;
            /**
             * @description How many questions the item of each item reference stands for, none
             *     or several, as its `data-questions` states, by the reference's
             *     identifier, those of the section documents included. An item it leaves
             *     out is one question.
             */
            readonly questions?: {
                readonly [key: string]: number;
            };
            /** @description The root that holds the version. */
            readonly root: components["schemas"]["RootId"];
            /**
             * @description The test parts and sections of a test, with their time limits;
             *     absent for another kind of content.
             */
            readonly structure?: components["schemas"]["TestStructureDescription"];
            /** @description The title the version declares. */
            readonly title: string;
            /**
             * @description Each use in its document of an element whose behaviour QTI leaves to
             *     a vendor, in document order.
             */
            readonly vendor_extensions: readonly components["schemas"]["VendorExtensionDescription"][];
        };
        /**
         * @description The kind of a content object.
         * @enum {string}
         */
        readonly ContentKind: "item" | "test" | "section" | "stimulus";
        /** @description One content object in a list. */
        readonly ContentSummary: {
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /** @description The identifier, with the prefix of its kind. */
            readonly id: string;
            /**
             * @description Each kind of interaction its latest version holds, in order of first
             *     use; present for an item. A kind is the name of its element, such as
             *     `qti-choice-interaction`, followed for a portable custom interaction
             *     by a colon and its `custom-interaction-type-identifier`, such as
             *     `qti-portable-custom-interaction:urn:example:graph`.
             */
            readonly interactions?: readonly string[];
            /** @description The kind of content. */
            readonly kind: components["schemas"]["ContentKind"];
            /**
             * Format: double
             * @description The maximum its latest version declares for its outcome variable
             *     `SCORE`; present for an item that declares one.
             */
            readonly maximum_score?: number;
            /** @description The QTI identifier of its latest version. */
            readonly qti_identifier: string;
            /** @description The title of its latest version. */
            readonly title: string;
            /** @description The topic of an item that has one. */
            readonly topic?: string;
            /**
             * Format: int32
             * @description The number of its latest version: its versions are numbered from 1
             *     to it.
             */
            readonly version: number;
        };
        /** @description A context variable as declared. */
        readonly ContextVariableDescription: {
            /** @description The type of its values; absent for a record. */
            readonly base_type?: components["schemas"]["BaseType"];
            /** @description How many values it holds. */
            readonly cardinality: components["schemas"]["Cardinality"];
            /** @description The `identifier` of its `qti-context-declaration`. */
            readonly identifier: string;
        };
        /** @description A request to create a delivery. */
        readonly CreateDelivery: {
            /**
             * @description Whether the first option a candidate chooses in a question of one
             *     choice is their final answer; `false` when omitted.
             */
            readonly answers_final_when_chosen?: boolean;
            /**
             * Format: int32
             * @description How many seconds the breaks of one attempt may take together, from 0,
             *     which allows none, to 86,400; limited by the attempt's end alone when
             *     omitted. Only a candidate whose PNP document grants breaks takes any.
             */
            readonly break_seconds?: number;
            /**
             * @description The credentials of each CAT engine the test's adaptive sections
             *     reference, at most 16, one for each engine; required for a test
             *     with adaptive sections.
             */
            readonly cat_engine_credentials?: readonly components["schemas"]["CatEngineCredentials"][];
            /**
             * @description Whether a candidate's end of the test, or of a test part, waits until
             *     every question that asks for an answer is answered; `false` when
             *     omitted.
             */
            readonly end_waits_for_answers?: boolean;
            /**
             * Format: date-time
             * @description When the kernel closes the delivery and completes every attempt of
             *     it then open, an RFC 3339 time in the future; no end when omitted.
             */
            readonly ends_at?: string;
            /**
             * Format: int32
             * @description The share of its attempts, in per cent from 1 to 99, that may draw
             *     an item while enough others remain; no limit when omitted.
             */
            readonly exposure_limit_percent?: number;
            /**
             * @description When each test part of the test opens and closes, in the test's
             *     order; no schedule when omitted.
             */
            readonly part_schedule?: readonly components["schemas"]["ScheduledPart"][];
            /**
             * @description What a candidate may see of a completed attempt; `none` when
             *     omitted.
             */
            readonly review_policy?: components["schemas"]["ReviewPolicy"];
            /**
             * @description The keys of Safe Exam Browser that each candidate request of its
             *     open attempts carries the hashes of; taken in any browser when
             *     omitted.
             */
            readonly safe_exam_browser?: components["schemas"]["SafeExamBrowser"];
            /** @description The test to deliver. */
            readonly test: components["schemas"]["TestId"];
            /**
             * Format: int32
             * @description The version of the test to deliver.
             */
            readonly test_version: number;
            /**
             * Format: int32
             * @description The minutes before the end of a time limit at which its candidates
             *     are warned, from 1 to 60; 5 when omitted.
             */
            readonly time_warning_minutes?: number;
            /**
             * @description The delivery's title, of 1 to 255 characters; the title of the test
             *     version when omitted.
             */
            readonly title?: string;
        };
        /**
         * @description A request to create a root; a request without a body creates an empty
         *     one.
         */
        readonly CreateRoot: {
            /** @description The items to place in the root; none when omitted. */
            readonly items?: readonly components["schemas"]["ItemToPlace"][];
            /** @description The sections to place in the root; none when omitted. */
            readonly sections?: readonly components["schemas"]["SectionToPlace"][];
        };
        /** @description A request to create a tenant. */
        readonly CreateTenant: {
            /** @description The configured database to hold the tenant's data, such as `main`. */
            readonly database: string;
            /** @description The tenant's name, of 1 to 255 characters. */
            readonly name: string;
        };
        /** @description The identifier of an API credential. */
        readonly CredentialId: string;
        /** @description The break a candidate is on. */
        readonly CurrentBreak: {
            /**
             * Format: double
             * @description The seconds left, to the millisecond, before the kernel ends it, where
             *     the delivery limits breaks.
             */
            readonly seconds_left?: number;
            /**
             * Format: date-time
             * @description When it started.
             */
            readonly started_at: string;
        };
        /** @description A delivery. */
        readonly Delivery: {
            /**
             * @description The item version each rescoring accepted for it put in place, in the
             *     order they were accepted, those replaced again since included, so
             *     that a client whose request was not answered finds whether the kernel
             *     accepted it.
             */
            readonly accepted_rescorings: readonly components["schemas"]["ItemVersion"][];
            /**
             * @description Whether the first option a candidate chooses in a question of one
             *     choice is their final answer.
             */
            readonly answers_final_when_chosen: boolean;
            /**
             * Format: int32
             * @description How many seconds the breaks of one attempt may take together, if they
             *     have a limit of their own.
             */
            readonly break_seconds?: number;
            /**
             * @description The references of the CAT engines its adaptive sections are created
             *     on, in order, each the `href` of a `qti-adaptive-engine-ref`; the
             *     credentials given for them are never returned.
             */
            readonly cat_engines: readonly string[];
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /**
             * @description Whether a candidate's end of the test, or of a test part, waits until
             *     every question of the part that asks for an answer and is open is
             *     answered.
             */
            readonly end_waits_for_answers: boolean;
            /**
             * Format: date-time
             * @description When the kernel closes it and completes every attempt of it then
             *     open, by its own clock, if it has an end.
             */
            readonly ends_at?: string;
            /**
             * Format: int32
             * @description The share of its attempts, in per cent, that may draw an item while
             *     enough others remain, if it has an exposure limit.
             */
            readonly exposure_limit_percent?: number;
            /** @description The delivery's identifier. */
            readonly id: components["schemas"]["DeliveryId"];
            /**
             * @description When each test part of its test opens and closes, in the test's
             *     order, if its parts have a schedule.
             */
            readonly part_schedule?: readonly components["schemas"]["ScheduledPart"][];
            /**
             * @description The item versions its rescorings put in the place of those its test
             *     version pins, the latest of each item, in order of item: an attempt
             *     started now is presented them, and every completed attempt is
             *     scored with them once its rescoring ends.
             */
            readonly replacements: readonly components["schemas"]["ItemVersion"][];
            /** @description The progress of its rescoring while one runs. */
            readonly rescoring?: components["schemas"]["RescoringProgress"];
            /** @description What a candidate may see of a completed attempt. */
            readonly review_policy: components["schemas"]["ReviewPolicy"];
            /**
             * @description The keys of Safe Exam Browser that each candidate request of its open
             *     attempts carries the hashes of, if its attempts are taken in the
             *     browser.
             */
            readonly safe_exam_browser?: components["schemas"]["SafeExamBrowser"];
            /** @description Whether it starts new attempts. */
            readonly state: components["schemas"]["DeliveryState"];
            /** @description The test it delivers. */
            readonly test: components["schemas"]["TestId"];
            /**
             * Format: int32
             * @description The version of the test it delivers, with the content that version
             *     pins.
             */
            readonly test_version: number;
            /**
             * Format: int32
             * @description The minutes before the end of a time limit at which its candidates
             *     are warned.
             */
            readonly time_warning_minutes: number;
            /**
             * @description Its title: the one a client gave it, or else the title of its test
             *     version.
             */
            readonly title: string;
        };
        /** @description The identifier of a delivery. */
        readonly DeliveryId: string;
        /**
         * @description Whether a delivery starts new attempts.
         * @enum {string}
         */
        readonly DeliveryState: "open" | "closed";
        /**
         * @description Where a candidate moves.
         * @enum {string}
         */
        readonly Direction: "next" | "previous" | "item" | "end_test_part";
        /** @description A request to erase a candidate. */
        readonly EraseCandidate: {
            /**
             * @description The candidate's identifier, as the client gave it when it started
             *     the candidate's attempts.
             */
            readonly candidate: string;
        };
        /** @description An accepted erasure. */
        readonly Erasure: {
            /**
             * @description The identifier the events `candidate.erased` and `candidate.removed`
             *     name the erasure by.
             */
            readonly id: components["schemas"]["ErasureId"];
        };
        /** @description The identifier of an erasure. */
        readonly ErasureId: string;
        /** @description An event of the log. */
        readonly Event: {
            /** @description Who caused it. */
            readonly actor: components["schemas"]["EventActor"];
            /**
             * Format: date-time
             * @description When it was recorded.
             */
            readonly occurred_at: string;
            /** @description The event's position in the log, after which a later read starts. */
            readonly position: string;
            /** @description Whether it concerns a preview attempt: the attempt, or its result. */
            readonly preview: boolean;
            /** @description The resource it concerns. */
            readonly resource: components["schemas"]["EventResource"];
            /** @description The resource's state after the change. */
            readonly state: Record<string, unknown>;
            /** @description What it records. */
            readonly type: components["schemas"]["EventType"];
        };
        /** @description The kind of actor that caused an event. */
        readonly EventActor: {
            /** @description The credential. */
            readonly credential: components["schemas"]["CredentialId"];
            /** @enum {string} */
            readonly kind: "credential";
        } | {
            /** @enum {string} */
            readonly kind: "candidate";
        } | {
            /** @enum {string} */
            readonly kind: "kernel";
        };
        /**
         * @description A read of the log: the events after the position given, and the
         *     position to read after next.
         */
        readonly EventPage: {
            /** @description The events, in the order they were recorded. */
            readonly data: readonly components["schemas"]["Event"][];
            /**
             * @description The position to read after next, that of the last event the read
             *     examined: the last returned when the read returns its `limit`, and
             *     otherwise the last visible event, whether or not its type was asked
             *     for.
             */
            readonly position: string;
        };
        /** @description The resource an event concerns. */
        readonly EventResource: {
            /** @description Its identifier, which a candidate's has not. */
            readonly id?: string;
            /** @description Its type. */
            readonly type: components["schemas"]["ResourceType"];
        };
        /**
         * @description What an event records.
         * @enum {string}
         */
        readonly EventType: "content.versioned" | "content.deleted" | "delivery.created" | "delivery.updated" | "delivery.closed" | "delivery.rescored" | "delivery.deleted" | "delivery.removed" | "attempt.started" | "attempt.suspended" | "attempt.resumed" | "attempt.completed" | "candidate.erased" | "candidate.removed" | "result.created" | "result.revised" | "result.finalized";
        /** @description What to export: a test version, or a set of item versions. */
        readonly ExportContent: {
            /** @description The identifier of a test. */
            readonly test: string;
            /** @description The number of the test version. */
            readonly test_version: number;
        } | {
            readonly items: readonly components["schemas"]["ExportedItem"][];
        };
        /** @description An item version to export. */
        readonly ExportedItem: {
            /** @description The item. */
            readonly item: components["schemas"]["ItemId"];
            /**
             * Format: int32
             * @description The number of its version.
             */
            readonly version: number;
        };
        /** @enum {string} */
        readonly ExternalScored: "human" | "externalMachine";
        /** @enum {string} */
        readonly Feature: "T-1" | "T-2" | "T-3" | "T-4" | "T-5" | "T-6" | "T-7" | "T-8" | "T-9" | "T-10" | "T-11" | "T-12" | "T-13" | "S-0" | "S-1" | "S-2" | "S-3" | "S-4" | "S-5" | "S-6" | "S-7" | "S-8" | "S-9" | "I-0" | "I-1" | "I-2" | "I-3" | "I-4" | "I-5" | "I-6" | "I-7" | "I-8" | "I-9a" | "I-9b" | "I-10" | "I-11" | "I-12" | "I-13" | "I-14" | "I-15" | "I-16" | "I-17" | "I-18" | "I-19" | "I-20" | "Q-1" | "Q-2" | "Q-3" | "Q-4" | "Q-5" | "Q-6" | "Q-7" | "Q-8" | "Q-9" | "Q-10" | "Q-11" | "Q-12" | "Q-13" | "Q-14" | "Q-15" | "Q-16" | "Q-17" | "Q-18" | "Q-19" | "Q-20" | "Q-21" | "Q-31" | "A-1" | "A-2a" | "A-2b" | "A-3a" | "A-3b" | "A-4a" | "A-4b" | "A-5" | "A-6" | "A-7" | "A-8" | "A-9" | "A-10a" | "A-10b" | "A-11" | "A-12" | "A-13a" | "A-13b" | "A-15" | "A-16" | "A-17" | "A-18" | "A-19" | "A-20" | "A-21" | "A-22" | "A-23" | "A-24" | "A-25" | "A-26" | "A-27" | "A-28" | "A-29" | "A-30a" | "A-30b" | "A-31" | "A-32" | "A-33" | "A-34" | "A-36" | "A-37" | "A-38" | "A-39" | "A-40a" | "A-40b" | "A-40c" | "A-40d" | "A-40e" | "A-40f" | "A-41" | "A-42a" | "A-42b" | "A-43" | "A-44" | "A-45" | "A-46" | "A-47";
        /** @description The identifier of a candidate file. */
        readonly FileId: string;
        /** @description Time granted to one timed unit of an attempt. */
        readonly GrantTime: {
            /**
             * Format: int32
             * @description The seconds added to the unit's maximum time, from 1 to 86,400.
             */
            readonly seconds: number;
            /**
             * @description The QTI identifier of the timed unit: the test, a test part, a
             *     section, or an item reference with a maximum time.
             */
            readonly unit: string;
        };
        /**
         * @description What an import placed in its root, each content object as of the version
         *     the import stored.
         */
        readonly Import: {
            /** @description The assets, by path. */
            readonly assets: readonly components["schemas"]["Asset"][];
            /** @description The items, by path. */
            readonly items: readonly components["schemas"]["Item"][];
            /** @description The root that holds the package's content. */
            readonly root: components["schemas"]["RootId"];
            /** @description The sections, by path. */
            readonly sections: readonly components["schemas"]["Section"][];
            /** @description The stimuli, by path. */
            readonly stimuli: readonly components["schemas"]["Stimulus"][];
            /** @description The tests, by path, each with what its version pins. */
            readonly tests: readonly components["schemas"]["Test"][];
        };
        /**
         * @description One invalid field of a request, one diagnostic of submitted content, or
         *     one response an item refuses.
         */
        readonly Invalid: {
            /** @description The column of the place, counted from 1 in characters. */
            readonly column?: number;
            /** @description What is wrong with it. */
            readonly detail: string;
            /** @description The parameter's name, or a JSON pointer to the member. */
            readonly field: string;
            /** @description The line of the place, counted from 1. */
            readonly line?: number;
        } | {
            /** @description The column of the place, counted from 1 in characters. */
            readonly column?: number;
            /** @description What is wrong with it. */
            readonly detail: string;
            /** @description The file's path in the package or the root. */
            readonly file: string;
            /** @description The line of the place, counted from 1. */
            readonly line?: number;
        } | {
            /** @description The column, counted from 1 in characters. */
            readonly column: number;
            /** @description The constraint the document violates there. */
            readonly detail: string;
            /** @description The line, counted from 1. */
            readonly line: number;
        } | {
            /**
             * @description The constraint its interaction declares that the response
             *     breaks; absent when the response is no value its interaction
             *     gives, such as a choice it does not offer.
             */
            readonly constraint?: components["schemas"]["ResponseConstraint"];
            /** @description What is wrong with it. */
            readonly detail: string;
            /**
             * @description A JSON pointer to the response among the item's `responses`, as
             *     a save sends them and the item view returns them:
             *     `/responses/` and the response identifier.
             */
            readonly pointer: string;
        };
        /**
         * @description A request to issue a candidate session token; a request without a body
         *     issues one and revokes none.
         */
        readonly IssueCandidateSessionToken: {
            /**
             * @description Whether the candidate session tokens issued earlier for the attempt
             *     are revoked, in the transaction that issues the new one, so that the
             *     new one is the only one the kernel accepts; `false` when omitted.
             * @default false
             */
            readonly revoke_earlier: boolean;
        };
        /** @description A request to issue an API credential. */
        readonly IssueCredential: {
            /**
             * Format: date-time
             * @description When the credential stops authenticating, an RFC 3339 time that has
             *     not passed; it authenticates until revoked when omitted.
             */
            readonly expires_at?: string;
            /** @description What the credential allows: one or more scopes, each named once. */
            readonly scopes: readonly components["schemas"]["Scope"][];
        };
        /** @description An API credential as the request that issued it is answered. */
        readonly IssuedCredential: components["schemas"]["ApiCredential"] & {
            /**
             * @description The secret a client authenticates with, present only in the response
             *     of the request that issued the credential: a repeat of the request
             *     with its idempotency key is answered without it.
             */
            readonly secret?: string;
        };
        /** @description An item, as of its latest version. */
        readonly Item: {
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /** @description Its identifier. */
            readonly id: components["schemas"]["ItemId"];
            /** @description The path of its latest version within the root. */
            readonly path: string;
            /** @description The QTI identifier of its latest version. */
            readonly qti_identifier: string;
            /** @description The root of its latest version. */
            readonly root: components["schemas"]["RootId"];
            /** @description The title of its latest version. */
            readonly title: string;
            /** @description Its topic, where it has one, which belongs to none of its versions. */
            readonly topic?: string;
            /**
             * Format: int32
             * @description The number of its latest version, counted from 1.
             */
            readonly version: number;
        };
        /** @description The identifier of an item. */
        readonly ItemId: string;
        /**
         * @description A processing of an item.
         * @enum {string}
         */
        readonly ItemProcessing: "template" | "response";
        /** @description The questions an item that states several stands for. */
        readonly ItemQuestions: {
            /**
             * @description How many of them are answered: none until the item is, and then as
             *     many as the values its interactions hold, the plays of a recording
             *     left out, and no more than `count`.
             */
            readonly answered: number;
            /** @description How many there are. */
            readonly count: number;
        };
        /** @description What a result records of one item presented. */
        readonly ItemResult: {
            /** @description The comment the candidate attached to the item, or null for none. */
            readonly comment?: string | null;
            /**
             * Format: int32
             * @description The number of the item version the attempt was delivered, whose
             *     markup the candidate was shown.
             */
            readonly delivered_version: number;
            /**
             * Format: double
             * @description The time the candidate spent on the item, in seconds.
             */
            readonly duration: number;
            readonly item: components["schemas"]["ItemId"];
            /**
             * @description The item's key, as the candidate API names it: the identifier of its
             *     item reference, followed, in a section that selects with
             *     replacement, by the number of its instance in brackets, as `I1[2]`.
             */
            readonly key: string;
            /**
             * @description The last rescoring of the item, where it left the item out; absent
             *     otherwise.
             */
            readonly left_out?: components["schemas"]["LeftOut"];
            /**
             * Format: int64
             * @description The number of attempts the candidate made at the item, QTI's
             *     `numAttempts`.
             */
            readonly num_attempts: number;
            /**
             * @description The item's outcome variables, by identifier, each in the JSON
             *     binding of QTI values.
             */
            readonly outcomes: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * @description The candidate's responses, by response identifier, each in the JSON
             *     binding of QTI values; a file also carries the `id` of the candidate
             *     file, which `GET /v1/files/{file}` downloads.
             */
            readonly responses: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * Format: int32
             * @description The number of the item version whose processing gave the outcomes:
             *     the version delivered, or the replacement of a rescoring of the
             *     delivery recorded after the attempt started.
             */
            readonly scored_version: number;
            /**
             * @description The processing of the item that would have taken more work than one
             *     run may, and stopped, so that `outcomes` is no score of the
             *     responses; absent when every run ended.
             */
            readonly stopped_processing?: components["schemas"]["ItemProcessing"];
            /**
             * @description The values the item's template processing drew for the attempt, by
             *     template variable, each in the JSON binding of QTI values.
             */
            readonly template_values: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
        };
        /**
         * @description The state of an item session that has begun.
         * @enum {string}
         */
        readonly ItemSessionState: "interacting" | "closed";
        /** @description An item to place in a root. */
        readonly ItemToPlace: {
            /** @description The item. */
            readonly item: components["schemas"]["ItemId"];
            /**
             * Format: int32
             * @description The number of the version to place; the item's latest when omitted.
             */
            readonly version?: number;
        };
        /** @description An item and the number of one of its versions. */
        readonly ItemVersion: {
            readonly item: components["schemas"]["ItemId"];
            /**
             * Format: int32
             * @description Counted from 1, in the order the item's versions were created.
             */
            readonly version: number;
        };
        /** @description The current item of an attempt, as a candidate sees it. */
        readonly ItemView: components["schemas"]["AttemptStatus"] & {
            /**
             * @description Whether the first option the candidate chooses is the item's final
             *     answer, as the delivery makes it in a question of one choice; once
             *     one is chosen, every save and submission of the item is refused with
             *     `answer_final`, and a recording beside it still plays.
             */
            readonly answer_final_once_chosen: boolean;
            /**
             * Format: int64
             * @description How many seconds after this response the asset URLs in the markup,
             *     the stimuli, the rubric blocks, the module URLs of the portable
             *     custom interactions, and the test feedback remain valid:
             *     more than one validity window. The player retrieves the item again
             *     before they expire.
             */
            readonly asset_urls_valid_seconds: number;
            /**
             * @description The cards of the catalogs of the view's documents that the attempt's
             *     PNP document selects: those of a support it activates at
             *     initialisation or offers as an option and does not prohibit, the
             *     item's, then each stimulus's, rubric block's, and test feedback's, in
             *     the order of the view and of each document; absent for an attempt
             *     without a PNP document.
             */
            readonly catalog_cards?: readonly components["schemas"]["CatalogCard"][];
            /** @description The candidate's comment on the item, once one is saved. */
            readonly comment?: string;
            /**
             * @description Whether the item's session control allows the candidate to comment
             *     on it.
             */
            readonly comments_allowed: boolean;
            /**
             * @description Whether the delivery has the candidate's end of the test, or of a
             *     test part, wait until every item they can still answer that holds an
             *     interaction is answered.
             */
            readonly end_waits_for_answers: boolean;
            /**
             * @description The item's key: the identifier of its reference in the test,
             *     followed, in a section that selects with replacement, by the number
             *     of its instance in brackets, as `I1[2]`.
             */
            readonly item: string;
            /**
             * @description The item session's state: `closed` once its attempts are over, or
             *     once its answer is final and it holds no media interaction.
             */
            readonly item_state: components["schemas"]["ItemSessionState"];
            /**
             * @description The number of its last question, where the item stands for several,
             *     as its `data-questions` states.
             */
            readonly last_number?: number;
            /**
             * @description The item as presented to the candidate, as QTI XML: its candidate
             *     view, with the choices in the order of the candidate's session, the
             *     feedback the candidate may see now, no catalog, and each asset
             *     reference replaced by a path-absolute asset URL, which the player
             *     resolves against the kernel's origin.
             */
            readonly markup: string;
            /** @description The moves available at the candidate's position. */
            readonly moves: components["schemas"]["AvailableMoves"];
            /**
             * @description The number of the item's first question among those the attempt gives
             *     its candidate, counted from 1 in the order it gives them: one that a
             *     pre-condition or a branch rule passes over is not counted, and a
             *     number once stated does not change. Absent where the item stands for
             *     no question, as its `data-questions` states: `moves` gives its title.
             */
            readonly number?: number;
            /**
             * @description The item's portable custom interactions, in document order, each
             *     with what its modules are given.
             */
            readonly portable_custom_interactions: readonly components["schemas"]["PortableInteraction"][];
            /**
             * @description The responses recorded so far, by response identifier, each in the
             *     JSON binding of QTI values.
             */
            readonly responses: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * Format: int32
             * @description The revision of the item session, which a change to the item states.
             */
            readonly revision: number;
            /**
             * @description The rubric blocks shown to candidates that apply at the item's
             *     position, each as QTI XML without its catalogs and with path-absolute
             *     asset URLs: the test's, its test part's, and those of each section
             *     holding the item, outermost first.
             */
            readonly rubric_blocks: readonly string[];
            /**
             * @description The shared stimuli the item presents, in the order of its stimulus
             *     references.
             */
            readonly stimuli: readonly components["schemas"]["PresentedStimulus"][];
            /**
             * @description The submission mode of the item's test part: `individual` where the
             *     candidate submits each item, directly or through an end-attempt
             *     interaction, and `simultaneous` where the part's responses are
             *     processed together when it ends, and a submission is refused.
             */
            readonly submission_mode: components["schemas"]["SubmissionMode"];
            /**
             * @description The test feedback with access `during` that the test's outcomes make
             *     visible, of the test and then of its test part, each as QTI XML
             *     without its catalogs and with path-absolute asset URLs.
             */
            readonly test_feedback: readonly string[];
            /**
             * @description The number of the last question of the item's test part. Absent where
             *     the item has no number, and while something ahead may change it: an
             *     adaptive section that may present another item, or, in a test part
             *     navigated in linear mode, a pre-condition or a branch rule.
             */
            readonly test_part_last_number?: number;
            /**
             * @description Whether the item's session control has responses validated before
             *     the item is submitted.
             */
            readonly validate_responses: boolean;
        };
        /** @description A rescoring that left an item as it was scored before. */
        readonly LeftOut: {
            readonly reason: components["schemas"]["LeftOutReason"];
            /**
             * Format: int32
             * @description The number of the item version the delivery was rescored with.
             */
            readonly version: number;
        };
        /**
         * @description Why a rescoring left an item out.
         * @enum {string}
         */
        readonly LeftOutReason: "several_adaptive_attempts" | "other_values" | "score_out_of_range";
        /**
         * @description A processing rule that sets a variable to a value the variable cannot
         *     hold, which leaves it without one.
         */
        readonly MisfitRuleDescription: {
            /** @description The column it is at, counted from 1 in characters. */
            readonly column: number;
            /**
             * @description The QTI `cardinality` and `base-type` tokens the variable declares,
             *     such as `single float`.
             */
            readonly declared: string;
            /**
             * @description Those of the value the rule's expression gives, such as `single
             *     integer`, each where the document tells it.
             */
            readonly given: string;
            /** @description The line the rule is at, counted from 1. */
            readonly line: number;
            /** @description The variable the rule sets. */
            readonly variable: string;
        };
        /** @description A location of a module. */
        readonly ModuleUrl: {
            /**
             * @description The path-absolute asset URL of the file, which the player resolves
             *     against the kernel's origin.
             */
            readonly url: string;
            /**
             * Format: int32
             * @description The seconds to wait for the file before giving it up, 0 for no
             *     limit: the `waitSeconds` of the module resolution file that gives
             *     the location, or 7 where that file states none or the item declares
             *     the location itself.
             */
            readonly wait_seconds: number;
        };
        /** @description The locations a module is loaded from: at least one of the two. */
        readonly ModuleUrls: {
            /** @description The location it is loaded from when loading from `primary` fails. */
            readonly fallback?: components["schemas"]["ModuleUrl"];
            /** @description The location it is loaded from first. */
            readonly primary?: components["schemas"]["ModuleUrl"];
        };
        /** @description A move, stated from the position it was made from. */
        readonly MoveCandidate: {
            /** @description The key of the item the candidate was at, as the item view gives it. */
            readonly from: string;
            /** @description With `item`: the key of the item to move to. */
            readonly item?: string | null;
            /** @description Where the candidate moves. */
            readonly move: components["schemas"]["Direction"];
            /** @description An identifier the sender chooses for the move, from 1 to 255 characters; a move repeated with it moves the candidate no further. */
            readonly save: string;
        };
        /** @description What a move leads to: the item moved to, presented, or the attempt where it presents no item, completed by a move out of its last test part or awaiting a stage of an adaptive section. */
        readonly MoveOutcome: components["schemas"]["ItemView"] | components["schemas"]["AttemptStatus"];
        /** @description A test part as the candidate is told of it. */
        readonly NamedTestPart: {
            /** @description The test part's QTI identifier. */
            readonly identifier: string;
            /** @description Its title, where it declares one. */
            readonly title?: string;
        };
        /** @enum {string} */
        readonly NavigationMode: "linear" | "nonlinear";
        /** @description An outcome variable as declared. */
        readonly OutcomeDescription: {
            /** @description The type of its values; absent for a record. */
            readonly base_type?: components["schemas"]["BaseType"];
            /** @description How many values it holds. */
            readonly cardinality: components["schemas"]["Cardinality"];
            /**
             * @description Who, other than response processing, gives it its value, when its
             *     declaration's `external-scored` names one.
             */
            readonly external_scored?: components["schemas"]["ExternalScored"];
            /** @description The `identifier` of its `qti-outcome-declaration`. */
            readonly identifier: string;
            /** @description What its value means, when its declaration's `interpretation` says. */
            readonly interpretation?: string;
            /**
             * Format: double
             * @description The greatest value it normally takes, when declared.
             */
            readonly maximum?: number;
            /**
             * Format: double
             * @description The least value it normally takes, when declared.
             */
            readonly minimum?: number;
            /**
             * @description The audiences its declaration's `view` names, such as `candidate`,
             *     when it declares one.
             */
            readonly view?: readonly string[];
        };
        /** @description The score of one outcome. */
        readonly OutcomeScore: {
            /** @description The key of the item scored; absent for an outcome of the test. */
            readonly key?: string;
            /** @description The outcome scored. */
            readonly outcome: string;
            /** @description The score, in the JSON binding of QTI values. */
            readonly value: components["schemas"]["QtiValue"];
        };
        /** @description A page of a list. */
        readonly Page_ApiCredential: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /**
                 * Format: date-time
                 * @description When it was issued.
                 */
                readonly created_at: string;
                /**
                 * Format: date-time
                 * @description When it stops authenticating, if it was issued with an expiry time.
                 */
                readonly expires_at?: string | null;
                /** @description The credential's identifier, which events name as their actor. */
                readonly id: components["schemas"]["CredentialId"];
                /**
                 * Format: date-time
                 * @description When it was revoked, if it was.
                 */
                readonly revoked_at?: string | null;
                /** @description What the credential allows. */
                readonly scopes: readonly components["schemas"]["Scope"][];
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_AttemptResult: {
            /** @description The resources of the page. */
            readonly data: readonly {
                readonly attempt: components["schemas"]["AttemptId"];
                /**
                 * @description The test's outcomes declared externally scored that await their
                 *     score, in the order declared.
                 */
                readonly awaiting_scores: readonly string[];
                /** @description The candidate's identifier. */
                readonly candidate: string;
                readonly change?: components["schemas"]["RevisionChange"] | null;
                /**
                 * Format: date-time
                 * @description When the attempt completed.
                 */
                readonly created_at: string;
                readonly delivery: components["schemas"]["DeliveryId"];
                readonly id: components["schemas"]["ResultId"];
                /**
                 * @description The items presented, in the order the test presents them. Only a list
                 *     asked for without items leaves them out.
                 */
                readonly items?: readonly components["schemas"]["ItemResult"][];
                /**
                 * @description Whether the test's outcome processing would have taken more work than
                 *     one run may, and stopped, so that `test_outcomes` is not what the
                 *     outcomes of the items give.
                 */
                readonly outcome_processing_stopped: boolean;
                /** @description The PNP document of the attempt the result is of. */
                readonly pnp_document?: string;
                /** @description Whether its attempt is a preview. */
                readonly preview: boolean;
                /** @description Why the revision was made. */
                readonly reason: components["schemas"]["RevisionReason"];
                /**
                 * Format: date-time
                 * @description When the revision was made.
                 */
                readonly revised_at: string;
                /**
                 * Format: int32
                 * @description The number of the revision, counted from 1.
                 */
                readonly revision: number;
                /**
                 * @description The QTI identifiers of the adaptive sections a CAT engine failure
                 *     cut short, in the order cut: the engine failed for the whole retry
                 *     period, and the section ended with the items it had presented.
                 */
                readonly sections_cut_short: readonly string[];
                /**
                 * @description Whether it awaited a score from outside the kernel as of the
                 *     revision.
                 */
                readonly status: components["schemas"]["ResultStatus"];
                /**
                 * @description The test's outcome variables, by identifier, each in the JSON binding
                 *     of QTI values.
                 */
                readonly test_outcomes: {
                    readonly [key: string]: components["schemas"]["QtiValue"];
                };
                /**
                 * @description The test's outcomes whose value rests on a score still awaited, of an
                 *     item or of the test, in the order declared: those of
                 *     `awaiting_scores`, and each that a rule of outcome processing reads
                 *     from such a score, or sets where one decides whether it does. An item
                 *     whose processing stopped awaits its scores, and where outcome
                 *     processing stopped, every outcome does.
                 */
                readonly unsettled_outcomes: readonly string[];
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_AttemptSummary: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /** @description The break its candidate is on, while it is suspended for one. */
                readonly break?: components["schemas"]["CurrentBreak"];
                /** @description The candidate's identifier, as the client gave it. */
                readonly candidate: string;
                /**
                 * Format: date-time
                 * @description When it was started.
                 */
                readonly created_at: string;
                /** @description The delivery it belongs to. */
                readonly delivery: components["schemas"]["DeliveryId"];
                readonly id: components["schemas"]["AttemptId"];
                /**
                 * Format: int32
                 * @description How many of its items have been presented to the candidate.
                 */
                readonly items_presented: number;
                /**
                 * Format: int32
                 * @description How many of its items hold a response the candidate gave.
                 */
                readonly items_responded: number;
                /**
                 * @description The key of the item the candidate is at, as the item view gives it,
                 *     while the attempt is open.
                 */
                readonly position?: string;
                /**
                 * @description Whether the client started it as a preview, which marks its result
                 *     and its events; for the candidate it is like any other.
                 */
                readonly preview: boolean;
                /**
                 * @description The time left in each active timed unit, in the order and with the
                 *     titles the candidate is told them, a section whose `visible` is false
                 *     included, since time is granted to any unit.
                 */
                readonly remaining_times: readonly components["schemas"]["RemainingTime"][];
                readonly state: components["schemas"]["AttemptState"];
                /**
                 * @description Why it is suspended, while it is and where its suspension gave a
                 *     reason.
                 */
                readonly suspension_reason?: components["schemas"]["SuspensionReason"];
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_ContentSummary: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /**
                 * Format: date-time
                 * @description When it was created.
                 */
                readonly created_at: string;
                /** @description The identifier, with the prefix of its kind. */
                readonly id: string;
                /**
                 * @description Each kind of interaction its latest version holds, in order of first
                 *     use; present for an item. A kind is the name of its element, such as
                 *     `qti-choice-interaction`, followed for a portable custom interaction
                 *     by a colon and its `custom-interaction-type-identifier`, such as
                 *     `qti-portable-custom-interaction:urn:example:graph`.
                 */
                readonly interactions?: readonly string[];
                /** @description The kind of content. */
                readonly kind: components["schemas"]["ContentKind"];
                /**
                 * Format: double
                 * @description The maximum its latest version declares for its outcome variable
                 *     `SCORE`; present for an item that declares one.
                 */
                readonly maximum_score?: number;
                /** @description The QTI identifier of its latest version. */
                readonly qti_identifier: string;
                /** @description The title of its latest version. */
                readonly title: string;
                /** @description The topic of an item that has one. */
                readonly topic?: string;
                /**
                 * Format: int32
                 * @description The number of its latest version: its versions are numbered from 1
                 *     to it.
                 */
                readonly version: number;
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_Delivery: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /**
                 * @description The item version each rescoring accepted for it put in place, in the
                 *     order they were accepted, those replaced again since included, so
                 *     that a client whose request was not answered finds whether the kernel
                 *     accepted it.
                 */
                readonly accepted_rescorings: readonly components["schemas"]["ItemVersion"][];
                /**
                 * @description Whether the first option a candidate chooses in a question of one
                 *     choice is their final answer.
                 */
                readonly answers_final_when_chosen: boolean;
                /**
                 * Format: int32
                 * @description How many seconds the breaks of one attempt may take together, if they
                 *     have a limit of their own.
                 */
                readonly break_seconds?: number;
                /**
                 * @description The references of the CAT engines its adaptive sections are created
                 *     on, in order, each the `href` of a `qti-adaptive-engine-ref`; the
                 *     credentials given for them are never returned.
                 */
                readonly cat_engines: readonly string[];
                /**
                 * Format: date-time
                 * @description When it was created.
                 */
                readonly created_at: string;
                /**
                 * @description Whether a candidate's end of the test, or of a test part, waits until
                 *     every question of the part that asks for an answer and is open is
                 *     answered.
                 */
                readonly end_waits_for_answers: boolean;
                /**
                 * Format: date-time
                 * @description When the kernel closes it and completes every attempt of it then
                 *     open, by its own clock, if it has an end.
                 */
                readonly ends_at?: string;
                /**
                 * Format: int32
                 * @description The share of its attempts, in per cent, that may draw an item while
                 *     enough others remain, if it has an exposure limit.
                 */
                readonly exposure_limit_percent?: number;
                /** @description The delivery's identifier. */
                readonly id: components["schemas"]["DeliveryId"];
                /**
                 * @description When each test part of its test opens and closes, in the test's
                 *     order, if its parts have a schedule.
                 */
                readonly part_schedule?: readonly components["schemas"]["ScheduledPart"][];
                /**
                 * @description The item versions its rescorings put in the place of those its test
                 *     version pins, the latest of each item, in order of item: an attempt
                 *     started now is presented them, and every completed attempt is
                 *     scored with them once its rescoring ends.
                 */
                readonly replacements: readonly components["schemas"]["ItemVersion"][];
                /** @description The progress of its rescoring while one runs. */
                readonly rescoring?: components["schemas"]["RescoringProgress"];
                /** @description What a candidate may see of a completed attempt. */
                readonly review_policy: components["schemas"]["ReviewPolicy"];
                /**
                 * @description The keys of Safe Exam Browser that each candidate request of its open
                 *     attempts carries the hashes of, if its attempts are taken in the
                 *     browser.
                 */
                readonly safe_exam_browser?: components["schemas"]["SafeExamBrowser"];
                /** @description Whether it starts new attempts. */
                readonly state: components["schemas"]["DeliveryState"];
                /** @description The test it delivers. */
                readonly test: components["schemas"]["TestId"];
                /**
                 * Format: int32
                 * @description The version of the test it delivers, with the content that version
                 *     pins.
                 */
                readonly test_version: number;
                /**
                 * Format: int32
                 * @description The minutes before the end of a time limit at which its candidates
                 *     are warned.
                 */
                readonly time_warning_minutes: number;
                /**
                 * @description Its title: the one a client gave it, or else the title of its test
                 *     version.
                 */
                readonly title: string;
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_ReferringContent: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /** @description The identifier, with the prefix of its kind. */
                readonly id: string;
                /** @description The kind of content. */
                readonly kind: components["schemas"]["ContentKind"];
                /** @description The `identifier` of its documents. */
                readonly qti_identifier: string;
                /**
                 * @description The number of each version it refers to of the content object asked
                 *     for, in order: more than one when its references name paths that
                 *     hold different versions.
                 */
                readonly referenced_versions: readonly number[];
                /** @description The title of its latest version. */
                readonly title: string;
                /**
                 * Format: int32
                 * @description The number of its latest version.
                 */
                readonly version: number;
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_Tenant: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /**
                 * Format: date-time
                 * @description When it was created.
                 */
                readonly created_at: string;
                /** @description The configured database that holds its data. */
                readonly database: string;
                /**
                 * @description The tenant's identifier, which begins its API credentials and
                 *     candidate session tokens.
                 */
                readonly id: components["schemas"]["TenantId"];
                /** @description Its name, as the operator gave it. */
                readonly name: string;
                /**
                 * @description Whether requests with its API credentials and candidate session
                 *     tokens are accepted.
                 */
                readonly state: components["schemas"]["TenantState"];
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_Topic: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /** @description The topic, as the first item that had it was given it. */
                readonly topic: string;
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A page of a list. */
        readonly Page_TrailEntry: {
            /** @description The resources of the page. */
            readonly data: readonly {
                /**
                 * @description Who acted: the candidate, a client with the API credential named, or
                 *     the kernel, as when a time limit elapses.
                 */
                readonly actor: components["schemas"]["EventActor"];
                /**
                 * @description The key of the item the action concerns, as the item view gives it:
                 *     the item viewed, saved, or submitted, or the item moved to.
                 */
                readonly item?: string;
                /** @description What it records. */
                readonly kind: components["schemas"]["TrailKind"];
                /**
                 * Format: date-time
                 * @description The kernel's time when it occurred.
                 */
                readonly occurred_at: string;
                /**
                 * @description Why the attempt was suspended, where a reason was given, and `break`
                 *     for a resumption that ended its candidate's break.
                 */
                readonly reason?: components["schemas"]["SuspensionReason"];
                /**
                 * Format: int32
                 * @description The item session's revision the action produced.
                 */
                readonly revision?: number;
                /**
                 * Format: int32
                 * @description The seconds granted to the unit.
                 */
                readonly seconds?: number;
                /**
                 * Format: int64
                 * @description Its place in the trail, counted from 1.
                 */
                readonly sequence: number;
                /**
                 * @description The QTI identifier of the timed unit granted time or whose maximum
                 *     time elapsed, or of the adaptive section a stage was received for or
                 *     whose CAT engine failed.
                 */
                readonly unit?: string;
            }[];
            /** @description The cursor of the next page, present when another page follows. */
            readonly next_cursor?: string;
        };
        /** @description A test part, with its sections. */
        readonly PartStructureDescription: {
            /** @description The `identifier` of its `qti-test-part`. */
            readonly identifier: string;
            /** @description How a candidate moves through its items. */
            readonly navigation_mode: components["schemas"]["NavigationMode"];
            /**
             * @description Its sections in document order, those its sections hold, inline or
             *     in a section document the version pins, each after the section
             *     that holds it.
             */
            readonly sections: readonly components["schemas"]["SectionStructureDescription"][];
            /** @description When its responses are processed. */
            readonly submission_mode: components["schemas"]["SubmissionMode"];
            /** @description Its own time limits. */
            readonly time_limits: components["schemas"]["TimeLimitsSeconds"];
            /** @description Its `title`, when it has one. */
            readonly title?: string;
        };
        /** @description The item version a test version pins for one of its item references. */
        readonly PinnedItem: {
            /** @description The item. */
            readonly item: components["schemas"]["ItemId"];
            /** @description The identifier of the item reference in the test. */
            readonly reference: string;
            /**
             * Format: int32
             * @description The number of the pinned version.
             */
            readonly version: number;
        };
        /** @description A section version a test version pins. */
        readonly PinnedSection: {
            /**
             * @description The path the test's root holds it at, which the test's reference to
             *     it names.
             */
            readonly path: string;
            /** @description The section. */
            readonly section: components["schemas"]["SectionId"];
            /**
             * Format: int32
             * @description The number of the pinned version.
             */
            readonly version: number;
        };
        /** @description A stimulus version a test version pins. */
        readonly PinnedStimulus: {
            /** @description The stimulus. */
            readonly stimulus: components["schemas"]["StimulusId"];
            /**
             * Format: int32
             * @description The number of the pinned version.
             */
            readonly version: number;
        };
        /** @description An item version placed in a root. */
        readonly PlacedItem: {
            /** @description The item. */
            readonly item: components["schemas"]["ItemId"];
            /** @description The path within the root by which the root's documents refer to it. */
            readonly path: string;
            /**
             * Format: int32
             * @description The number of its version.
             */
            readonly version: number;
        };
        /** @description A section version placed in a root. */
        readonly PlacedSection: {
            /** @description The path within the root by which the root's documents refer to it. */
            readonly path: string;
            /** @description The section. */
            readonly section: components["schemas"]["SectionId"];
            /**
             * Format: int32
             * @description The number of its version.
             */
            readonly version: number;
        };
        /** @description A play of the media of a media interaction, which its response counts. */
        readonly PlayMedia: {
            /** @description The identifier of the response the media interaction is bound to. */
            readonly response: string;
            /**
             * Format: int32
             * @description The revision of the item session the play is based on.
             */
            readonly revision: number;
            /**
             * @description An identifier the sender chooses for the play, from 1 to 255
             *     characters, as for a save: a play sent again with the identifier is
             *     acknowledged without being counted again.
             */
            readonly save: string;
        };
        /**
         * @description A portable custom interaction of an item, with what its modules are
         *     given.
         */
        readonly PortableInteraction: {
            /**
             * @description The context variables it binds, by identifier, each with its value
             *     for the attempt in the JSON binding of QTI values.
             */
            readonly context_variables: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * @description The modules it names, by identifier, each with the asset URLs it is
             *     loaded from.
             */
            readonly modules: {
                readonly [key: string]: components["schemas"]["ModuleUrls"];
            };
            /**
             * @description Its properties: each of its `data-` attributes, named as HTML names
             *     the members of `dataset`, such as `maxChoicesMessage` for
             *     `data-max-choices-message`, with its value as written.
             */
            readonly properties: {
                readonly [key: string]: string;
            };
            /**
             * @description The identifier of the response it is bound to, which no other
             *     interaction of the item is bound to.
             */
            readonly response_identifier: string;
            /** @description The state it last reported, as reported, once it reports one. */
            readonly state?: string;
            /**
             * @description The template variables it binds, by identifier, each with its value
             *     for the attempt in the JSON binding of QTI values.
             */
            readonly template_variables: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
        };
        /**
         * @description Why the candidate's position last changed.
         * @enum {string}
         */
        readonly PositionChange: "started" | "moved" | "time_limit_elapsed" | "ended" | "terminated" | "delivery_ended" | "test_part_opened";
        /** @description A shared stimulus as a candidate is shown it with an item. */
        readonly PresentedStimulus: {
            /** @description The identifier of the item's stimulus reference that names it. */
            readonly identifier: string;
            /**
             * @description The stimulus as QTI XML, without its catalogs, each asset reference
             *     replaced by a path-absolute asset URL, which the player resolves
             *     against the kernel's origin.
             */
            readonly markup: string;
        };
        /**
         * @description An RFC 9457 problem details document, as the API serves it with the
         *     media type `application/problem+json`.
         */
        readonly Problem: {
            /** @description The condition, stable across releases and endpoints. */
            readonly code: components["schemas"]["Code"];
            /**
             * Format: int32
             * @description With `stale_revision`: the current revision of the item session.
             */
            readonly current_revision?: number;
            /** @description What went wrong in this occurrence. */
            readonly detail: string;
            /**
             * @description Each invalid field, content diagnostic, or refused response, when
             *     there are any.
             */
            readonly errors?: readonly components["schemas"]["Invalid"][];
            /**
             * @description With `position_expired`: the position of the last event of the log,
             *     to read after once the resources are read again.
             */
            readonly position?: string;
            /**
             * @description With `content_in_use`: the deliveries and test versions that
             *     reference the content.
             */
            readonly referenced_by?: components["schemas"]["ReferencedBy"];
            /**
             * Format: double
             * @description With `minimum_time_not_elapsed`: the seconds, to the millisecond,
             *     until the minimum time of each timed unit the move or the end leaves
             *     has passed.
             */
            readonly seconds_until_allowed?: number;
            /**
             * Format: int32
             * @description The HTTP status.
             */
            readonly status: number;
            /** @description The reason phrase of the status. */
            readonly title: string;
            /** @description Always `about:blank`: `code` identifies the condition. */
            readonly type: string;
            /**
             * @description With `items_unanswered`: the number of each question of the items that
             *     the candidate can still answer and has not, in order.
             */
            readonly unanswered_items?: readonly number[];
        };
        /** @description A variable value in the JSON binding of QTI values of the QTI 3 Best Practices and Implementation Guide, Appendix C: a single value as `base`, a multiple or ordered value as `list`, and a record as `record`. A file, which the kernel holds as a candidate file, is bound with its identifier, as `{"file": {"mime": "application/pdf", "name": "report.pdf", "id": "fil_01m92qm4c5f3nsz7q8vbe7x2kd"}}`. */
        readonly QtiValue: {
            /** @description A single value, keyed by its base type, as `{"identifier": "ChoiceA"}`, or null for NULL */
            readonly base: {
                readonly [key: string]: unknown;
            } | null;
        } | {
            /** @description The values, keyed by their base type, as `{"identifier": ["A", "C"]}`, or null for NULL */
            readonly list: {
                readonly [key: string]: readonly unknown[];
            } | null;
        } | {
            /** @description The fields, or null for NULL */
            readonly record: readonly {
                /** @description A single value, keyed by its base type, as `{"identifier": "ChoiceA"}`, or null for NULL */
                readonly base: {
                    readonly [key: string]: unknown;
                } | null;
                readonly name: string;
            }[] | null;
        };
        /**
         * @description The resources that reference content a request would delete, each list
         *     holding at most 100, the problem's detail counting the rest.
         */
        readonly ReferencedBy: {
            /**
             * @description The deliveries of a version of the content, or of a test version
             *     that pins one.
             */
            readonly deliveries: readonly components["schemas"]["DeliveryId"][];
            /** @description The test versions that pin a version of the content. */
            readonly test_versions: readonly components["schemas"]["TestVersion"][];
        };
        /** @description A content object whose latest version refers to another. */
        readonly ReferringContent: {
            /** @description The identifier, with the prefix of its kind. */
            readonly id: string;
            /** @description The kind of content. */
            readonly kind: components["schemas"]["ContentKind"];
            /** @description The `identifier` of its documents. */
            readonly qti_identifier: string;
            /**
             * @description The number of each version it refers to of the content object asked
             *     for, in order: more than one when its references name paths that
             *     hold different versions.
             */
            readonly referenced_versions: readonly number[];
            /** @description The title of its latest version. */
            readonly title: string;
            /**
             * Format: int32
             * @description The number of its latest version.
             */
            readonly version: number;
        };
        /** @description The time left in an active timed unit. */
        readonly RemainingTime: {
            /**
             * @description The unit's QTI identifier: that of the test, the current test part,
             *     a section holding the current item, or its item reference.
             */
            readonly identifier: string;
            /**
             * Format: double
             * @description The seconds left, to the millisecond, before the unit's maximum time
             *     elapses.
             */
            readonly seconds: number;
            /**
             * @description The unit's title: the test's, the test part's where it declares one,
             *     the section's, and for an item reference that of the item it
             *     references.
             */
            readonly title?: string;
            /**
             * @description What the unit is: the end of the test ends the attempt, and that of
             *     any other moves the candidate on.
             */
            readonly unit: components["schemas"]["TimedUnitKind"];
        };
        /**
         * @description The API credential of a request, as the client that holds it reads it:
         *     without its secret, which the client has.
         */
        readonly RequestCredential: {
            /**
             * Format: date-time
             * @description When it stops authenticating, if it was issued with an expiry time.
             */
            readonly expires_at?: string | null;
            /** @description The credential's identifier, which events name as their actor. */
            readonly id: components["schemas"]["CredentialId"];
            /** @description What the credential allows. */
            readonly scopes: readonly components["schemas"]["Scope"][];
            /** @description The tenant the credential belongs to. */
            readonly tenant: components["schemas"]["TenantId"];
        };
        /** @description A request to rescore a delivery. */
        readonly RescoreDelivery: {
            /** @description An item the delivery's test version pins. */
            readonly item: components["schemas"]["ItemId"];
            /**
             * Format: int32
             * @description The version of the item that replaces the one the delivery delivers:
             *     another one, whose response variables, and whose outcomes declared
             *     externally scored, are declared as in that version, and which binds
             *     a portable custom interaction to each response that version binds one
             *     to.
             */
            readonly version: number;
        };
        /** @description How far the rescoring of a delivery has gone. */
        readonly RescoringProgress: {
            /**
             * Format: int32
             * @description The attempts, completed when the latest rescoring was asked for, that
             *     remain to be re-evaluated.
             */
            readonly attempts_remaining: number;
            /**
             * Format: int32
             * @description The completed attempts re-evaluated since the latest rescoring was
             *     asked for.
             */
            readonly attempts_rescored: number;
            /**
             * Format: int32
             * @description The completed attempts whose stored state could not be re-evaluated
             *     since the latest rescoring was asked for, which keep the outcomes
             *     they had.
             */
            readonly attempts_skipped: number;
        };
        /**
         * @description The type of the resource an event concerns.
         * @enum {string}
         */
        readonly ResourceType: "item" | "test" | "section" | "stimulus" | "delivery" | "attempt" | "result" | "candidate";
        /**
         * @description A constraint an interaction declares on its response, named for the QTI 3
         *     attribute that declares it. A later release may add values.
         * @enum {string}
         */
        readonly ResponseConstraint: "min_choices" | "max_choices" | "min_associations" | "max_associations" | "match_min" | "match_max" | "required_gap" | "min_strings" | "max_strings" | "pattern_mask" | "min_plays";
        /** @description The identifier of a result. */
        readonly ResultId: string;
        /** @description An item of a result in the QTI view of a role. */
        readonly ResultItemView: {
            /**
             * Format: int64
             * @description How many seconds after this response the asset URLs remain valid, as
             *     in the item view.
             */
            readonly asset_urls_valid_seconds: number;
            /**
             * @description The outcomes the item declares externally scored that await their
             *     score.
             */
            readonly awaiting_scores: readonly string[];
            /** @description The item's key, as the result names it. */
            readonly key: string;
            /**
             * @description The item version the candidate was delivered, as QTI XML, as the
             *     view shows it: the rubric blocks of the view, and its declarations,
             *     processing, and feedback, with path-absolute asset URLs. Template
             *     processing is not applied; `template_values` holds what it drew for
             *     the attempt.
             */
            readonly markup: string;
            /**
             * @description The item's outcome variables, by identifier, each in the JSON binding
             *     of QTI values, as of the result's current revision: those of the
             *     version that scored it, which a rescoring may have put in the place of
             *     the version delivered.
             */
            readonly outcomes: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * @description The candidate's responses, by response identifier, each in the JSON
             *     binding of QTI values.
             */
            readonly responses: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /** @description The shared stimuli the item presents, as in the item view. */
            readonly stimuli: readonly components["schemas"]["PresentedStimulus"][];
            /**
             * @description The values the item's template processing drew for the attempt, by
             *     template variable, each in the JSON binding of QTI values.
             */
            readonly template_values: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /** @description The view the item is in. */
            readonly view: components["schemas"]["RoleView"];
        };
        /**
         * @description Whether a result awaits what only a client can give: a score from outside
         *     the kernel, or a version of an item whose processing ends.
         * @enum {string}
         */
        readonly ResultStatus: "pending_external_scoring" | "final";
        /** @description A candidate's return from a break. */
        readonly ReturnFromBreak: {
            /**
             * @description The break to end: the `current` of the `breaks` the attempt's state
             *     carries.
             */
            readonly break: string;
        };
        /**
         * @description What a candidate may see of a completed attempt, besides the test
         *     feedback shown at its end (`specs/kernel/review` "Review after
         *     completion").
         * @enum {string}
         */
        readonly ReviewPolicy: "none" | "responses" | "responses_and_solutions";
        /** @description An item as the candidate reviews it. */
        readonly ReviewedItem: {
            /**
             * @description The cards of the catalogs of the item and its stimuli that the
             *     attempt's PNP document selects, as the item view selects them: the
             *     item's, then each stimulus's, in the order of `stimuli` and of each
             *     document; absent for an attempt without a PNP document.
             */
            readonly catalog_cards?: readonly components["schemas"]["CatalogCard"][];
            /**
             * @description Where the review policy shows solutions and the effective
             *     `show-solution` is true: the correct response of each response
             *     variable, in the JSON binding of QTI values, NULL where it has none.
             */
            readonly correct_responses?: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /** @description The item's key, as the item view gave it. */
            readonly item: string;
            /**
             * @description The number of its last question, where the item stands for several,
             *     as its `data-questions` states.
             */
            readonly last_number?: number;
            /**
             * @description The item as QTI XML, as the candidate was shown it, in the version
             *     delivered, which a rescoring leaves as it was, without catalogs,
             *     with the feedback its final outcomes make visible where the review
             *     policy shows solutions and the effective `show-feedback` is true or
             *     the item is adaptive, and with path-absolute asset URLs.
             */
            readonly markup: string;
            /** @description The number of the item's first question, which the item view stated. */
            readonly number: number;
            /**
             * @description Where `correct_responses` is given: the item's outcomes, by outcome
             *     identifier, in the JSON binding of QTI values. The correct responses
             *     and the outcomes are those of the version that scored the item, which
             *     a rescoring may have put in the place of the version delivered.
             */
            readonly outcomes?: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * @description The item's portable custom interactions, in document order, each as
             *     the item view gives it, with the state it last reported.
             */
            readonly portable_custom_interactions: readonly components["schemas"]["PortableInteraction"][];
            /**
             * @description The candidate's responses, by response identifier, each in the JSON
             *     binding of QTI values.
             */
            readonly responses: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /** @description The shared stimuli the item presents, as in the item view. */
            readonly stimuli: readonly components["schemas"]["PresentedStimulus"][];
        };
        /**
         * @description What a revision after the first changed: scores, or the item versions of
         *     a rescoring, as `kind` names it.
         */
        readonly RevisionChange: {
            /** @enum {string} */
            readonly kind: "external_score";
            /** @description Who gave them, as the client named them. */
            readonly scorer: string;
            /** @description The scores, in the order supplied. */
            readonly scores: readonly components["schemas"]["OutcomeScore"][];
        } | {
            /** @enum {string} */
            readonly kind: "rescoring";
            /** @description Each item and the version it was re-evaluated against. */
            readonly replacements: readonly components["schemas"]["ItemVersion"][];
        };
        /**
         * @description Why a revision of a result was made.
         * @enum {string}
         */
        readonly RevisionReason: "completion" | "external_score" | "external_score_corrected" | "rescored";
        /**
         * @description A QTI view other than the candidate's, which selects the rubric blocks
         *     an item shows.
         * @enum {string}
         */
        readonly RoleView: "author" | "proctor" | "scorer" | "testConstructor" | "tutor";
        /** @description A root. */
        readonly Root: {
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /** @description The root's identifier. */
            readonly id: components["schemas"]["RootId"];
            /**
             * @description The items placed in it, in the order of the request that created it;
             *     empty for a root created empty.
             */
            readonly items: readonly components["schemas"]["PlacedItem"][];
            /** @description The sections placed in it, likewise. */
            readonly sections: readonly components["schemas"]["PlacedSection"][];
        };
        /** @description The identifier of a root. */
        readonly RootId: string;
        /**
         * @description The keys of Safe Exam Browser of a delivery, each 64 hexadecimal digits,
         *     returned in lower case (`specs/kernel/safe-exam-browser` "Keys of a
         *     delivery").
         */
        readonly SafeExamBrowser: {
            /**
             * @description The Browser Exam Keys of the versions of the browser its candidates
             *     run, from 1 to 20.
             */
            readonly browser_exam_keys: readonly components["schemas"]["SafeExamBrowserKey"][];
            /** @description The Config Key of the configuration the browser is opened with. */
            readonly config_key: string;
        };
        /** @description A key of Safe Exam Browser: 64 hexadecimal digits. */
        readonly SafeExamBrowserKey: string;
        /** @description A candidate's comment on an item. */
        readonly SaveComment: {
            /**
             * @description The comment, in place of any saved before: at most 10,000 bytes of
             *     UTF-8.
             */
            readonly comment: string;
            /**
             * Format: int32
             * @description The revision of the item session the comment is based on.
             */
            readonly revision: number;
            /**
             * @description An identifier the sender chooses for the comment, from 1 to 255
             *     characters, as for a save.
             */
            readonly save: string;
        };
        /** @description A save of responses to one item. */
        readonly SaveResponses: {
            /**
             * @description The responses, by response identifier, each in the JSON binding of
             *     QTI values.
             */
            readonly responses: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * Format: int32
             * @description The revision of the item session the change is based on.
             */
            readonly revision: number;
            /**
             * @description An identifier the sender chooses for the save, from 1 to 255
             *     characters; a save repeated with it after a lost acknowledgement is
             *     acknowledged without being applied again.
             */
            readonly save: string;
            /**
             * @description The states the item's portable custom interactions report, each by
             *     the identifier of the response the interaction is bound to, as a
             *     string of at most 65,536 bytes of UTF-8 that the kernel keeps without
             *     reading it, in the place of the state the interaction reported
             *     before.
             */
            readonly states?: {
                readonly [key: string]: string;
            };
        };
        /**
         * @description The acknowledgement of a change to an item: the item session's revision,
         *     the responses it now records, and the candidate's comment.
         */
        readonly SavedResponses: components["schemas"]["AttemptStatus"] & {
            /**
             * @description The labels of the choices the candidate chose, as the item view's
             *     `moves` give them, where the item is answered and its only
             *     interaction is a choice interaction whose choices have labels.
             */
            readonly chosen_labels?: readonly string[];
            /** @description The candidate's comment on the item, once one is saved. */
            readonly comment?: string;
            /** @description The item's key, as the item view gives it. */
            readonly item: string;
            /**
             * @description The responses recorded, by response identifier, each in the JSON
             *     binding of QTI values.
             */
            readonly responses: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * Format: int32
             * @description The item session's revision after the save.
             */
            readonly revision: number;
        };
        /** @description When one test part opens and closes. */
        readonly ScheduledPart: {
            /**
             * Format: date-time
             * @description When the part closes, an RFC 3339 time after `opens_at`: later for
             *     an attempt by its additional time, and by the time it was suspended
             *     or granted in the part or stayed in earlier parts past their close.
             */
            readonly closes_at: string;
            /**
             * Format: date-time
             * @description When the part opens, an RFC 3339 time: no attempt enters it before.
             */
            readonly opens_at: string;
            /** @description The QTI identifier of the test part. */
            readonly test_part: string;
        };
        /**
         * @description A scope of an API credential.
         * @enum {string}
         */
        readonly Scope: "content:read" | "content:write" | "deliveries:read" | "deliveries:write" | "attempts:read" | "attempts:write" | "results:read" | "results:score" | "events:read";
        /** @description A section, held in a section document, as of its latest version. */
        readonly Section: {
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /** @description Its identifier. */
            readonly id: components["schemas"]["SectionId"];
            /** @description The path of its latest version within the root. */
            readonly path: string;
            /** @description The QTI identifier of its latest version. */
            readonly qti_identifier: string;
            /** @description The root of its latest version. */
            readonly root: components["schemas"]["RootId"];
            /** @description The title of its latest version. */
            readonly title: string;
            /**
             * Format: int32
             * @description The number of its latest version, counted from 1.
             */
            readonly version: number;
        };
        /** @description The identifier of a section. */
        readonly SectionId: string;
        /** @description A section of a test part. */
        readonly SectionStructureDescription: {
            /**
             * @description How many sections hold it: 0 for one its test part holds, and one
             *     more than the nearest section before it of one less for one that
             *     section holds.
             */
            readonly depth: number;
            /** @description The `identifier` of its `qti-assessment-section`. */
            readonly identifier: string;
            /**
             * @description The `identifier` of each item reference it holds itself, in
             *     document order.
             */
            readonly item_references: readonly string[];
            /**
             * Format: int32
             * @description How many of its members its selection presents, when it selects.
             */
            readonly presented?: number;
            /** @description Its own time limits. */
            readonly time_limits: components["schemas"]["TimeLimitsSeconds"];
            /** @description Its title. */
            readonly title: string;
        };
        /** @description A section to place in a root. */
        readonly SectionToPlace: {
            /** @description The section. */
            readonly section: components["schemas"]["SectionId"];
            /**
             * Format: int32
             * @description The number of the version to place; the section's latest when
             *     omitted.
             */
            readonly version?: number;
        };
        /** @description A request to start an attempt. */
        readonly StartAttempt: {
            /**
             * @description Seconds added to the maximum time of each timed unit named, the test
             *     or a test part, section, or item reference by its identifier, in
             *     place of the additional testing time of the PNP document, which
             *     applies to every other unit.
             */
            readonly additional_seconds?: {
                readonly [key: string]: number;
            };
            /**
             * @description The candidate's identifier: opaque to the kernel, from 1 to 255
             *     characters.
             */
            readonly candidate: string;
            /**
             * @description Values of context variables the test or its items declare, by the
             *     variable's identifier, each in the JSON binding of QTI values; a
             *     declared variable without one takes its default. `QTI_CONTEXT` is
             *     not among them, since the kernel sets its fields.
             */
            readonly context_values?: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * @description Where the candidate takes the attempt, from 1 to 255 characters:
             *     the field `environmentIdentifier` of `QTI_CONTEXT`, which the
             *     test's expressions and its items read.
             */
            readonly environment_identifier?: string;
            /**
             * @description The candidate's PNP document, which applies to this attempt alone:
             *     XML text in the QTI 3 profile of AccessForAll PNP 3.0, of at most
             *     65,536 bytes of UTF-8.
             */
            readonly pnp_document?: string;
            /**
             * @description Whether the attempt is a preview, as when an author tries a test:
             *     its result and its events are marked so; `false` when omitted.
             */
            readonly preview?: boolean;
        };
        /** @description An attempt, with a candidate session token for it. */
        readonly StartedAttempt: {
            readonly attempt: components["schemas"]["Attempt"];
            /** @description A new candidate session token for it. */
            readonly candidate_session_token: components["schemas"]["CandidateSessionToken"];
        };
        /** @description A shared stimulus, as of its latest version. */
        readonly Stimulus: {
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /** @description Its identifier. */
            readonly id: components["schemas"]["StimulusId"];
            /** @description The path of its latest version within the root. */
            readonly path: string;
            /** @description The QTI identifier of its latest version. */
            readonly qti_identifier: string;
            /** @description The root of its latest version. */
            readonly root: components["schemas"]["RootId"];
            /** @description The title of its latest version. */
            readonly title: string;
            /**
             * Format: int32
             * @description The number of its latest version, counted from 1.
             */
            readonly version: number;
        };
        /** @description The identifier of a stimulus. */
        readonly StimulusId: string;
        /** @enum {string} */
        readonly SubmissionMode: "individual" | "simultaneous";
        /** @description A submission of an item, based on a revision of its session. */
        readonly SubmitItem: {
            /**
             * @description When the candidate submits through an end-attempt interaction, the
             *     identifier of the response it is bound to, which the attempt's end
             *     sets to true.
             */
            readonly interaction?: string;
            /**
             * Format: int32
             * @description The revision of the item session the submission is based on.
             */
            readonly revision: number;
            /**
             * @description An identifier the sender chooses for the submission, by which one sent
             *     again is answered with the item as it stands, not made again.
             */
            readonly save: string;
        };
        /** @description An item after its submission. */
        readonly SubmittedItem: components["schemas"]["AttemptStatus"] & {
            /**
             * Format: int64
             * @description How many seconds after this response the asset URLs in the markup and
             *     the test feedback remain valid, as in the item view.
             */
            readonly asset_urls_valid_seconds: number;
            /** @description The item's key, as the item view gives it. */
            readonly item: string;
            /** @description The item session's state: `closed` once its attempts are over. */
            readonly item_state: components["schemas"]["ItemSessionState"];
            /**
             * @description The item as presented to the candidate after the submission, as the
             *     item view's `markup` is: with the feedback the item's outcomes make
             *     visible while a further attempt at it is allowed, and after the last
             *     only where the effective `show-feedback` is true or the item is
             *     adaptive and its effective `allow-review` true.
             */
            readonly markup: string;
            /**
             * @description The responses submitted, by response identifier, each in the JSON
             *     binding of QTI values.
             */
            readonly responses: {
                readonly [key: string]: components["schemas"]["QtiValue"];
            };
            /**
             * Format: int32
             * @description The item session's revision after the submission.
             */
            readonly revision: number;
            /**
             * @description The test feedback with access `during` that the test's outcomes make
             *     visible after the submission, as the item view's `test_feedback` is.
             */
            readonly test_feedback: readonly string[];
        };
        /** @description The score of one outcome. */
        readonly SuppliedScore: {
            /**
             * @description The key of the item, as the result names it, of 1 to 255
             *     characters; absent for an outcome of the test.
             */
            readonly key?: string;
            /**
             * @description The identifier of the outcome variable, which the item, or the test,
             *     declares externally scored, of 1 to 255 characters.
             */
            readonly outcome: string;
            /**
             * @description The score, in the JSON binding of QTI values: of the outcome's
             *     declared cardinality and base type, and within its declared
             *     `normal-minimum` and `normal-maximum`; NULL only for an outcome of the
             *     test, which it settles with no value.
             */
            readonly value: components["schemas"]["QtiValue"];
        };
        /** @description A request to supply external scores. */
        readonly SupplyScores: {
            /** @description Who gave the scores: opaque to the kernel, from 1 to 255 characters. */
            readonly scorer: string;
            /** @description The scores, no two of one outcome. */
            readonly scores: readonly components["schemas"]["SuppliedScore"][];
        };
        /**
         * @description The supports an attempt's PNP document names in its support sets, each
         *     by the name of its element, or for an element of another namespace by
         *     `ext:` and its local name, as a card names a custom support.
         */
        readonly Supports: {
            /**
             * @description The supports the `activate-at-initialization-set` names, active when
             *     the attempt starts, less those prohibited.
             */
            readonly active: readonly string[];
            /**
             * @description The supports the `activate-as-option-set` names, which the candidate
             *     may turn on, less those prohibited.
             */
            readonly offered: readonly string[];
            /** @description The supports the `prohibit-set` names. */
            readonly prohibited: readonly string[];
        };
        /**
         * @description A request to suspend an attempt; a request without a body gives no
         *     reason.
         */
        readonly SuspendAttempt: {
            /**
             * @description Why the client suspends the attempt, which its trail, its
             *     `attempt.suspended` event, and its `suspension_reason` while it is
             *     suspended give: `safe_exam_browser_required`, for a request of its
             *     candidate the client refused as from outside Safe Exam Browser.
             */
            readonly reason?: components["schemas"]["ClientSuspensionReason"];
        };
        /**
         * @description Why an attempt was suspended, where a reason was given.
         * @enum {string}
         */
        readonly SuspensionReason: "safe_exam_browser_required" | "break";
        /** @description A candidate's request for a break. */
        readonly TakeBreak: {
            /**
             * @description An identifier the sender chooses for the break, from 1 to 255
             *     characters; a request repeated with it starts no other.
             */
            readonly save: string;
        };
        /** @description A tenant, as the tenant directory records it. */
        readonly Tenant: {
            /**
             * Format: date-time
             * @description When it was created.
             */
            readonly created_at: string;
            /** @description The configured database that holds its data. */
            readonly database: string;
            /**
             * @description The tenant's identifier, which begins its API credentials and
             *     candidate session tokens.
             */
            readonly id: components["schemas"]["TenantId"];
            /** @description Its name, as the operator gave it. */
            readonly name: string;
            /**
             * @description Whether requests with its API credentials and candidate session
             *     tokens are accepted.
             */
            readonly state: components["schemas"]["TenantState"];
        };
        /** @description The identifier of a tenant. */
        readonly TenantId: string;
        /**
         * @description Whether a tenant's requests are accepted.
         * @enum {string}
         */
        readonly TenantState: "active" | "suspended" | "deleting";
        /** @description What a tenant used in a month, and stores now. */
        readonly TenantUsage: {
            /**
             * Format: int64
             * @description The attempts that started in the month, previews left out. One whose
             *     candidate was erased or whose delivery was deleted since still
             *     counts.
             */
            readonly attempts_started: number;
            /**
             * @description The month, in UTC.
             * @example 2026-11
             */
            readonly month: string;
            /**
             * Format: int64
             * @description The bytes the tenant's content and candidate files take now, whatever
             *     the month. Assets of the same bytes count once.
             */
            readonly stored_bytes: number;
        };
        /** @description A test, as of its latest version or of the one a request names. */
        readonly Test: {
            /**
             * Format: date-time
             * @description When the test was created.
             */
            readonly created_at: string;
            /** @description The test's identifier. */
            readonly id: components["schemas"]["TestId"];
            /**
             * @description The item version that the version pins for each item reference, in
             *     order of reference identifier.
             */
            readonly items: readonly components["schemas"]["PinnedItem"][];
            /** @description The path of the version within the root. */
            readonly path: string;
            /** @description The QTI identifier of the version. */
            readonly qti_identifier: string;
            /** @description The root of the version. */
            readonly root: components["schemas"]["RootId"];
            /**
             * @description The section versions that the version pins, each at every path its
             *     root holds it at, in order of that path.
             */
            readonly sections: readonly components["schemas"]["PinnedSection"][];
            /** @description The stimulus versions that the version pins, in order of path. */
            readonly stimuli: readonly components["schemas"]["PinnedStimulus"][];
            /** @description The title of the version. */
            readonly title: string;
            /**
             * Format: int32
             * @description The number of the version, counted from 1.
             */
            readonly version: number;
        };
        /** @description The identifier of a test. */
        readonly TestId: string;
        /** @description The test parts and sections of a test, in order. */
        readonly TestStructureDescription: {
            /** @description Its test parts. */
            readonly parts: readonly components["schemas"]["PartStructureDescription"][];
            /** @description The test's own time limits. */
            readonly time_limits: components["schemas"]["TimeLimitsSeconds"];
        };
        /** @description A version of a test. */
        readonly TestVersion: {
            readonly test: components["schemas"]["TestId"];
            /**
             * Format: int32
             * @description The number of the version.
             */
            readonly version: number;
        };
        /** @description The time limits of a test, a test part, or a section, in seconds. */
        readonly TimeLimitsSeconds: {
            /**
             * Format: double
             * @description Its `max-time`, its time limit, when declared.
             */
            readonly maximum_seconds?: number;
            /**
             * Format: double
             * @description Its `min-time`, when declared.
             */
            readonly minimum_seconds?: number;
        };
        /**
         * @description The kinds of timed unit.
         * @enum {string}
         */
        readonly TimedUnitKind: "test" | "test_part" | "section" | "item";
        /** @description A topic that at least one item has. */
        readonly Topic: {
            /** @description The topic, as the first item that had it was given it. */
            readonly topic: string;
        };
        /** @description An entry of the trail. */
        readonly TrailEntry: {
            /**
             * @description Who acted: the candidate, a client with the API credential named, or
             *     the kernel, as when a time limit elapses.
             */
            readonly actor: components["schemas"]["EventActor"];
            /**
             * @description The key of the item the action concerns, as the item view gives it:
             *     the item viewed, saved, or submitted, or the item moved to.
             */
            readonly item?: string;
            /** @description What it records. */
            readonly kind: components["schemas"]["TrailKind"];
            /**
             * Format: date-time
             * @description The kernel's time when it occurred.
             */
            readonly occurred_at: string;
            /**
             * @description Why the attempt was suspended, where a reason was given, and `break`
             *     for a resumption that ended its candidate's break.
             */
            readonly reason?: components["schemas"]["SuspensionReason"];
            /**
             * Format: int32
             * @description The item session's revision the action produced.
             */
            readonly revision?: number;
            /**
             * Format: int32
             * @description The seconds granted to the unit.
             */
            readonly seconds?: number;
            /**
             * Format: int64
             * @description Its place in the trail, counted from 1.
             */
            readonly sequence: number;
            /**
             * @description The QTI identifier of the timed unit granted time or whose maximum
             *     time elapsed, or of the adaptive section a stage was received for or
             *     whose CAT engine failed.
             */
            readonly unit?: string;
        };
        /**
         * @description What an entry of the trail records.
         * @enum {string}
         */
        readonly TrailKind: "item_viewed" | "response_saved" | "item_submitted" | "navigated" | "suspended" | "resumed" | "time_granted" | "time_limit_elapsed" | "adaptive_stage_received" | "cat_engine_failure" | "terminated" | "delivery_ended" | "attempt_completed";
        /**
         * @description A request to change a delivery: its title, its review policy, its end,
         *     the schedule of its test parts, its keys of Safe Exam Browser, or several
         *     of them.
         */
        readonly UpdateDelivery: {
            /**
             * Format: date-time
             * @description The new end, an RFC 3339 time in the future, or `null`, which
             *     removes the end.
             */
            readonly ends_at?: string | null;
            /**
             * @description The new schedule of its test parts, which changes until an attempt
             *     of the delivery starts.
             */
            readonly part_schedule?: readonly components["schemas"]["ScheduledPart"][];
            /** @description The new review policy. */
            readonly review_policy?: components["schemas"]["ReviewPolicy"];
            /** @description The new keys of Safe Exam Browser, of an open delivery. */
            readonly safe_exam_browser?: components["schemas"]["SafeExamBrowser"];
            /** @description The new title, of 1 to 255 characters. */
            readonly title?: string;
        };
        /** @description A request to change what no version of an item holds: its topic. */
        readonly UpdateItem: {
            /**
             * @description The new topic, of 1 to 100 characters that XML 1.0 can hold, without
             *     the white space around it, which becomes as it was first written when
             *     an item of the tenant has it in another case; or `null`, which takes
             *     the topic from the item.
             */
            readonly topic?: string | null;
        };
        /** @description A use of an element whose behaviour QTI leaves to a vendor. */
        readonly VendorExtensionDescription: {
            /** @description The column it is at, counted from 1 in characters. */
            readonly column: number;
            /** @description The element. */
            readonly kind: components["schemas"]["VendorExtensionKind"];
            /** @description The line it is at, counted from 1. */
            readonly line: number;
        };
        /** @enum {string} */
        readonly VendorExtensionKind: "qti-custom-interaction" | "qti-custom-operator";
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    readonly create_asset: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        /** @description The asset's bytes, at most 100 MB, declared in its media type */
        readonly requestBody: {
            readonly content: {
                readonly "*/*": readonly number[];
            };
        };
        readonly responses: {
            /** @description The asset created, or created by the first request with the idempotency key */
            readonly 201: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Asset"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path holds a content object or another asset: `path_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than 100 MB: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not declared in a media type: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, or idempotency key is invalid: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_asset: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The grant of access to the delivery's assets */
                readonly grant: string;
                /** @description The root holding the asset */
                readonly root: components["schemas"]["RootId"];
                /** @description The asset's path within the root, which may contain `/` */
                readonly path: string;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The asset, in its media type */
            readonly 200: {
                headers: {
                    /** @description `bytes` */
                    readonly "Accept-Ranges"?: string;
                    /** @description `*` */
                    readonly "Access-Control-Allow-Origin"?: string;
                    /** @description Public and immutable until the grant expires */
                    readonly "Cache-Control"?: string;
                    /** @description `sandbox`, so that an asset opened as a page runs in an opaque origin */
                    readonly "Content-Security-Policy"?: string;
                    /** @description `nosniff` */
                    readonly "X-Content-Type-Options"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "*/*": unknown;
                };
            };
            /** @description The range of the asset a `Range` of one byte range asks for, in the asset's media type */
            readonly 206: {
                headers: {
                    /** @description `bytes` */
                    readonly "Accept-Ranges"?: string;
                    /** @description `*` */
                    readonly "Access-Control-Allow-Origin"?: string;
                    /** @description Public and immutable until the grant expires */
                    readonly "Cache-Control"?: string;
                    /** @description The range sent and the asset's size, as `bytes <first>-<last>/<size>` */
                    readonly "Content-Range"?: string;
                    /** @description `sandbox`, so that an asset opened as a page runs in an opaque origin */
                    readonly "Content-Security-Policy"?: string;
                    /** @description `nosniff` */
                    readonly "X-Content-Type-Options"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "*/*": unknown;
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The grant has expired, and a newly retrieved item carries a valid URL: `grant_expired`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such asset of the delivery, an identifier of another type, or a grant that is not valid: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The range asked for starts at or beyond the end of the asset; the body is empty */
            readonly 416: {
                headers: {
                    /** @description `*` */
                    readonly "Access-Control-Allow-Origin"?: string;
                    /** @description The asset's size, as `bytes *\/<size>` */
                    readonly "Content-Range"?: string;
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The instance has not read the suspended tenants for too long to tell whether the grant's tenant is one, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_attempt: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The attempt */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Attempt"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly take_break: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["TakeBreak"];
            };
        };
        readonly responses: {
            /** @description The attempt, on a break, or as it stands for a repeated request */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptStatus"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The PNP document of the attempt grants its candidate no breaks, the tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `breaks_not_granted`, `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The breaks of the attempt have taken the time the delivery allows them, or the attempt is suspended by a client or the kernel, or completed: `breaks_used_up`, `attempt_suspended`, `attempt_not_in_progress` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly issue_candidate_session_token: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Accepted as on every action; a repeat issues a new token */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: {
            readonly content: {
                readonly "application/json": components["schemas"]["IssueCandidateSessionToken"];
            };
        };
        readonly responses: {
            /** @description A new candidate session token for the attempt */
            readonly 201: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CandidateSessionToken"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A body is sent and is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body or the idempotency key is invalid, or the key was used for a different request: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly revoke_candidate_session_tokens: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The attempt's candidate session tokens are revoked */
            readonly 204: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly end_attempt: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The attempt, completed */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptStatus"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is suspended or completed, the minimum time of the test, its part, or, in a part navigated in linear mode, a section or the item has not passed, the delivery's end waits for every answer and an item is not answered, or the attempt awaits a stage of an adaptive section or the opening of a test part: `attempt_suspended`, `attempt_not_in_progress`, `minimum_time_not_elapsed`, `items_unanswered`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_candidate_file: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The candidate file */
                readonly file: components["schemas"]["FileId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The file, as a download */
            readonly 200: {
                headers: {
                    /** @description `attachment` */
                    readonly "Content-Disposition"?: string;
                    /** @description `sandbox` */
                    readonly "Content-Security-Policy"?: string;
                    /** @description `nosniff` */
                    readonly "X-Content-Type-Options"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "*/*": unknown;
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, no file of the attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is suspended: `attempt_suspended` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_current_item: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The current item */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ItemView"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly save_comment: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The item's key, as the item view gives it */
                readonly item_key: string;
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["SaveComment"];
            };
        };
        readonly responses: {
            /** @description The comment is saved, or was saved before */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SavedResponses"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The revision is not current, the item is not presented, its session control allows no comment, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `comment_not_allowed`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly upload_file: {
        readonly parameters: {
            readonly query: {
                /**
                 * @description The identifier of the response the upload or drawing interaction is
                 *     bound to.
                 */
                readonly response: string;
                /**
                 * @description An identifier the sender chooses for the upload, from 1 to 255
                 *     characters, as for a save.
                 */
                readonly save: string;
                /** @description The revision of the item session the upload is based on. */
                readonly revision: number;
                /**
                 * @description The file's name, as the candidate's device gives it, from 1 to 255
                 *     characters.
                 */
                readonly name?: string;
            };
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The item's key, as the item view gives it */
                readonly item_key: string;
            };
            readonly cookie?: never;
        };
        /** @description The file, at most 20 MB, declared in its media type */
        readonly requestBody: {
            readonly content: {
                readonly "*/*": readonly number[];
            };
        };
        readonly responses: {
            /** @description The upload is recorded, or was recorded before */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SavedResponses"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The revision is not current, the item is not presented or is closed, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than 20 MB: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not declared in a media type: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A query parameter is invalid, or the interaction bound to the response does not accept the file's media type: `invalid_request`, `invalid_response` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly play_media: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The item's key, as the item view gives it */
                readonly item_key: string;
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["PlayMedia"];
            };
        };
        readonly responses: {
            /** @description The play is counted, or was counted before */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SavedResponses"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The revision is not current, the item is not presented or is closed, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid, the response is bound to no media interaction, or its plays are exhausted: `invalid_request`, `invalid_response` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly save_responses: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The item's key, as the item view gives it */
                readonly item_key: string;
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["SaveResponses"];
            };
        };
        readonly responses: {
            /** @description The save is recorded, or was recorded before */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SavedResponses"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The revision is not current, the item is not presented or is closed, its answer is final, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `answer_final`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid, or a response is one the item cannot accept: `invalid_request`, `invalid_response` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly submit_item: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The item's key, as the item view gives it */
                readonly item_key: string;
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["SubmitItem"];
            };
        };
        readonly responses: {
            /** @description The item after its submission */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SubmittedItem"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, an identifier of another type, or no item the attempt presents: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The revision is not current, the item is not presented or is closed, as when its attempts are exhausted, its answer is final, the test part submits its items together, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_revision`, `item_not_open`, `answer_final`, `simultaneous_submission`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid, or the responses do not end the attempt: a response breaks a constraint of its interaction where responses are validated, an item that may not be skipped has none, or `interaction` names no end-attempt interaction: `invalid_request`, `invalid_response` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly move_candidate: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["MoveCandidate"];
            };
        };
        readonly responses: {
            /** @description The item moved to, or the attempt a move out of the last test part completed or that awaits a stage of an adaptive section */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["MoveOutcome"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The stated position is not current, the move is not available, or leaves a timed unit before its minimum time has passed, or ends a test part while the delivery's end waits for every answer and an item is not answered, or the attempt is suspended or completed, or the attempt awaits a stage of an adaptive section or the opening of a test part: `stale_position`, `move_not_available`, `minimum_time_not_elapsed`, `items_unanswered`, `attempt_suspended`, `attempt_not_in_progress`, `awaiting_stage`, `awaiting_opening` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid, or the move submits the item left, as one does in a linear test part with individual submission, and a response breaks a constraint of its interaction where responses are validated: `invalid_request`, `invalid_response` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_result: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The result */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptResult"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, an identifier of another type, or an attempt not completed: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_result_item: {
        readonly parameters: {
            readonly query: {
                /**
                 * @description The QTI view: `author`, `proctor`, `scorer`, `testConstructor`, or
                 *     `tutor`.
                 */
                readonly view: components["schemas"]["RoleView"];
            };
            readonly header?: never;
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The item's key, as the result names it */
                readonly item_key: string;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The item in the view */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ResultItemView"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, an identifier of another type, an attempt not completed, or no such item in its result: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The view is missing, or is not one of a role other than the candidate: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_result_revision: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
                /** @description The revision's number, counted from 1 */
                readonly revision: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The result as of the revision */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptResult"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt or revision, an identifier of another type, or an attempt not completed: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly supply_external_scores: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["SupplyScores"];
            };
        };
        readonly responses: {
            /** @description The result, as of the revision recording the scores, or as it is for a repeated request */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptResult"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, an identifier of another type, or an attempt not completed: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A member of the body or the idempotency key is invalid, and no score is taken: a key names no item of the result, an outcome is not externally scored or is named twice, or a value is not of its type, is NULL for an item's outcome, or lies outside its range: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly resume_attempt: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The attempt, in progress, or as it stands for a repeated request */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Attempt"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is in progress, or completed: `attempt_not_suspended`, `attempt_not_in_progress` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The idempotency key is invalid or was used for a different request: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly return_from_break: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["ReturnFromBreak"];
            };
        };
        readonly responses: {
            /** @description The attempt, in progress, or as it stands where the break had ended */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptStatus"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is suspended by a client or the kernel, or completed: `attempt_suspended`, `attempt_not_in_progress` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_attempt_review: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The review */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptReview"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is not completed: `attempt_not_completed` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly set_attempt_review_policy: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The attempt, completed */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["AttemptReviewPolicy"];
            };
        };
        readonly responses: {
            /** @description The attempt's review policy is the one given */
            readonly 204: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is not completed: `attempt_not_completed` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_attempt_state: {
        readonly parameters: {
            readonly query?: {
                /** @description The `version` of the state the request last saw. */
                readonly seen?: number;
                /**
                 * @description How many seconds to wait for the state to change from `seen`, up to
                 *     55; the request returns at once when omitted or 0.
                 */
                readonly wait?: number;
            };
            readonly header?: never;
            readonly path: {
                /** @description The attempt the candidate session token is for */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The attempt's state */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AttemptStatus"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the attempt of the candidate session token, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description `seen` or `wait` is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly suspend_attempt: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: {
            readonly content: {
                readonly "application/json": components["schemas"]["SuspendAttempt"];
            };
        };
        readonly responses: {
            /** @description The attempt, suspended, or as it stands for a repeated request */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Attempt"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is suspended already, but for a break of its candidate, or completed: `attempt_suspended`, `attempt_not_in_progress` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A body is sent and is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body or the idempotency key is invalid, or the key was used for a different request: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly terminate_attempt: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The attempt, completed, or as it stands for a repeated request */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Attempt"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is completed: `attempt_not_in_progress` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The idempotency key is invalid or was used for a different request: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly grant_time: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["GrantTime"];
            };
        };
        readonly responses: {
            /** @description The attempt, with the time it now has left, or as it stands for a repeated request */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Attempt"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The attempt is completed, or the candidate has no time in the unit any more: `attempt_not_in_progress`, `timed_unit_ended` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body or the idempotency key is invalid, or the unit is no timed unit of the test with a maximum time, or its time would end past the end of the year 9999: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_attempt_trail: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
            };
            readonly header?: never;
            readonly path: {
                /** @description The attempt */
                readonly attempt: components["schemas"]["AttemptId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the trail */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_TrailEntry"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such attempt, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit or cursor is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_candidate_session: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The candidate session */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CandidateSession"];
                };
            };
            /** @description No valid candidate session token: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant of the candidate session token is suspended, or the attempt is open in a delivery taken in Safe Exam Browser and the request carries not the hashes of its keys, which suspends an attempt in progress: `tenant_suspended`, `safe_exam_browser_required` */
            readonly 403: {
                headers: {
                    /** @description For `tenant_suspended`, the `Bearer` challenge of RFC 6750, section 3, whose realm is `candidate_session_token` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_content: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
                /**
                 * @description Only the content objects of these identifiers, up to 100 separated by
                 *     commas; one of an object the tenant does not have finds nothing.
                 */
                readonly ids?: string;
                /** @description Only content objects of this kind. */
                readonly kind?: components["schemas"]["ContentKind"];
                /** @description Only the content object with this QTI identifier, of each kind. */
                readonly qti_identifier?: string;
                /**
                 * @description Only content objects whose latest version's title contains this
                 *     text, compared without regard to case.
                 */
                readonly title?: string;
                /**
                 * @description Only items whose latest version holds an interaction of at least one
                 *     of these kinds, up to 30 separated by commas, each as the list gives
                 *     it, such as `qti-choice-interaction,qti-order-interaction`.
                 */
                readonly interactions?: string;
                /**
                 * @description Only items whose latest version holds an interaction of none of these
                 *     kinds, given as those of `interactions` are.
                 */
                readonly interactions_except?: string;
                /**
                 * @description Only items of this topic, compared without regard to case or to
                 *     white space around it.
                 */
                readonly topic?: string;
                /** @description Which content object leads; the one created first when omitted. */
                readonly order?: "oldest_first" | "newest_first";
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the tenant's content objects */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_ContentSummary"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit, cursor, identifiers, kind, QTI identifier, interactions, or order is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_content_references: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
            };
            readonly header?: never;
            readonly path: {
                /** @description The identifier of an item, a test, a section, or a stimulus */
                readonly content: string;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the content objects that refer to it */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_ReferringContent"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such content object, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit or cursor is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_request_credential: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The API credential of the request */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["RequestCredential"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential's tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential` */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_deliveries: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
                /** @description Only deliveries in this state. */
                readonly state?: components["schemas"]["DeliveryState"];
                /** @description Only deliveries of a version of this test. */
                readonly test?: components["schemas"]["TestId"];
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the tenant's deliveries */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_Delivery"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit, cursor, state, or test is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_delivery: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["CreateDelivery"];
            };
        };
        readonly responses: {
            /** @description The delivery created, or created by the first request with the idempotency key */
            readonly 201: {
                headers: {
                    /** @description The path of the delivery */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Delivery"];
                };
            };
            /** @description The body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Members of the body or the idempotency key are invalid, `ends_at` is not in the future, the test version does not exist, it uses a feature the kernel does not deliver, a CAT engine or token endpoint is at an address the kernel does not call, or the item pool an engine reports differs from its section's: `invalid_request`, `idempotency_key_reused`, `content_not_deliverable`, `cat_engine_refused`, `item_pool_mismatch` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A CAT engine or its token endpoint could not be reached, or did not create or report a section: `cat_engine_failed` */
            readonly 502: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_delivery: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The delivery */
            readonly 200: {
                headers: {
                    /** @description The entity tag of what a change of the delivery changes */
                    readonly ETag?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Delivery"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly delete_delivery: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The deletion is accepted; the event `delivery.removed` marks its end */
            readonly 202: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description An attempt of the delivery is open: `delivery_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly update_delivery: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /**
                 * @description The `ETag` of the resource as the client read it, from its `GET` or
                 *     its last change: the change is refused with `precondition_failed`
                 *     when another has changed it since.
                 */
                readonly "If-Match": string | null;
            };
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/merge-patch+json": components["schemas"]["UpdateDelivery"];
            };
        };
        readonly responses: {
            /** @description The delivery, changed */
            readonly 200: {
                headers: {
                    /** @description The entity tag of what a change of the delivery changes */
                    readonly ETag?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Delivery"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The request changes the end or the keys of a closed delivery, or the schedule of one an attempt of which has started: `delivery_closed`, `attempt_started` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The delivery was changed since it was read, as `If-Match` names it: `precondition_failed` */
            readonly 412: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/merge-patch+json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    /** @description `application/merge-patch+json`, the patch format the endpoint takes */
                    readonly "Accept-Patch"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A member of the body is invalid, `ends_at` is not in the future, the schedule does not fit the test's parts, or the body names what cannot change: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The request has no `If-Match`: `precondition_required` */
            readonly 428: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_attempts: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
                /** @description Only the attempts of this candidate. */
                readonly candidate?: string;
                /** @description Only attempts in this state. */
                readonly state?: components["schemas"]["AttemptState"];
            };
            readonly header?: never;
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the delivery's attempts */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_AttemptSummary"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit, cursor, candidate, or state is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly start_attempt: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request start nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["StartAttempt"];
            };
        };
        readonly responses: {
            /** @description The candidate's open attempt, or the attempt the first request with the idempotency key started, with a new candidate session token */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["StartedAttempt"];
                };
            };
            /** @description The attempt started, with a candidate session token */
            readonly 201: {
                headers: {
                    /** @description The path of the attempt */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["StartedAttempt"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The delivery is closed and the candidate has no open attempt in it: `delivery_closed` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body or the idempotency key is invalid, a context value is not one of a variable the test declares, additional seconds name a unit the test does not hold, or the PNP document violates its profile or declares a time multiplier below 1, one not finite, or negative fixed minutes: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly close_delivery: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The delivery, closed */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Delivery"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The idempotency key is invalid or was used for a different request: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly rescore_delivery: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["RescoreDelivery"];
            };
        };
        readonly responses: {
            /** @description The rescoring is accepted: the delivery, with its progress */
            readonly 202: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Delivery"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A member of the body or the idempotency key is invalid: the item is not one the delivery's test pins, it has no such version, that version is the one the delivery delivers, or it declares its response variables or externally scored outcomes otherwise, binds no portable custom interaction to a response the delivered version binds one to, or refers to a stimulus the test version does not pin: `invalid_request`, `idempotency_key_reused`; or the version uses a feature the kernel does not deliver: `content_not_deliverable` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_results: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
                /** @description Only the results of this candidate's attempts. */
                readonly candidate?: string;
                /**
                 * @description Only the results of these attempts, at most 100 identifiers separated
                 *     by commas; one that names no completed attempt of the delivery has
                 *     none.
                 */
                readonly attempts?: string;
                /** @description Only results with this status. */
                readonly status?: components["schemas"]["ResultStatus"];
                /**
                 * @description Whether each result holds its `items`, as it does unless this is
                 *     `false`: a client that needs none of them reads far less without.
                 */
                readonly items?: boolean;
            };
            readonly header?: never;
            readonly path: {
                /** @description The delivery */
                readonly delivery: components["schemas"]["DeliveryId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the delivery's results */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_AttemptResult"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such delivery, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit, cursor, candidate, attempts, status, or items is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly erase_candidate: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions. Once the erasure's data is removed, the key is forgotten */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["EraseCandidate"];
            };
        };
        readonly responses: {
            /** @description The erasure is accepted, or was by the first request with the idempotency key; the event `candidate.removed` naming it marks its end */
            readonly 202: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Erasure"];
                };
            };
            /** @description The body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body or the idempotency key is invalid: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_events: {
        readonly parameters: {
            readonly query?: {
                /**
                 * @description The position of the last event read; the log's beginning when
                 *     omitted.
                 */
                readonly after?: string;
                /**
                 * @description The event types wanted, separated by commas; every type when
                 *     omitted.
                 */
                readonly types?: string;
                /** @description At most this many events, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /**
                 * @description How many seconds to wait, up to 55, when no event follows the
                 *     position; the request returns at once when omitted or 0.
                 */
                readonly wait?: number;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The events after the position */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["EventPage"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Events after the position are deleted; `position` is the one to read after once the resources are read again: `position_expired` */
            readonly 410: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A parameter is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly export_content: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["ExportContent"];
            };
        };
        readonly responses: {
            /** @description The content package */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/zip": readonly number[];
                };
            };
            /** @description The body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body names a version the tenant lacks, content whose roots hold different files at one path, content whose files exceed the 128 MiB an import takes, whose package would be longer than those 128 MiB, or whose documents take more memory than an import may: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_file: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The candidate file */
                readonly file: components["schemas"]["FileId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The file, as a download */
            readonly 200: {
                headers: {
                    /** @description `attachment` */
                    readonly "Content-Disposition"?: string;
                    /** @description `sandbox` */
                    readonly "Content-Security-Policy"?: string;
                    /** @description `nosniff` */
                    readonly "X-Content-Type-Options"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "*/*": unknown;
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such file, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_item: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        /** @description The item's QTI 3.0.1 document */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The item created, or created by the first request with the idempotency key */
            readonly 201: {
                headers: {
                    /** @description The path of the item */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Item"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The item the first request with the idempotency key created was deleted since: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path or the QTI identifier is in use: `path_in_use`, `qti_identifier_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, idempotency key, or document is invalid: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_item: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The item */
                readonly item: components["schemas"]["ItemId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The item, as of its latest version */
            readonly 200: {
                headers: {
                    /** @description The entity tag of what a change of the item changes */
                    readonly ETag?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Item"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such item, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly delete_item: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The item */
                readonly item: components["schemas"]["ItemId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The item was deleted */
            readonly 204: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such item, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A delivery or a test version references a version of the item, which `referenced_by` names: `content_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly update_item: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /**
                 * @description The `ETag` of the resource as the client read it, from its `GET` or
                 *     its last change: the change is refused with `precondition_failed`
                 *     when another has changed it since.
                 */
                readonly "If-Match": string | null;
            };
            readonly path: {
                /** @description The item */
                readonly item: components["schemas"]["ItemId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/merge-patch+json": components["schemas"]["UpdateItem"];
            };
        };
        readonly responses: {
            /** @description The item, changed */
            readonly 200: {
                headers: {
                    /** @description The entity tag of what a change of the item changes */
                    readonly ETag?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Item"];
                };
            };
            /** @description The path cannot be decoded, or the body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such item, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The item was changed since it was read, as `If-Match` names it: `precondition_failed` */
            readonly 412: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/merge-patch+json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    /** @description `application/merge-patch+json`, the patch format the endpoint takes */
                    readonly "Accept-Patch"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The topic is invalid, or the body names what cannot change: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The request has no `If-Match`: `precondition_required` */
            readonly 428: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_item_version: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The item */
                readonly item: components["schemas"]["ItemId"];
            };
            readonly cookie?: never;
        };
        /** @description The item's QTI 3.0.1 document */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The item as of the version that the request, or the first request with the idempotency key, created */
            readonly 201: {
                headers: {
                    /** @description The path of the item */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Item"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such item, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path holds another content object or an asset: `path_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, idempotency key, or document is invalid, or the document declares another QTI identifier: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_item_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The item */
                readonly item: components["schemas"]["ItemId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's QTI document */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/xml": string;
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such item or item version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly describe_item_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The item */
                readonly item: components["schemas"]["ItemId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's description */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ContentDescription"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such item or item version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_openapi_description: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The OpenAPI 3.1 description of the API */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": unknown;
                };
            };
        };
    };
    readonly import_package: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        /** @description A QTI 3.0 content package */
        readonly requestBody: {
            readonly content: {
                readonly "application/zip": readonly number[];
            };
        };
        readonly responses: {
            /** @description What the import created, or what the first request with the idempotency key created */
            readonly 201: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Import"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/zip`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The package or the idempotency key is invalid: `invalid_content`, `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_root: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: {
            readonly content: {
                readonly "application/json": components["schemas"]["CreateRoot"];
            };
        };
        readonly responses: {
            /** @description The root created, or created by the first request with the idempotency key, without the items and sections deleted since */
            readonly 201: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Root"];
                };
            };
            /** @description The body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A body is sent and is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is invalid or names an item or a section version the tenant lacks, or the idempotency key is invalid or was used for a different request: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_root_file: {
        readonly parameters: {
            readonly query: {
                /** @description The file's path within the root. */
                readonly path: string;
            };
            readonly header?: never;
            readonly path: {
                /** @description The root */
                readonly root: components["schemas"]["RootId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The file */
            readonly 200: {
                headers: {
                    /** @description With a part or an asset: `sandbox`, so that one opened as a page runs in an opaque origin */
                    readonly "Content-Security-Policy"?: string;
                    /** @description With a part or an asset: `nosniff` */
                    readonly "X-Content-Type-Options"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/xml": string;
                    readonly "*/*": unknown;
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such root, an identifier of another type, or nothing at the path: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path is missing: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_section: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        /** @description The section document, in QTI 3.0.1 */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The section created, or created by the first request with the idempotency key */
            readonly 201: {
                headers: {
                    /** @description The path of the section */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Section"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The section the first request with the idempotency key created was deleted since: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path or the QTI identifier is in use: `path_in_use`, `qti_identifier_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, idempotency key, or document is invalid: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_section: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The section */
                readonly section: components["schemas"]["SectionId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The section, as of its latest version */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Section"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such section, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly delete_section: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The section */
                readonly section: components["schemas"]["SectionId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The section was deleted */
            readonly 204: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such section, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A delivery or a test version references a version of the section, which `referenced_by` names: `content_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_section_version: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The section */
                readonly section: components["schemas"]["SectionId"];
            };
            readonly cookie?: never;
        };
        /** @description The section document, in QTI 3.0.1 */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The section as of the version that the request, or the first request with the idempotency key, created */
            readonly 201: {
                headers: {
                    /** @description The path of the section */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Section"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such section, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path holds another content object or an asset: `path_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, idempotency key, or document is invalid, or the document declares another QTI identifier: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_section_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The section */
                readonly section: components["schemas"]["SectionId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's QTI document */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/xml": string;
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such section or section version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly describe_section_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The section */
                readonly section: components["schemas"]["SectionId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's description */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ContentDescription"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such section or section version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_stimulus: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        /** @description The stimulus's QTI 3.0.1 document */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The stimulus created, or created by the first request with the idempotency key */
            readonly 201: {
                headers: {
                    /** @description The path of the stimulus */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Stimulus"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The stimulus the first request with the idempotency key created was deleted since: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path or the QTI identifier is in use: `path_in_use`, `qti_identifier_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, idempotency key, or document is invalid: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_stimulus: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The stimulus */
                readonly stimulus: components["schemas"]["StimulusId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The stimulus, as of its latest version */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Stimulus"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such stimulus, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly delete_stimulus: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The stimulus */
                readonly stimulus: components["schemas"]["StimulusId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The stimulus was deleted */
            readonly 204: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such stimulus, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A delivery or a test version references a version of the stimulus, which `referenced_by` names: `content_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_stimulus_version: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The stimulus */
                readonly stimulus: components["schemas"]["StimulusId"];
            };
            readonly cookie?: never;
        };
        /** @description The stimulus's QTI 3.0.1 document */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The stimulus as of the version that the request, or the first request with the idempotency key, created */
            readonly 201: {
                headers: {
                    /** @description The path of the stimulus */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Stimulus"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such stimulus, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path holds another content object or an asset: `path_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, idempotency key, or document is invalid, or the document declares another QTI identifier: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_stimulus_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The stimulus */
                readonly stimulus: components["schemas"]["StimulusId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's QTI document */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/xml": string;
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such stimulus or stimulus version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly describe_stimulus_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The stimulus */
                readonly stimulus: components["schemas"]["StimulusId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's description */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ContentDescription"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such stimulus or stimulus version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_tenants: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the tenants */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_Tenant"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit or cursor is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_tenant: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["CreateTenant"];
            };
        };
        readonly responses: {
            /** @description The tenant created, or created by the first request with the idempotency key */
            readonly 201: {
                headers: {
                    /** @description The path of the tenant */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Tenant"];
                };
            };
            /** @description The body is not JSON: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Members of the body or the idempotency key are invalid, or the database is not configured: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_tenant: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The tenant */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Tenant"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_credentials: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
            };
            readonly header?: never;
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the tenant's API credentials */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_ApiCredential"];
                };
            };
            /** @description The path or the query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit or cursor is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly issue_credential: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request issue nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                readonly "application/json": components["schemas"]["IssueCredential"];
            };
        };
        readonly responses: {
            /** @description The credential issued, with its secret; or the one the first request with the idempotency key issued, without it */
            readonly 201: {
                headers: {
                    /** @description The path of the credential */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["IssuedCredential"];
                };
            };
            /** @description The path or the body cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/json`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Members of the body or the idempotency key are invalid, or the expiry time has passed: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_credential: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
                /** @description The API credential */
                readonly credential: components["schemas"]["CredentialId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The API credential */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ApiCredential"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant or credential, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly revoke_credential: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
                /** @description The API credential */
                readonly credential: components["schemas"]["CredentialId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The API credential, revoked */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ApiCredential"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant or credential, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The idempotency key is invalid: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly reinstate_tenant: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The tenant, active */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Tenant"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant is being deleted: `tenant_deleting` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The idempotency key is invalid: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly suspend_tenant: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: {
                /** @description Makes a repeated request act on nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The tenant, suspended */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Tenant"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant is being deleted: `tenant_deleting` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The idempotency key is invalid: `invalid_request`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_tenant_usage: {
        readonly parameters: {
            readonly query: {
                /**
                 * @description The month in UTC, as `2026-11`: one that has begun, and whose first
                 *     day lies at most 89 days back.
                 * @example 2026-11
                 */
                readonly month: string;
            };
            readonly header?: never;
            readonly path: {
                /** @description The tenant */
                readonly tenant: components["schemas"]["TenantId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The use of the tenant */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["TenantUsage"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description Not the operator credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such tenant, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The tenant is being deleted: `tenant_deleting` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The month is missing or not one that can be read: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_test: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        /** @description The test's QTI 3.0.1 document */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The test created, or created by the first request with the idempotency key, with what it pins */
            readonly 201: {
                headers: {
                    /** @description The path of the test */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Test"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The test the first request with the idempotency key created was deleted since: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path or the QTI identifier is in use: `path_in_use`, `qti_identifier_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, idempotency key, or document is invalid, or a reference resolves to nothing: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_test: {
        readonly parameters: {
            readonly query?: {
                /**
                 * @description The number of the version to give the test as of, rather than its
                 *     latest.
                 */
                readonly version?: number;
            };
            readonly header?: never;
            readonly path: {
                /** @description The test */
                readonly test: components["schemas"]["TestId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The test, as of the version, with the versions of its items, sections, and stimuli it pins */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Test"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such test or test version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The version is no whole number from 1: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly delete_test: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The test */
                readonly test: components["schemas"]["TestId"];
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The test was deleted */
            readonly 204: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content?: never;
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such test, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description A delivery delivers a version of the test, which `referenced_by` names: `content_in_use` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly create_test_version: {
        readonly parameters: {
            readonly query: {
                /** @description The root it is placed in. */
                readonly root: components["schemas"]["RootId"];
                /** @description Its path within the root, in canonical form. */
                readonly path: string;
                /**
                 * @description The number of the version the document was written from. Once the test
                 *     has a later one, the request is refused.
                 */
                readonly follows?: number;
            };
            readonly header?: {
                /** @description Makes a repeated request create nothing; see the API conventions */
                readonly "Idempotency-Key"?: string;
            };
            readonly path: {
                /** @description The test */
                readonly test: components["schemas"]["TestId"];
            };
            readonly cookie?: never;
        };
        /** @description The test's QTI 3.0.1 document */
        readonly requestBody: {
            readonly content: {
                readonly "application/xml": string;
            };
        };
        readonly responses: {
            /** @description The test as of the version that the request, or the first request with the idempotency key, created, with what it pins */
            readonly 201: {
                headers: {
                    /** @description The path of the test */
                    readonly Location?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Test"];
                };
            };
            /** @description The path or query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such test, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The path holds another content object or an asset: `path_in_use`; or the test has a later version than the one `follows` names: `stale_version` */
            readonly 409: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is longer than the endpoint accepts, which the API conventions give: `body_too_large` */
            readonly 413: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The body is not `application/xml`: `unsupported_media_type` */
            readonly 415: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The root, path, `follows`, idempotency key, or document is invalid, the document declares another QTI identifier, or a reference resolves to nothing: `invalid_request`, `invalid_content`, `idempotency_key_reused` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description As for every endpoint; or the kernel instance was at work on other content for 10 seconds: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_test_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The test */
                readonly test: components["schemas"]["TestId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's QTI document */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/xml": string;
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such test or test version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly describe_test_version: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path: {
                /** @description The test */
                readonly test: components["schemas"]["TestId"];
                /** @description The version's number, counted from 1 */
                readonly version: number;
            };
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description The version's description */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ContentDescription"];
                };
            };
            /** @description The path cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No such test or test version, or an identifier of another type: `not_found` */
            readonly 404: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_topics: {
        readonly parameters: {
            readonly query?: {
                /** @description The number of resources on the page, from 1 to 100; 100 when omitted. */
                readonly limit?: number;
                /** @description The `next_cursor` of the previous page; the first page when omitted. */
                readonly cursor?: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description A page of the topics */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Page_Topic"];
                };
            };
            /** @description The query cannot be decoded: `malformed_request` */
            readonly 400: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description No valid API credential: `unauthenticated` */
            readonly 401: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3: its realm names the credential the endpoint takes, and its error is `invalid_token` when the request carried a bearer token */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The credential lacks the scope the operation's security requirement names: `missing_scope`; or its tenant is suspended: `tenant_suspended` */
            readonly 403: {
                headers: {
                    /** @description The `Bearer` challenge of RFC 6750, section 3, whose realm is `api_credential`; for `missing_scope`, its error is `insufficient_scope` and its scope the one the operation needs */
                    readonly "WWW-Authenticate"?: string;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The limit or cursor is invalid: `invalid_request` */
            readonly 422: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel failed; the request may be repeated: `internal_error` */
            readonly 500: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
            /** @description The kernel instance cannot tell whether the tenant is suspended, did not record within 15 minutes what the request stored, or the database did not answer in time; the request may be repeated: `temporarily_unavailable` */
            readonly 503: {
                headers: {
                    /** @description The seconds after which to repeat the request */
                    readonly "Retry-After"?: number;
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/problem+json": components["schemas"]["Problem"];
                };
            };
        };
    };
}

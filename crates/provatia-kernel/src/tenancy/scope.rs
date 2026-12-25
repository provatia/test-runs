//! Scopes: what an API credential allows.

provatia_api::named_values! {
    /// One permission an API credential may carry; the API conventions list
    /// the operations each grants.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Scope("a scope", "A scope of an API credential.") {
        /// Retrieving, listing, describing, and exporting content.
        ContentRead = "content:read",
        /// Creating, updating, importing, and deleting content.
        ContentWrite = "content:write",
        /// Retrieving and listing deliveries.
        DeliveriesRead = "deliveries:read",
        /// Creating, updating, closing, rescoring, and deleting deliveries, and
        /// setting an attempt's own review policy.
        DeliveriesWrite = "deliveries:write",
        /// Observing attempts, with their PNP documents, and reading activity
        /// trails.
        AttemptsRead = "attempts:read",
        /// Starting attempts, issuing and revoking candidate session tokens,
        /// suspending, resuming, granting time, terminating, and erasing
        /// candidates.
        AttemptsWrite = "attempts:write",
        /// Reading results, with their PNP documents, revisions, and role
        /// views, and candidate files.
        ResultsRead = "results:read",
        /// Supplying external scores.
        ResultsScore = "results:score",
        /// Reading the event log.
        EventsRead = "events:read",
    }
}

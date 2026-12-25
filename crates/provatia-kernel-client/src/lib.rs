#![doc = include_str!("../README.md")]

mod client;
mod connection;
mod error;
mod identifiers;

pub use client::{
    ANY_TAG, AdaptiveSectionDescription, Attempt, AttemptQuery, AttemptResult, AttemptState,
    BaseType, Break, CandidateSessionToken, Cardinality, CatEngineCredentials, Client,
    CompanionMaterialDescription, CompanionMaterialKind, ContentDescription, ContentKind,
    ContentObject, ContentOrder, ContentQuery, ContentSummary, ContextVariableDescription,
    CreateDelivery, Delivery, DeliveryEnd, DeliveryQuery, DeliveryState, Download, EarlierTokens,
    Erasure, Event, EventActor, EventPage, EventQuery, EventResource, EventState, EventType,
    EventWait, ExportContent, ExportedItem, ExternalScored, HttpClient, Import, ItemProcessing,
    ItemToPlace, ItemVersion, KeyFault, LeftOut, LeftOutReason, ListQuery, MisfitRuleDescription,
    NavigationMode, OutcomeDescription, OutcomeScore, PartStructure, PinnedItem, PlacedItem,
    PlacedSection, PresentedStimulus, QtiValue, RecordedItem, ReferringContent, RemainingTime,
    RequestCredential, RescoringProgress, ResultItem, ResultQuery, ResultStatus, ReviewPolicy,
    RevisionReason, Root, SafeExamBrowserKeys, ScheduledPart, Scope, ScoredItem, SectionStructure,
    SectionToPlace, StartAttempt, StartedAttempt, SubmissionMode, SupplyScores, SuspensionReason,
    Tagged, TestQuery, TestStructure, TestSummary, TimeLimits, Topic, TrailActor, TrailEntry,
    TrailKind, UnmatchedKeyDescription, UpdateDelivery, VendorExtensionDescription,
};
pub use connection::{ApiCredential, ApiCredentialError, KernelUrl, KernelUrlError};
pub use error::{
    PinningTestVersion, Problem, ProblemCode, ProblemEntry, ReferencedBy, RequestError,
};
pub use identifiers::{
    AttemptId, CandidateId, ContentIdentifier, CredentialId, Cursor, DeliveryId, ErasureId,
    EventPosition, FileId, ItemId, Page, QtiIdentifier, ResourceId, RootId, SectionId, StimulusId,
    TenantId, TestId,
};

#![doc = include_str!("../README.md")]

mod client;
mod connection;
mod error;
mod identifiers;

pub use client::{
    ANY_TAG, AdaptiveSectionDescription, Attempt, AttemptQuery, AttemptResult, AttemptState,
    BaseType, Break, CandidateSessionToken, Cardinality, CatEngineCredentials, Client,
    CompanionMaterialDescription, CompanionMaterialKind, ContentDescription, ContentDifference,
    ContentDifferenceKind, ContentKind, ContentObject, ContentOrder, ContentQuery, ContentSummary,
    ContextVariableDescription, CorrectedContent, CorrectedScoring, CreateDelivery, Delivery,
    DeliveryEnd, DeliveryOfItem, DeliveryQuery, DeliveryState, DescribedItem, Download,
    EarlierTokens, Erasure, Event, EventActor, EventPage, EventQuery, EventResource, EventState,
    EventType, EventWait, ExportContent, ExportedItem, ExternalScored, HttpClient, Import,
    ItemAnswer, ItemProcessing, ItemToPlace, ItemVersion, KeyFault, LeftOut, LeftOutReason,
    ListQuery, MisfitRuleDescription, NavigationMode, OutcomeDescription, OutcomeScore,
    PartStructure, PinnedItem, PlacedItem, PlacedSection, PresentedStimulus, QtiValue,
    RecordedItem, ReferringContent, ReferringSection, RemainingTime, RequestCredential, Rescoring,
    RescoringProgress, ResultItem, ResultQuery, ResultStatus, ReviewPolicy, RevisionChange,
    RevisionReason, RoleView, Root, SafeExamBrowserKeys, ScheduledPart, Scope, ScoredItem,
    ScoredOutcome, SectionStructure, SectionToPlace, StartAttempt, StartedAttempt, SubmissionMode,
    SupplyScores, SuspensionReason, Tagged, TestQuery, TestStructure, TestSummary, TimeLimits,
    Topic, TrailActor, TrailEntry, TrailKind, UnmatchedKeyDescription, UpdateDelivery,
    VendorExtensionDescription,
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

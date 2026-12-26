//! The test versions that a request for an attempt can go on with. Which one
//! it needs shows only in its transaction. Where that one is not at hand, the
//! request gives the transaction up, with its connection and its locks, waits
//! until the version is read, and begins its work again. So a crowd at large
//! tests, which are read one after the other, leaves the connections of its
//! instance, and the rows of its deliveries, to everybody else.

use std::sync::Arc;

use super::cache::ContentCache;
use super::cached_test::CachedTest;
use super::test_content::{self, Replacements, Source};
use crate::api::problem::ApiError;
use crate::id::{TenantId, TestId};

/// A version of a test, with the replacements it is needed with.
#[derive(Debug, PartialEq)]
pub(crate) struct Needed {
    test: (TestId, i32),
    replacements: Replacements,
}

/// Why the work of a request stopped in its transaction.
#[derive(Debug)]
pub(crate) enum Halt {
    /// It begins again once this test version is read.
    Unread(Box<Needed>),
    /// It is refused.
    Refused(ApiError),
}

impl<E: Into<ApiError>> From<E> for Halt {
    fn from(error: E) -> Self {
        Self::Refused(error.into())
    }
}

/// The test versions at hand to one request of a tenant.
pub(crate) struct TestsAtHand<'a> {
    pub(crate) cache: &'a Arc<ContentCache>,
    pub(crate) tenant: TenantId,
    /// The one last read for the request. A cache that keeps another large
    /// one may give it up at once, and a request that looked for it there
    /// would read it again and again.
    read: Option<(Needed, Arc<CachedTest>)>,
}

impl<'a> TestsAtHand<'a> {
    pub(crate) fn new(cache: &'a Arc<ContentCache>, tenant: TenantId) -> Self {
        Self {
            cache,
            tenant,
            read: None,
        }
    }

    /// The version `test` with `replacements`.
    ///
    /// # Errors
    ///
    /// Halts the work where it is not at hand.
    pub(crate) fn get(
        &self,
        test: (TestId, i32),
        replacements: &Replacements,
    ) -> Result<Arc<CachedTest>, Halt> {
        let needed = Needed {
            test,
            replacements: replacements.clone(),
        };
        match &self.read {
            Some((read, content)) if *read == needed => Ok(Arc::clone(content)),
            _ => self
                .cache
                .kept_test(self.tenant, test, replacements)
                .ok_or_else(|| Halt::Unread(Box::new(needed))),
        }
    }

    /// Reads from `source` the test version for want of which the work came
    /// to `halt`.
    ///
    /// # Errors
    ///
    /// Returns the refusal of the work, or that of the reading, for which no
    /// room came.
    pub(crate) async fn read(&mut self, halt: Halt, source: Source<'_>) -> Result<(), ApiError> {
        let needed = match halt {
            Halt::Unread(needed) => *needed,
            Halt::Refused(problem) => return Err(problem),
        };
        let of = (self.cache.as_ref(), self.tenant);
        let content = test_content::read(source, of, needed.test, &needed.replacements).await?;
        self.read = Some((needed, content));
        Ok(())
    }
}

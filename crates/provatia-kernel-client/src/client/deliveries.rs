//! Deliveries, from their creation to their deletion.

use reqwest::header::{CONTENT_TYPE, IF_MATCH};
use serde::Serialize;

use super::{Client, MAX_ATTEMPT_PAGE_BYTES, MAX_BODY_BYTES, MERGE_PATCH_MEDIA_TYPE, Tagged};
use crate::error::RequestError;
use crate::identifiers::Cursor;
use crate::lists::{ListOrder, ListQuery, Page};
use crate::messages::{
    Annulment, CorrectedContent, CreateDelivery, Delivery, DeliveryId, DeliveryState, ItemId,
    Rescoring, TestId, UpdateDelivery,
};

/// What a list of the tenant's deliveries asks for.
#[derive(Debug, Default, Serialize)]
pub struct DeliveryQuery<'a> {
    /// The test whose deliveries to list, or `None` for every test's.
    pub test: Option<&'a TestId>,
    /// The state of the deliveries to list, or `None` for every state.
    pub state: Option<DeliveryState>,
    /// Text the title of a delivery contains, compared without regard to
    /// case, or `None` for any.
    pub title: Option<&'a str>,
    /// Which delivery leads.
    pub order: ListOrder,
    /// Where the list goes on, as a previous page's `next_cursor` gives
    /// it; `None` starts at the first delivery.
    pub cursor: Option<&'a Cursor>,
}

impl Client {
    /// A page of the tenant's deliveries that `query` asks for. Needs the
    /// scope `deliveries:read`.
    pub async fn list_deliveries(
        &self,
        query: &DeliveryQuery<'_>,
    ) -> Result<Page<Delivery>, RequestError> {
        self.send_within(
            self.get(&["deliveries"]).query(query),
            MAX_ATTEMPT_PAGE_BYTES,
        )
        .await
    }

    /// The delivery `delivery`. Needs the scope `deliveries:read`.
    pub async fn get_delivery(&self, delivery: &DeliveryId) -> Result<Delivery, RequestError> {
        self.send(self.get(&["deliveries", delivery.as_str()]))
            .await
    }

    /// The delivery `delivery`, with the tag a change of it as read sends.
    /// Needs the scope `deliveries:read`.
    pub async fn get_tagged_delivery(
        &self,
        delivery: &DeliveryId,
    ) -> Result<Tagged<Delivery>, RequestError> {
        self.send_tagged(self.get(&["deliveries", delivery.as_str()]))
            .await
    }

    /// Creates the delivery `delivery` asks for. A request repeated with the
    /// same `idempotency_key` within 24 hours creates nothing and returns
    /// the delivery the first created. Needs the scope `deliveries:write`.
    pub async fn create_delivery(
        &self,
        delivery: &CreateDelivery,
        idempotency_key: &str,
    ) -> Result<Delivery, RequestError> {
        let request = self
            .post_once(&["deliveries"], idempotency_key)
            .json(delivery);
        self.send(request).await
    }

    /// Changes `delivery` as `update` gives, made on the delivery of the tag
    /// `if_match`, as a read or a change of it answered, or on any with
    /// [`ANY_TAG`](super::ANY_TAG); and returns it with its tag. Needs the
    /// scope `deliveries:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `precondition_failed` for a
    /// delivery changed since `if_match` was read, which this change may have
    /// done where its answer was lost and it was sent again,
    /// `delivery_closed` for a change of the end of a closed delivery, or
    /// `attempt_started` for one of the schedule of a delivery an attempt of
    /// which has started, or the failure of the request.
    pub async fn update_delivery(
        &self,
        delivery: &DeliveryId,
        update: &UpdateDelivery,
        if_match: &str,
    ) -> Result<Tagged<Delivery>, RequestError> {
        let request = self
            .authorized(
                self.http
                    .requests
                    .patch(self.url(&["deliveries", delivery.as_str()])),
            )
            .header(CONTENT_TYPE, MERGE_PATCH_MEDIA_TYPE)
            .header(IF_MATCH, if_match)
            .json(update);
        let answer = self.exchange(request, MAX_BODY_BYTES, true).await?;
        Tagged::of(answer.read()?, answer.status, answer.tag)
    }

    /// Closes `delivery`, which starts no attempt from then on. A request
    /// repeated with the same `idempotency_key` within 24 hours returns the
    /// delivery again. Needs the scope `deliveries:write`.
    pub async fn close_delivery(
        &self,
        delivery: &DeliveryId,
        idempotency_key: &str,
    ) -> Result<Delivery, RequestError> {
        let request = self.post_once(&["deliveries", delivery.as_str(), "close"], idempotency_key);
        self.send(request).await
    }

    /// A page of what was corrected since `delivery` was created, the latest
    /// stored first. Needs the scope `deliveries:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `not_found`, or the failure of
    /// the request.
    pub async fn list_corrected_content(
        &self,
        delivery: &DeliveryId,
        query: &ListQuery<'_>,
    ) -> Result<Page<CorrectedContent>, RequestError> {
        let request = self.get(&["deliveries", delivery.as_str(), "corrected-content"]);
        self.send(request.query(query)).await
    }

    /// How many candidates annulling `item` in `delivery` would give how many
    /// points. Needs the scope `deliveries:read`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `not_found` for an item the
    /// delivery does not present, or the failure of the request.
    pub async fn get_annulment(
        &self,
        delivery: &DeliveryId,
        item: &ItemId,
    ) -> Result<Annulment, RequestError> {
        let path = ["deliveries", delivery.as_str(), "annulments", item.as_str()];
        self.send(self.get(&path)).await
    }

    /// Puts what `rescoring` names in the place of what `delivery` scores
    /// by, and returns the delivery, every completed attempt of which the
    /// kernel re-evaluates in the background. Needs the scope
    /// `deliveries:write`. A request with the same `idempotency_key` is
    /// answered without starting it again.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `invalid_request` for a
    /// version that declares other responses than the one it replaces, or
    /// the failure of the request.
    pub async fn rescore_delivery(
        &self,
        delivery: &DeliveryId,
        rescoring: &Rescoring,
        idempotency_key: &str,
    ) -> Result<Delivery, RequestError> {
        let request = self
            .post_once(
                &["deliveries", delivery.as_str(), "rescoring"],
                idempotency_key,
            )
            .json(rescoring);
        self.send(request).await
    }

    /// Deletes `delivery`, whose attempts are all completed, with every
    /// attempt and result of it; the kernel removes their data in the
    /// background. Needs the scope `deliveries:write`.
    ///
    /// # Errors
    ///
    /// Returns the kernel's refusal, such as `delivery_in_use` while an
    /// attempt is open, or the failure of the request.
    pub async fn delete_delivery(&self, delivery: &DeliveryId) -> Result<(), RequestError> {
        self.delete(&["deliveries", delivery.as_str()]).await
    }
}

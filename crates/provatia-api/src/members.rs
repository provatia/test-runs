//! JSON bodies, parsed off the asynchronous workers and read member by
//! member, so that a request with several invalid members is refused with
//! each of them named.

use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::ops::{Bound, RangeBounds};

use axum::body::HttpBody;
use axum::extract::{FromRequest, OptionalFromRequest, Request};
use axum::http::header;
use axum::response::IntoResponse;
use serde_json::{Map, Value};

use crate::body::{read_document, require_media_type};
use crate::error::{InvalidField, RequestError};
use crate::json_bounds::{MAX_VALUES, Shape};
use crate::null_characters;

/// The members of a JSON object body, with the faults found in them. As an
/// extractor it refuses a body that is not declared as `application/json`,
/// one that is not JSON, nests deeper than
/// [`MAX_NESTING_LEVELS`](crate::MAX_NESTING_LEVELS), or holds more than
/// [`MAX_VALUES`], one that is not an object, and one with a string that
/// holds U+0000, with the service's error `E`.
///
/// # Examples
///
/// ```
/// use axum::body::Body;
/// use axum::extract::{FromRequest, Request};
/// use provatia_api::{Members, RequestError, member};
/// # use axum::http::StatusCode;
/// # use axum::response::{IntoResponse, Response};
/// # #[derive(Debug)]
/// # struct ServiceError(RequestError);
/// # impl From<RequestError> for ServiceError {
/// #     fn from(error: RequestError) -> Self { Self(error) }
/// # }
/// # impl IntoResponse for ServiceError {
/// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
/// # }
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let request = Request::builder()
///     .header("content-type", "application/json")
///     .body(Body::from(r#"{"title": "", "attempt_limit": 2}"#))
///     .unwrap();
/// let mut members = Members::<ServiceError>::from_request(request, &()).await.unwrap();
/// let title = members.required("title", member::short_string);
/// let limit = members.required("attempt_limit", member::positive_integer);
/// let ServiceError(refused) = members.finish(title.zip(limit)).unwrap_err();
/// assert_eq!(refused.to_string(), "the request has invalid fields, which errors lists");
/// # });
/// ```
#[derive(Debug)]
pub struct Members<E> {
    object: Map<String, Value>,
    /// The JSON pointer of the object within the body, empty for the body's
    /// own.
    pointer: String,
    taken: Vec<&'static str>,
    errors: Vec<InvalidField>,
    error: PhantomData<fn() -> E>,
}

impl<E: From<RequestError>> Members<E> {
    /// The members of `object`, none read, which `pointer` names within
    /// the body.
    const fn of(object: Map<String, Value>, pointer: String) -> Self {
        Self {
            object,
            pointer,
            taken: Vec::new(),
            errors: Vec::new(),
            error: PhantomData,
        }
    }

    /// The member `name`, read by `read`; `None`, with the fault recorded,
    /// when it is missing or `read` refuses it.
    pub fn required<T>(
        &mut self,
        name: &'static str,
        read: impl FnOnce(&Value) -> Result<T, String>,
    ) -> Option<T> {
        self.taken.push(name);
        let read = match self.object.get(name) {
            Some(value) => read(value),
            None => Err("is required".to_owned()),
        };
        read.map_err(|detail| self.push_fault(&[name], detail)).ok()
    }

    /// The member `name`, read by `read` when it is present; the fault is
    /// recorded when `read` refuses it.
    pub fn optional<T>(
        &mut self,
        name: &'static str,
        read: impl FnOnce(&Value) -> Result<T, String>,
    ) -> Option<T> {
        if self.object.contains_key(name) {
            self.required(name, read)
        } else {
            self.taken.push(name);
            None
        }
    }

    /// What `read` reads of the members of the member `name`, an object, as
    /// it reads those of a body, when it is present; the fault is recorded,
    /// at the member of the object that holds it, when the member or one of
    /// its own is refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use axum::body::Body;
    /// use axum::extract::{FromRequest, Request};
    /// use provatia_api::{Members, RequestError, member};
    /// # use axum::http::StatusCode;
    /// # use axum::response::{IntoResponse, Response};
    /// # #[derive(Debug)]
    /// # struct ServiceError(RequestError);
    /// # impl From<RequestError> for ServiceError {
    /// #     fn from(error: RequestError) -> Self { Self(error) }
    /// # }
    /// # impl IntoResponse for ServiceError {
    /// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    /// # }
    ///
    /// # tokio::runtime::Runtime::new().unwrap().block_on(async {
    /// let request = Request::builder()
    ///     .header("content-type", "application/json")
    ///     .body(Body::from(r#"{"room": {"seats": 0}}"#))
    ///     .unwrap();
    /// let mut members = Members::<ServiceError>::from_request(request, &()).await.unwrap();
    /// let seats = members.optional_object("room", |room| {
    ///     room.required("seats", member::positive_integer)
    /// });
    /// let ServiceError(refused) = members.finish(Some(seats)).unwrap_err();
    /// let RequestError::Invalid(errors) = refused else { panic!("a member is invalid") };
    /// assert_eq!(errors[0].field, "/room/seats");
    /// # });
    /// ```
    pub fn optional_object<T>(
        &mut self,
        name: &'static str,
        read: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<T> {
        let object = self.optional(name, members_of)?;
        self.read_nested(object, &[name], read)
    }

    /// What `read` reads of the members of the member `name`, as
    /// [`Self::optional_object`] reads them, where it has to be present.
    pub fn required_object<T>(
        &mut self,
        name: &'static str,
        read: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<T> {
        let object = self.required(name, members_of)?;
        self.read_nested(object, &[name], read)
    }

    /// The values of the member `name`, an object of values by names the
    /// client chooses, each read by `read`, when it is present; `None`, with
    /// each fault recorded at the member of the object that holds it, when
    /// the member or one of its values is refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use axum::body::Body;
    /// use axum::extract::{FromRequest, Request};
    /// use provatia_api::{Members, RequestError, member};
    /// # use axum::http::StatusCode;
    /// # use axum::response::{IntoResponse, Response};
    /// # #[derive(Debug)]
    /// # struct ServiceError(RequestError);
    /// # impl From<RequestError> for ServiceError {
    /// #     fn from(error: RequestError) -> Self { Self(error) }
    /// # }
    /// # impl IntoResponse for ServiceError {
    /// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    /// # }
    ///
    /// # tokio::runtime::Runtime::new().unwrap().block_on(async {
    /// let request = Request::builder()
    ///     .header("content-type", "application/json")
    ///     .body(Body::from(r#"{"seats": {"hall": 30, "lab": 0}}"#))
    ///     .unwrap();
    /// let mut members = Members::<ServiceError>::from_request(request, &()).await.unwrap();
    /// let seats = members.optional_by_name("seats", member::positive_integer);
    /// let ServiceError(refused) = members.finish(seats).unwrap_err();
    /// let RequestError::Invalid(errors) = refused else { panic!("a member is invalid") };
    /// assert_eq!(errors[0].field, "/seats/lab");
    /// # });
    /// ```
    pub fn optional_by_name<T>(
        &mut self,
        name: &'static str,
        mut read: impl FnMut(&Value) -> Result<T, String>,
    ) -> Option<BTreeMap<String, T>> {
        self.taken.push(name);
        let Some(Value::Object(object)) = self.object.get(name) else {
            if self.object.contains_key(name) {
                self.push_fault(&[name], "must be an object".to_owned());
            }
            return None;
        };
        let mut values = BTreeMap::new();
        let mut faults = Vec::new();
        for (member, value) in object {
            match read(value) {
                Ok(read) => {
                    values.insert(member.clone(), read);
                }
                Err(detail) => {
                    faults.push(InvalidField::new(self.pointer_to(&[name, member]), detail));
                }
            }
        }
        let valid = faults.is_empty();
        self.errors.append(&mut faults);
        valid.then_some(values)
    }

    /// The values of the member `name`, which must be an array of as many
    /// values as `count` holds, each read by `read`; `None`, with each fault
    /// recorded at the entry that holds it, when the array or an entry is
    /// refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use axum::body::Body;
    /// use axum::extract::{FromRequest, Request};
    /// use provatia_api::{Members, RequestError, member};
    /// # use axum::http::StatusCode;
    /// # use axum::response::{IntoResponse, Response};
    /// # #[derive(Debug)]
    /// # struct ServiceError(RequestError);
    /// # impl From<RequestError> for ServiceError {
    /// #     fn from(error: RequestError) -> Self { Self(error) }
    /// # }
    /// # impl IntoResponse for ServiceError {
    /// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    /// # }
    ///
    /// # tokio::runtime::Runtime::new().unwrap().block_on(async {
    /// let request = Request::builder()
    ///     .header("content-type", "application/json")
    ///     .body(Body::from(r#"{"seats": [30, 0]}"#))
    ///     .unwrap();
    /// let mut members = Members::<ServiceError>::from_request(request, &()).await.unwrap();
    /// let seats = members.required_list("seats", 1..=10, member::positive_integer);
    /// let ServiceError(refused) = members.finish(seats).unwrap_err();
    /// let RequestError::Invalid(errors) = refused else { panic!("a member is invalid") };
    /// assert_eq!(errors[0].field, "/seats/1");
    /// # });
    /// ```
    pub fn required_list<T>(
        &mut self,
        name: &'static str,
        count: impl RangeBounds<usize>,
        mut read: impl FnMut(&Value) -> Result<T, String>,
    ) -> Option<Vec<T>> {
        self.taken.push(name);
        let entries = match self.object.get(name) {
            Some(Value::Array(entries)) if count.contains(&entries.len()) => entries,
            Some(_) => {
                let detail = format!("must be an array of {} values", counted(&count));
                self.push_fault(&[name], detail);
                return None;
            }
            None => {
                self.push_fault(&[name], "is required".to_owned());
                return None;
            }
        };
        let mut values = Vec::with_capacity(entries.len());
        let mut faults = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            match read(entry) {
                Ok(value) => values.push(value),
                Err(detail) => {
                    let place = index.to_string();
                    faults.push(InvalidField::new(self.pointer_to(&[name, &place]), detail));
                }
            }
        }
        let valid = faults.is_empty();
        self.errors.append(&mut faults);
        valid.then_some(values)
    }

    /// The values of the member `name`, as [`Self::required_list`] reads
    /// them, when it is present.
    pub fn optional_list<T>(
        &mut self,
        name: &'static str,
        count: impl RangeBounds<usize>,
        read: impl FnMut(&Value) -> Result<T, String>,
    ) -> Option<Vec<T>> {
        if self.object.contains_key(name) {
            self.required_list(name, count, read)
        } else {
            self.taken.push(name);
            None
        }
    }

    /// The entries of the member `name`, which must be an array of as many
    /// objects as `count` holds, the members of each read by `read` as
    /// those of a body are; `None`, with each fault recorded at the member
    /// of the entry that holds it, when the array or an entry is refused.
    ///
    /// # Examples
    ///
    /// ```
    /// use axum::body::Body;
    /// use axum::extract::{FromRequest, Request};
    /// use provatia_api::{Members, RequestError, member};
    /// # use axum::http::StatusCode;
    /// # use axum::response::{IntoResponse, Response};
    /// # #[derive(Debug)]
    /// # struct ServiceError(RequestError);
    /// # impl From<RequestError> for ServiceError {
    /// #     fn from(error: RequestError) -> Self { Self(error) }
    /// # }
    /// # impl IntoResponse for ServiceError {
    /// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
    /// # }
    ///
    /// # tokio::runtime::Runtime::new().unwrap().block_on(async {
    /// let request = Request::builder()
    ///     .header("content-type", "application/json")
    ///     .body(Body::from(r#"{"rooms": [{"seats": 30}, {"seats": 0}]}"#))
    ///     .unwrap();
    /// let mut members = Members::<ServiceError>::from_request(request, &()).await.unwrap();
    /// let rooms = members.required_each("rooms", 1..=10, |room| {
    ///     room.required("seats", member::positive_integer)
    /// });
    /// let ServiceError(refused) = members.finish(rooms).unwrap_err();
    /// let RequestError::Invalid(errors) = refused else { panic!("a member is invalid") };
    /// assert_eq!(errors[0].field, "/rooms/1/seats");
    /// # });
    /// ```
    pub fn required_each<T>(
        &mut self,
        name: &'static str,
        count: impl RangeBounds<usize>,
        mut read: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        let entries = self.required(name, |value| {
            value
                .as_array()
                .filter(|entries| count.contains(&entries.len()))
                .cloned()
                .ok_or_else(|| format!("must be an array of {} objects", counted(&count)))
        })?;
        let mut values = Vec::with_capacity(entries.len());
        let faults = self.errors.len();
        for (index, entry) in entries.into_iter().enumerate() {
            let index = index.to_string();
            let Value::Object(object) = entry else {
                self.push_fault(&[name, &index], "must be an object".to_owned());
                continue;
            };
            values.extend(self.read_nested(object, &[name, &index], &mut read));
        }
        (self.errors.len() == faults).then_some(values)
    }

    /// The entries of the member `name`, as [`Self::required_each`] reads
    /// them, when it is present.
    pub fn optional_each<T>(
        &mut self,
        name: &'static str,
        count: impl RangeBounds<usize>,
        read: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<Vec<T>> {
        if self.object.contains_key(name) {
            self.required_each(name, count, read)
        } else {
            self.taken.push(name);
            None
        }
    }

    /// Takes the members not read so far as read, once a member at fault
    /// leaves unknown which of them the request may have.
    pub fn disregard_unread(&mut self) {
        self.object.clear();
    }

    /// Whether a member read so far is at fault, so that what the members
    /// say together is not known.
    #[must_use]
    pub fn has_faults(&self) -> bool {
        !self.errors.is_empty()
    }

    /// The digest that identifies the request of these members to the
    /// operation `operation` on the resources `parts` name, for an
    /// idempotency key: its members are written as compact JSON, each
    /// object's members in the order of their names whatever the body's,
    /// as `serde_json` keeps an object's members sorted unless its feature
    /// `preserve_order` is enabled, which a test of this crate would show.
    ///
    /// # Panics
    ///
    /// Panics if `serde_json` fails to write a map of values, which it does
    /// for none, since each name is a string.
    #[must_use]
    pub fn fingerprint(&self, operation: &str, parts: &[&[u8]]) -> Vec<u8> {
        let members = serde_json::to_vec(&self.object).expect("members are written as JSON");
        let mut all = parts.to_vec();
        all.push(&members);
        crate::fingerprint(operation, &all)
    }

    /// Records a fault of the member `name` that depends on other members.
    pub fn fault(&mut self, name: &'static str, detail: &str) {
        self.push_fault(&[name], detail.to_owned());
    }

    /// Records a fault of the member `name` of the object `object`, which
    /// may be absent, that depends on other members.
    pub fn fault_within(&mut self, object: &'static str, name: &'static str, detail: &str) {
        self.push_fault(&[object, name], detail.to_owned());
    }

    /// `value`, built from the members read, when every member was valid and
    /// the body has no member that was not read.
    ///
    /// # Errors
    ///
    /// Refuses the request as [`RequestError::Invalid`], naming each
    /// missing, invalid, or unknown member.
    pub fn finish<T>(mut self, value: Option<T>) -> Result<T, E> {
        self.refuse_unread();
        match value {
            Some(value) if self.errors.is_empty() => Ok(value),
            _ => Err(RequestError::Invalid(self.errors).into()),
        }
    }

    /// What `read` reads of the members of `object`, at `path` of this one,
    /// with each fault of them recorded.
    fn read_nested<T>(
        &mut self,
        object: Map<String, Value>,
        path: &[&str],
        read: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<T> {
        let mut nested = Self::of(object, self.pointer_to(path));
        let value = read(&mut nested);
        nested.refuse_unread();
        self.errors.append(&mut nested.errors);
        value
    }

    /// Records each member that was not read as a fault.
    fn refuse_unread(&mut self) {
        let unread: Vec<InvalidField> = self
            .object
            .keys()
            .filter(|name| !self.taken.contains(&name.as_str()))
            .map(|name| {
                InvalidField::new(
                    self.pointer_to(&[name.as_str()]),
                    "is not a member of this request",
                )
            })
            .collect();
        self.errors.extend(unread);
    }

    /// Records the fault `detail` of the member at `path` of the object.
    fn push_fault(&mut self, path: &[&str], detail: String) {
        let field = self.pointer_to(path);
        self.errors.push(InvalidField::new(field, detail));
    }

    /// The JSON pointer within the body of the member at `path` of the
    /// object.
    fn pointer_to(&self, path: &[&str]) -> String {
        format!("{}{}", self.pointer, json_pointer(path))
    }

    /// The members of the body of `request`, received within
    /// [`MAX_DOCUMENT_READ_TIME`](crate::MAX_DOCUMENT_READ_TIME) and parsed
    /// off the asynchronous workers.
    pub(crate) async fn read(request: Request) -> Result<Self, RequestError> {
        let body = read_document(request.into_body()).await?;
        let object = tokio::task::spawn_blocking(move || object(&body))
            .await
            .map_err(RequestError::Interrupted)??;
        Ok(Self::of(object, String::new()))
    }
}

impl<S, E> FromRequest<S> for Members<E>
where
    S: Send + Sync,
    E: From<RequestError> + IntoResponse,
{
    type Rejection = E;

    async fn from_request(request: Request, _: &S) -> Result<Self, E> {
        require_media_type(
            request.headers(),
            "application/json",
            "a request body is sent as application/json",
        )?;
        Ok(Self::read(request).await?)
    }
}

/// As an optional extractor, `Members` is `None` for a request that sends
/// no body, with neither a `Content-Type` nor a byte of content, so that an
/// endpoint whose every member is optional takes a request without one; a
/// request that sends a body is read as [`Members`] reads it.
///
/// # Examples
///
/// ```
/// use axum::body::Body;
/// use axum::extract::{FromRequest, Request};
/// use provatia_api::{Members, RequestError};
/// # use axum::http::StatusCode;
/// # use axum::response::{IntoResponse, Response};
/// # #[derive(Debug)]
/// # struct ServiceError(RequestError);
/// # impl From<RequestError> for ServiceError {
/// #     fn from(error: RequestError) -> Self { Self(error) }
/// # }
/// # impl IntoResponse for ServiceError {
/// #     fn into_response(self) -> Response { StatusCode::UNPROCESSABLE_ENTITY.into_response() }
/// # }
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let request = Request::builder().body(Body::empty()).unwrap();
/// let members = Option::<Members<ServiceError>>::from_request(request, &()).await.unwrap();
/// assert!(members.is_none());
/// # });
/// ```
impl<S, E> OptionalFromRequest<S> for Members<E>
where
    S: Send + Sync,
    E: From<RequestError> + IntoResponse,
{
    type Rejection = E;

    async fn from_request(request: Request, state: &S) -> Result<Option<Self>, E> {
        let sends_nothing = !request.headers().contains_key(header::CONTENT_TYPE)
            && HttpBody::size_hint(request.body()).exact() == Some(0);
        if sends_nothing {
            Ok(None)
        } else {
            <Self as FromRequest<S>>::from_request(request, state)
                .await
                .map(Some)
        }
    }
}

/// The members of `value`, which must be an object.
fn members_of(value: &Value) -> Result<Map<String, Value>, String> {
    let object = value.as_object().cloned();
    object.ok_or_else(|| "must be an object".to_owned())
}

/// The JSON pointer (RFC 6901) of the member at `path`, each segment's `~`
/// and `/` escaped as `~0` and `~1`, so that a member name a client chose
/// points at that member alone.
///
/// # Examples
///
/// ```
/// assert_eq!(provatia_api::json_pointer(&["responses", "RESPONSE"]), "/responses/RESPONSE");
/// assert_eq!(provatia_api::json_pointer(&["a/b~c"]), "/a~1b~0c");
/// ```
#[must_use]
pub fn json_pointer(path: &[&str]) -> String {
    let mut pointer = String::new();
    for segment in path {
        pointer.push('/');
        pointer.push_str(&segment.replace('~', "~0").replace('/', "~1"));
    }
    pointer
}

/// The members of `body`, which must be a JSON object whose strings hold no
/// U+0000.
fn object(body: &[u8]) -> Result<Map<String, Value>, RequestError> {
    Shape::check(body, MAX_VALUES)?;
    let body: Value = serde_json::from_slice(body).map_err(RequestError::NotJson)?;
    let invalid = null_characters::in_body(&body);
    if !invalid.is_empty() {
        return Err(RequestError::Invalid(invalid));
    }
    match body {
        Value::Object(object) => Ok(object),
        _ => Err(RequestError::Invalid(vec![InvalidField::new(
            "",
            "the body must be a JSON object",
        )])),
    }
}

/// How many entries `count` allows, as a refusal names them.
fn counted(count: &impl RangeBounds<usize>) -> String {
    let least = match count.start_bound() {
        Bound::Included(least) => *least,
        Bound::Excluded(below) => below + 1,
        Bound::Unbounded => 0,
    };
    let most = match count.end_bound() {
        Bound::Included(most) => Some(*most),
        Bound::Excluded(above) => Some(above.saturating_sub(1)),
        Bound::Unbounded => None,
    };
    match (least, most) {
        (0, Some(most)) => format!("at most {most}"),
        (least, Some(most)) => format!("{least} to {most}"),
        (least, None) => format!("{least} or more"),
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::StatusCode;
    use serde_json::json;

    use super::*;
    use crate::MAX_NESTING_LEVELS;

    /// The members of `body`, or the refusal of it.
    fn parsed(body: &Value) -> Result<Members<RequestError>, RequestError> {
        object(body.to_string().as_bytes()).map(|object| Members::of(object, String::new()))
    }

    /// A service's error, which answers a refusal with its status alone.
    #[derive(Debug)]
    struct ServiceError(RequestError);

    impl From<RequestError> for ServiceError {
        fn from(error: RequestError) -> Self {
            Self(error)
        }
    }

    impl IntoResponse for ServiceError {
        fn into_response(self) -> axum::response::Response {
            StatusCode::UNPROCESSABLE_ENTITY.into_response()
        }
    }

    /// The members, if any, of a request with `content_type` and `body`, or
    /// the condition it is refused for.
    async fn optional(
        content_type: Option<&str>,
        body: &'static str,
    ) -> Result<Option<Members<ServiceError>>, RequestError> {
        let mut request = Request::builder();
        if let Some(content_type) = content_type {
            request = request.header(header::CONTENT_TYPE, content_type);
        }
        let request = request
            .body(Body::from(body))
            .expect("the request is valid");
        <Members<ServiceError> as OptionalFromRequest<()>>::from_request(request, &())
            .await
            .map_err(|ServiceError(error)| error)
    }

    #[tokio::test]
    async fn a_request_without_a_body_has_no_members_and_one_with_a_body_is_read() {
        assert!(matches!(optional(None, "").await, Ok(None)));
        assert!(matches!(
            optional(Some("application/json"), "{}").await,
            Ok(Some(_))
        ));
        assert!(matches!(
            optional(None, "{}").await,
            Err(RequestError::UnsupportedMediaType { .. })
        ));
        assert!(matches!(
            optional(Some("application/json"), "").await,
            Err(RequestError::NotJson(_))
        ));
    }

    /// The body itself and its list are two of the values.
    #[test]
    fn a_body_is_read_up_to_its_bounds_and_refused_past_them() {
        let listing = |entry: &str, count: usize| {
            let entries = vec![entry; count].join(",");
            object(format!(r#"{{"list":[{entries}]}}"#).as_bytes()).map(drop)
        };
        assert!(listing("0", MAX_VALUES - 2).is_ok());
        for (entry, count) in [
            ("0", MAX_VALUES - 1),
            (r#"{"":0}"#, MAX_VALUES / 2),
            ("[]", 600_000),
        ] {
            let refused = listing(entry, count);
            assert!(
                matches!(refused, Err(RequestError::TooManyValues)),
                "{count} of {entry}: {refused:?}"
            );
        }
        // Arrays beside one another nest no deeper than one of them.
        let nested = |levels: usize| "[".repeat(levels) + &"]".repeat(levels);
        assert!(listing(&nested(MAX_NESTING_LEVELS - 2), 2).is_ok());
        let deeper = listing(&nested(MAX_NESTING_LEVELS - 1), 1);
        assert!(matches!(deeper, Err(RequestError::TooDeep)), "{deeper:?}");
        for text in ["", "{", "{} {}", r#"{"a":01}"#] {
            let refused = object(text.as_bytes());
            assert!(matches!(refused, Err(RequestError::NotJson(_))), "{text:?}");
        }
    }

    #[test]
    fn a_fingerprint_reads_members_whatever_their_order_and_spacing() {
        let members = |body: &str| -> Members<RequestError> {
            Members::of(object(body.as_bytes()).expect("an object"), String::new())
        };
        let first = members(r#"{"name": "Budi", "window": {"opens": 1, "closes": 2}}"#);
        let reordered = members(r#"{"window":{"closes":2,"opens":1},"name":"Budi"}"#);
        let other = members(r#"{"name": "Budi", "window": {"opens": 1, "closes": 3}}"#);
        assert_eq!(
            first.fingerprint("create", &[]),
            reordered.fingerprint("create", &[])
        );
        assert_ne!(
            first.fingerprint("create", &[]),
            other.fingerprint("create", &[])
        );
        assert_ne!(
            first.fingerprint("create", &[]),
            first.fingerprint("create", &[b"exm_1"])
        );
    }

    #[test]
    fn a_body_nested_too_deep_or_not_an_object_is_refused() {
        let mut deeper = json!([]);
        for _ in 0..MAX_NESTING_LEVELS {
            deeper = json!({ "member": deeper });
        }
        assert!(matches!(
            parsed(&deeper).map(|_| ()),
            Err(RequestError::TooDeep)
        ));
        let Err(RequestError::Invalid(errors)) = parsed(&json!([1])) else {
            panic!("an array body is refused as invalid");
        };
        assert_eq!(
            errors,
            [InvalidField::new("", "the body must be a JSON object")]
        );
    }

    #[test]
    fn each_missing_invalid_and_unknown_member_is_named() {
        let mut members =
            parsed(&json!({ "count": "two", "colour": "red" })).expect("an object is read");
        let count = members.required("count", |value| {
            value.as_i64().ok_or_else(|| "must be a number".to_owned())
        });
        let title = members.required("title", |value| Ok(value.clone()));
        let Err(RequestError::Invalid(errors)) = members.finish(count.zip(title)) else {
            panic!("the body is refused as invalid");
        };
        assert_eq!(
            errors,
            [
                InvalidField::new("/count", "must be a number"),
                InvalidField::new("/title", "is required"),
                InvalidField::new("/colour", "is not a member of this request"),
            ]
        );
    }

    /// A number, as the tests of nested members read one.
    fn number(value: &Value) -> Result<i64, String> {
        value.as_i64().ok_or_else(|| "must be a number".to_owned())
    }

    #[test]
    fn each_fault_of_an_entry_is_named_by_its_place_in_the_body() {
        let body = json!({
            "rooms": [
                { "seats": 30, "rows": [{ "places": 10 }] },
                { "seats": "many", "colour": "red", "rows": [{ "places": 10 }, {}] },
                12,
            ],
        });
        let mut members = parsed(&body).expect("an object is read");
        let rooms = members.required_each("rooms", 1..=10, |room| {
            let rows = room.required_each("rows", 1..=40, |row| row.required("places", number));
            room.required("seats", number).zip(rows)
        });
        let Err(RequestError::Invalid(errors)) = members.finish(rooms) else {
            panic!("the body is refused as invalid");
        };
        assert_eq!(
            errors,
            [
                InvalidField::new("/rooms/1/rows/1/places", "is required"),
                InvalidField::new("/rooms/1/seats", "must be a number"),
                InvalidField::new("/rooms/1/colour", "is not a member of this request"),
                InvalidField::new("/rooms/2", "must be an object"),
            ]
        );
    }

    #[test]
    fn each_invalid_value_of_an_object_by_name_is_named_by_its_own_member() {
        let body = json!({ "seats": { "a/b": "many", "hall": 30, "lab": "none" }, "rooms": 2 });
        let mut members = parsed(&body).expect("an object is read");
        let seats = members.optional_by_name("seats", number);
        let rooms = members.optional_by_name("rooms", number);
        let absent = members.optional_by_name("desks", number);
        assert_eq!((&rooms, &absent), (&None, &None));
        let Err(RequestError::Invalid(errors)) = members.finish(seats) else {
            panic!("the body is refused as invalid");
        };
        assert_eq!(
            errors,
            [
                InvalidField::new("/seats/a~1b", "must be a number"),
                InvalidField::new("/seats/lab", "must be a number"),
                InvalidField::new("/rooms", "must be an object"),
            ]
        );
        let mut members = parsed(&json!({ "seats": { "hall": 30 } })).expect("an object is read");
        let seats = members.optional_by_name("seats", number);
        assert_eq!(
            members.finish(seats).ok(),
            Some(BTreeMap::from([("hall".to_owned(), 30)]))
        );
    }

    #[test]
    fn each_invalid_value_of_a_list_is_named_by_its_place() {
        let body = json!({ "seats": [30, "many", 12, "none"], "rows": [1, 2, 3] });
        let mut members = parsed(&body).expect("an object is read");
        let seats = members.required_list("seats", 1..=10, number);
        let rows = members.required_list("rows", 1..=2, number);
        let desks = members.optional_list("desks", 1..=2, number);
        assert_eq!((&rows, &desks), (&None, &None));
        let Err(RequestError::Invalid(errors)) = members.finish(seats) else {
            panic!("the body is refused as invalid");
        };
        assert_eq!(
            errors,
            [
                InvalidField::new("/seats/1", "must be a number"),
                InvalidField::new("/seats/3", "must be a number"),
                InvalidField::new("/rows", "must be an array of 1 to 2 values"),
            ]
        );
        let mut members = parsed(&json!({ "seats": [30] })).expect("an object is read");
        let seats = members.optional_list("seats", 1..=2, number);
        assert_eq!(members.finish(seats).ok(), Some(vec![30]));
    }

    #[test]
    fn an_array_of_too_few_or_too_many_entries_is_refused_and_an_absent_one_may_be() {
        let included = Bound::Included;
        for (count, body, detail) in [
            (
                (included(1), included(2)),
                json!({ "rooms": [] }),
                "must be an array of 1 to 2 objects",
            ),
            (
                (included(0), included(1)),
                json!({ "rooms": [{}, {}] }),
                "must be an array of at most 1 objects",
            ),
            (
                (included(1), Bound::Unbounded),
                json!({ "rooms": [] }),
                "must be an array of 1 or more objects",
            ),
            ((included(1), included(2)), json!({}), "is required"),
        ] {
            let mut members = parsed(&body).expect("an object is read");
            let rooms = members.required_each("rooms", count, |_| Some(()));
            let Err(RequestError::Invalid(errors)) = members.finish(rooms) else {
                panic!("the body is refused as invalid");
            };
            assert_eq!(errors, [InvalidField::new("/rooms", detail)]);
        }
        let mut members = parsed(&json!({})).expect("an object is read");
        assert_eq!(members.optional_each("rooms", 0..=1, |_| Some(())), None);
        assert!(members.finish(Some(())).is_ok());
    }
}

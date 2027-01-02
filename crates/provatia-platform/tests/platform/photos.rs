//! Candidates' photos: turned on and off by an administrator, stored as a
//! small copy without the file's metadata, returned for an entry from the
//! day before its examination, removed on request, and erased at the
//! retention and with their record.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{ImageFormat, ImageReader, RgbImage};
use provatia_platform::access::Role;
use provatia_platform::candidates::photos;
use provatia_platform::database::organization_transaction;
use provatia_platform::id::{ExaminationId, OrganizationId};
use provatia_service_testing::database_now;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{Answer, Instance, SendChecked, sealing_key, wait_for_locks};
use crate::kernel::enter;
use crate::support::{KERNEL, audit_trail, published_entries};

/// The bytes of a JPEG of `width` by `height` pixels of a pattern that
/// compresses as a photo does, with an Exif segment that says where it
/// was taken and that it is turned by `orientation`, as a telephone writes
/// one.
pub(crate) fn telephone_photo(width: u32, height: u32, orientation: u16) -> Vec<u8> {
    // Bands of colour a few pixels wide, which compress as a face does:
    // 1,600 by 1,200 of them take about 100 kB.
    let image = RgbImage::from_fn(width, height, |x, y| {
        let shade = u8::try_from((x / 8 + y / 8) % 256).expect("a byte");
        image::Rgb([shade, shade / 2, 255 - shade])
    });
    let mut plain = Vec::new();
    JpegEncoder::new_with_quality(&mut plain, 90)
        .encode_image(&image)
        .expect("a JPEG");
    // A TIFF structure in big-endian order: the first directory holds the
    // orientation and the place of the GPS directory, which holds the
    // latitude's reference and a note of the place.
    let mut tiff = b"MM\x00\x2a\x00\x00\x00\x08".to_vec();
    tiff.extend_from_slice(&2_u16.to_be_bytes());
    tiff.extend_from_slice(&[0x01, 0x12, 0x00, 0x03, 0, 0, 0, 1]);
    tiff.extend_from_slice(&orientation.to_be_bytes());
    tiff.extend_from_slice(&[0, 0]);
    tiff.extend_from_slice(&[0x88, 0x25, 0x00, 0x04, 0, 0, 0, 1, 0, 0, 0, 38]);
    tiff.extend_from_slice(&[0, 0, 0, 0]);
    tiff.extend_from_slice(&1_u16.to_be_bytes());
    tiff.extend_from_slice(&[0x00, 0x01, 0x00, 0x02, 0, 0, 0, 2, b'S', 0, 0, 0]);
    tiff.extend_from_slice(&[0, 0, 0, 0]);
    tiff.extend_from_slice(PLACE);
    let segment = [b"Exif\x00\x00".as_slice(), &tiff].concat();
    let length = u16::try_from(segment.len() + 2).expect("a segment's length");
    [
        &plain[..2],
        &[0xFF, 0xE1],
        &length.to_be_bytes(),
        &segment,
        &plain[2..],
    ]
    .concat()
}

/// The note of the place a telephone photo was taken, which no copy holds.
pub(crate) const PLACE: &[u8] = b"Jakarta -6.2088 106.8456";

/// A PNG of `width` by `height` pixels.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut file = Cursor::new(Vec::new());
    RgbImage::new(width, height)
        .write_to(&mut file, ImageFormat::Png)
        .expect("a PNG");
    file.into_inner()
}

/// The answer to storing `file`, of `media_type`, as the photo of `record`.
async fn store(
    instance: &Instance,
    session: &str,
    record: &str,
    media_type: &str,
    file: Vec<u8>,
) -> Answer {
    instance
        .with_session(
            Method::PUT,
            &format!("/v1/candidate-records/{record}/photo"),
            session,
        )
        .header(CONTENT_TYPE, media_type)
        .body(file)
        .send_checked()
        .await
}

/// Turns the photos of the organisation of `administrator` on with a
/// retention of `days`.
pub(crate) async fn turn_on(instance: &Instance, administrator: &str, days: i32) -> Answer {
    instance
        .patch(
            "/v1/organization",
            administrator,
            &json!({ "photo_retention_days": days }),
        )
        .await
}

/// The answer to asking for the photo of `entry` of `examination`.
async fn photo_of(
    instance: &Instance,
    session: &str,
    examination: ExaminationId,
    entry: &str,
) -> Answer {
    instance
        .get(
            &format!("/v1/examinations/{examination}/entries/{entry}/photo"),
            session,
        )
        .await
}

/// The candidate records of the organisation of `session`, as listed.
async fn listed(instance: &Instance, session: &str) -> Vec<Value> {
    let answer = instance.get("/v1/candidate-records", session).await;
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    answer.json::<Value>()["data"]
        .as_array()
        .expect("a list")
        .clone()
}

/// The identifier of the record of `reference` in the list `records`.
fn id_of(records: &[Value], reference: &str) -> String {
    records
        .iter()
        .find(|record| record["reference"] == reference)
        .and_then(|record| record["id"].as_str())
        .expect("the record")
        .to_owned()
}

/// An examination open now, of one entry, in an organisation that holds
/// photos for 365 days, with an administrator, an invigilator, the entry,
/// and the identifier of its candidate record.
struct Office {
    instance: Instance,
    organization: OrganizationId,
    administrator: String,
    invigilator: String,
    examination: ExaminationId,
    entry: String,
    record: String,
}

impl Office {
    /// Stores `file` as the photo of the entry's candidate, as its
    /// invigilator.
    async fn store_photo(&self, file: Vec<u8>) {
        let stored = store(
            &self.instance,
            &self.invigilator,
            &self.record,
            "image/jpeg",
            file,
        )
        .await;
        assert_eq!(stored.status(), StatusCode::OK, "{}", stored.text());
    }

    async fn open() -> Self {
        let (instance, organization, examination, entries) = published_entries(KERNEL, 1).await;
        let administrator = instance
            .staff_session(organization, "rina@example.org", &[Role::Administrator])
            .await;
        let invigilator = instance
            .staff_session(organization, "sari@example.org", &[Role::Invigilator])
            .await;
        assert_eq!(
            turn_on(&instance, &administrator, 365).await.status(),
            StatusCode::OK
        );
        let record = id_of(&listed(&instance, &administrator).await, "2027-0042");
        Self {
            instance,
            organization,
            administrator,
            invigilator,
            examination,
            entry: entries[0].0.to_string(),
            record,
        }
    }
}

/// platform/candidates#Photos turned on
#[tokio::test]
async fn an_administrator_turns_photos_on_with_a_retention_of_1_to_1095_days() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let read = instance.get("/v1/organization", &administrator).await;
    assert_eq!(read.json::<Value>()["photo_retention_days"], Value::Null);

    let on = turn_on(&instance, &administrator, 365).await;
    assert_eq!(on.status(), StatusCode::OK, "{}", on.text());
    assert_eq!(on.json::<Value>()["photo_retention_days"], 365);
    let me = instance.get("/v1/me", &administrator).await;
    assert_eq!(me.json::<Value>()["photos_held"], true);
    for days in [0, 1096] {
        let refused = turn_on(&instance, &administrator, days).await;
        assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY, "{days}");
    }

    let path = "/v1/audit-records?action=organization.set_photo_retention";
    let trail = instance.read(path, &administrator).await;
    let trail = trail["data"].as_array().expect("records");
    let given = json!([{ "field": "/photo_retention_days", "after": 365 }]);
    assert_eq!(trail.len(), 1, "{trail:?}");
    assert_eq!(trail[0]["changes"], given);
}

/// platform/candidates#Photo stored
/// platform/candidates#Organisation without photos
/// platform/candidates#Image too large
#[tokio::test]
async fn a_photo_is_stored_only_where_photos_are_on_and_only_as_an_image_within_its_bounds() {
    let instance = Instance::start(KERNEL).await;
    let organization = instance.database.store_organization("Northfield").await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let invigilator = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    let created = instance
        .post(
            "/v1/candidate-records",
            &invigilator,
            &json!({ "name": "Budi Santoso", "reference": "2027-0042" }),
        )
        .await;
    let record = created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    let photo = telephone_photo(640, 480, 1);

    let off = store(
        &instance,
        &invigilator,
        &record,
        "image/jpeg",
        photo.clone(),
    )
    .await;
    assert_eq!(off.status(), StatusCode::CONFLICT);
    assert_eq!(off.json::<Value>()["code"], "photos_off");

    turn_on(&instance, &administrator, 365).await;
    let of_none = store(
        &instance,
        &invigilator,
        "cnd_01m92q79rwft48nwwxbdjt2j29",
        "image/jpeg",
        photo.clone(),
    )
    .await;
    assert_eq!(of_none.status(), StatusCode::NOT_FOUND);
    let stored = store(&instance, &invigilator, &record, "image/jpeg", photo).await;
    assert_eq!(stored.status(), StatusCode::OK, "{}", stored.text());
    assert_eq!(stored.json::<Value>()["has_photo"], true);
    let records = listed(&instance, &invigilator).await;
    assert_eq!(
        records,
        [json!({
            "id": record,
            "name": "Budi Santoso",
            "reference": "2027-0042",
            "has_pnp_document": false,
            "has_photo": true,
        })]
    );

    for (media_type, file) in [
        ("image/png", png(10_001, 10)),
        ("image/jpeg", b"%PDF-1.7 not an image".to_vec()),
        ("image/jpeg", vec![0; 10 * 1024 * 1024 + 1]),
    ] {
        let refused = store(&instance, &invigilator, &record, media_type, file).await;
        assert_eq!(
            refused.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{media_type}"
        );
        assert_eq!(refused.json::<Value>()["errors"][0]["field"], "photo");
    }
    let unsupported = store(&instance, &invigilator, &record, "image/gif", png(10, 10)).await;
    assert_eq!(unsupported.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let mut transaction = organization_transaction(&instance.database.pool, organization)
        .await
        .expect("a transaction");
    let kept = photos::load(
        &mut transaction,
        &sealing_key(),
        organization,
        record.parse().expect("a candidate record"),
    )
    .await
    .expect("the photo read")
    .expect("the earlier photo");
    assert_eq!(dimensions(&kept), (400, 300));
}

/// The width and height of the JPEG `photo`.
fn dimensions(photo: &[u8]) -> (u32, u32) {
    ImageReader::with_format(Cursor::new(photo), ImageFormat::Jpeg)
        .into_dimensions()
        .expect("a JPEG")
}

/// platform/candidates#Photo taken by a telephone
/// platform/candidates#Photo beside the waiting candidate
/// platform/audit#Photo returned to an administrator
#[tokio::test]
async fn a_photo_is_returned_during_the_window_as_a_small_copy_without_metadata_and_recorded() {
    let office = Office::open().await;
    let instance = &office.instance;
    let file = telephone_photo(4000, 3000, 1);
    assert!(file.windows(PLACE.len()).any(|bytes| bytes == PLACE));
    office.store_photo(file).await;

    for session in [&office.invigilator, &office.administrator] {
        let returned = photo_of(instance, session, office.examination, &office.entry).await;
        assert_eq!(returned.status(), StatusCode::OK, "{}", returned.text());
        assert_eq!(returned.content_type(), "image/jpeg");
        let photo = returned.body();
        assert_eq!(dimensions(photo), (400, 300));
        assert!(!photo.windows(PLACE.len()).any(|bytes| bytes == PLACE));
        assert!(!photo.windows(4).any(|bytes| bytes == b"Exif"));
        // Between the start of the image and the first frame, the segments
        // are JFIF's alone: no APP1 to APP15, which hold metadata.
        assert!(
            segments(photo)
                .iter()
                .all(|marker| !(0xE1..=0xEF).contains(marker))
        );
    }
    let trail = audit_trail(instance).await;
    let viewed: Vec<_> = trail
        .iter()
        .filter(|(_, action, _)| action == "entry.view_photo")
        .collect();
    assert_eq!(viewed.len(), 2, "{trail:?}");
    assert!(
        viewed
            .iter()
            .all(|(_, _, resource)| *resource == office.entry)
    );
}

/// The markers of the segments of the JPEG `photo` before its first frame.
fn segments(photo: &[u8]) -> Vec<u8> {
    let mut markers = Vec::new();
    let mut at = 2;
    while at + 4 <= photo.len() && photo[at] == 0xFF && photo[at + 1] != 0xC0 {
        markers.push(photo[at + 1]);
        let length = u16::from_be_bytes([photo[at + 2], photo[at + 3]]);
        at += 2 + usize::from(length);
    }
    markers
}

#[tokio::test]
async fn a_photo_turned_by_its_orientation_is_stored_as_shown() {
    let office = Office::open().await;
    // Orientation 6: the camera was turned a quarter clockwise.
    let file = telephone_photo(1600, 1200, 6);
    office.store_photo(file).await;

    let returned = photo_of(
        &office.instance,
        &office.invigilator,
        office.examination,
        &office.entry,
    )
    .await;
    assert_eq!(dimensions(returned.body()), (300, 400));
}

/// platform/candidates#Photo asked for two days before
/// platform/candidates#Photo asked for by a proctoring service without admission
#[tokio::test]
async fn a_photo_is_refused_before_the_day_before_and_without_admission() {
    let office = Office::open().await;
    let instance = &office.instance;
    office.store_photo(telephone_photo(640, 480, 1)).await;
    let two_days_after = database_now(&instance.database.pool).await + time::Duration::days(2);
    let created = instance.post("/v1/examinations", &office.invigilator, &json!({
            "title": "Planets, resit",
            "test": "tst_01m92px12yf8qvgv88322cfnjs",
            "test_version": 1,
            "opens_at": two_days_after.format(&Rfc3339).expect("a time"),
            "closes_at": (two_days_after + time::Duration::HOUR).format(&Rfc3339).expect("a time"),
            "attempt_limit": 1,
        }))
        .await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    let later: ExaminationId = created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .parse()
        .expect("an examination");
    let entered = instance
        .post(
            &format!("/v1/examinations/{later}/entries"),
            &office.invigilator,
            &json!({ "candidate_records": [office.record] }),
        )
        .await;
    let entry = entered.json::<Value>()["added"][0]["id"]
        .as_str()
        .expect("an entry")
        .to_owned();

    let early = photo_of(instance, &office.invigilator, later, &entry).await;
    assert_eq!(early.status(), StatusCode::CONFLICT, "{}", early.text());
    assert_eq!(early.json::<Value>()["code"], "photo_not_shown");

    let credential = instance
        .platform_credential(
            &office.administrator,
            &["examinations:read", "invigilation:read"],
        )
        .await;
    let proctoring = instance
        .request(
            Method::GET,
            &format!(
                "/v1/examinations/{}/entries/{}/photo",
                office.examination, office.entry
            ),
        )
        .bearer_auth(credential["secret"].as_str().expect("a secret"))
        .send_checked()
        .await;
    assert_eq!(proctoring.status(), StatusCode::FORBIDDEN);
    assert!(
        proctoring.text().contains("admission:write"),
        "{}",
        proctoring.text()
    );
}

/// platform/candidates#One of two who wait has a photo
/// platform/candidates#Observer without admission
#[tokio::test]
async fn whether_who_waits_has_a_photo_is_said_to_who_admits_and_to_no_other() {
    let (instance, organization, examination, entries) = published_entries(KERNEL, 2).await;
    let administrator = instance
        .staff_session(organization, "rina@example.org", &[Role::Administrator])
        .await;
    let invigilator = instance
        .staff_session(organization, "sari@example.org", &[Role::Invigilator])
        .await;
    assert_eq!(
        turn_on(&instance, &administrator, 365).await.status(),
        StatusCode::OK
    );
    let record = id_of(&listed(&instance, &administrator).await, "2027-0042");
    let photo = telephone_photo(64, 48, 1);
    let stored = store(&instance, &invigilator, &record, "image/jpeg", photo).await;
    assert_eq!(stored.status(), StatusCode::OK, "{}", stored.text());
    let credential = instance
        .platform_credential(&administrator, &["invigilation:read"])
        .await;
    let path = format!("/v1/examinations/{examination}/observation");
    let observed = async |request: RequestBuilder| -> Vec<(bool, Option<Value>)> {
        let answer = request.send_checked().await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answer.json::<Value>()["data"]
            .as_array()
            .expect("the entries")
            .iter()
            .map(|entry| {
                let is_of_record = entry["candidate_record"] == record;
                (is_of_record, entry.get("has_photo").cloned())
            })
            .collect()
    };
    let by_invigilator = || instance.with_session(Method::GET, &path, &invigilator);

    assert_eq!(
        observed(by_invigilator()).await,
        [(true, None), (false, None)],
        "nobody waits"
    );
    for (_, code) in &entries {
        enter(&instance, code).await;
    }
    assert_eq!(
        observed(by_invigilator()).await,
        [(true, Some(json!(true))), (false, Some(json!(false)))]
    );
    let by_credential = instance
        .request(Method::GET, &path)
        .bearer_auth(credential["secret"].as_str().expect("a secret"));
    assert_eq!(observed(by_credential).await, [(true, None), (false, None)]);
    let trail = audit_trail(&instance).await;
    assert!(
        trail
            .iter()
            .all(|(_, action, _)| action != "entry.view_photo"),
        "{trail:?}"
    );
}

/// platform/candidates#Slips of candidates with and without a photo
#[tokio::test]
async fn an_access_code_is_disclosed_with_whether_there_is_a_photo_for_its_slip() {
    let office = Office::open().await;
    let instance = &office.instance;
    let created = instance
        .post(
            "/v1/candidate-records",
            &office.invigilator,
            &json!({ "name": "Citra Dewi", "reference": "2027-0099" }),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    let citra = created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned();
    let photo = telephone_photo(64, 48, 1);
    let stored = store(instance, &office.invigilator, &citra, "image/jpeg", photo).await;
    assert_eq!(stored.status(), StatusCode::OK, "{}", stored.text());
    let path = format!("/v1/examinations/{}", office.examination);

    let added = instance
        .post(
            &format!("{path}/entries"),
            &office.invigilator,
            &json!({ "candidate_records": [citra] }),
        )
        .await;
    let added: Value = added.json();
    assert!(added["added"][0]["access_code"].is_string(), "{added}");
    assert_eq!(added["added"][0]["has_photo"], true, "{added}");

    let listed = async |request: RequestBuilder| -> Vec<Option<Value>> {
        let answer = request.send_checked().await;
        assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
        answer.json::<Value>()["data"]
            .as_array()
            .expect("the codes")
            .iter()
            .map(|code| code.get("has_photo").cloned())
            .collect()
    };
    let codes = format!("{path}/access-codes");
    let by_invigilator = instance.with_session(Method::GET, &codes, &office.invigilator);
    assert_eq!(
        listed(by_invigilator).await,
        [Some(json!(false)), Some(json!(true))]
    );
    let credential = instance
        .platform_credential(&office.administrator, &["entries:write"])
        .await;
    let by_credential = instance
        .request(Method::GET, &codes)
        .bearer_auth(credential["secret"].as_str().expect("a secret"));
    assert_eq!(listed(by_credential).await, [None, None]);
}

/// platform/candidates#Photo removed at the candidate's request
#[tokio::test]
async fn a_removed_photo_leaves_the_record_otherwise_as_it_was() {
    let office = Office::open().await;
    let instance = &office.instance;
    office.store_photo(telephone_photo(640, 480, 1)).await;

    let removed = instance
        .delete(
            &format!("/v1/candidate-records/{}/photo", office.record),
            &office.invigilator,
        )
        .await;
    assert_eq!(removed.status(), StatusCode::OK, "{}", removed.text());
    let records = listed(instance, &office.invigilator).await;
    assert_eq!(records[0]["has_photo"], false);
    assert_eq!(records[0]["name"], "Budi Santoso");
    assert_eq!(records[0]["reference"], "2027-0042");
    let entries = instance
        .get(
            &format!("/v1/examinations/{}/entries", office.examination),
            &office.invigilator,
        )
        .await;
    assert_eq!(
        entries.json::<Value>()["data"].as_array().map(Vec::len),
        Some(1)
    );
    let gone = photo_of(
        instance,
        &office.invigilator,
        office.examination,
        &office.entry,
    )
    .await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
}

/// platform/candidates#Photo erased with the record
#[tokio::test]
async fn an_erased_record_takes_its_photo_with_it() {
    let office = Office::open().await;
    let instance = &office.instance;
    office.store_photo(telephone_photo(640, 480, 1)).await;

    let erased = instance
        .delete(
            &format!("/v1/candidate-records/{}", office.record),
            &office.administrator,
        )
        .await;
    assert_eq!(erased.status(), StatusCode::ACCEPTED, "{}", erased.text());
    let gone = photo_of(
        instance,
        &office.invigilator,
        office.examination,
        &office.entry,
    )
    .await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);
    let held: i64 = sqlx::query_scalar("SELECT count(*) FROM candidate_photos")
        .fetch_one(&instance.database.pool)
        .await
        .expect("a count");
    assert_eq!(held, 0);
}

/// The photo waits for the erasure, and finds the record gone.
#[tokio::test]
async fn a_photo_of_a_record_that_is_being_erased_is_refused() {
    let office = Office::open().await;
    let pool = &office.instance.database.pool;
    let mut erasing = organization_transaction(pool, office.organization)
        .await
        .expect("a transaction");
    sqlx::query("DELETE FROM candidate_records")
        .execute(&mut *erasing)
        .await
        .expect("the record is erased");

    let (stored, ()) = tokio::join!(
        store(
            &office.instance,
            &office.invigilator,
            &office.record,
            "image/jpeg",
            telephone_photo(64, 48, 1),
        ),
        async {
            wait_for_locks(pool, 1).await;
            erasing.commit().await.expect("the erasure committed");
        },
    );

    assert_eq!(stored.status(), StatusCode::NOT_FOUND, "{}", stored.text());
}

/// platform/candidates#Photos turned off
#[tokio::test]
async fn photos_turned_off_are_erased_at_once() {
    let office = Office::open().await;
    let instance = &office.instance;
    // 2,000 photos are written as rows, which storing each through the API
    // would take minutes to make.
    sqlx::raw_sql(
        "SET session_replication_role = replica;
         INSERT INTO candidate_records (organization_id, candidate_record_id, name, reference, candidate)
         SELECT organization_id, gen_random_uuid(), 'Candidate ' || n, 'X-' || n, gen_random_uuid()
         FROM organizations, generate_series(1, 2000) AS n;
         INSERT INTO candidate_photos (organization_id, candidate_record_id, photo, stored_at, due_at)
         SELECT organization_id, candidate_record_id, '\\x00', now(), now() + interval '365 days'
         FROM candidate_records WHERE reference LIKE 'X-%';
         SET session_replication_role = origin;",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the photos");

    let off = instance
        .patch(
            "/v1/organization",
            &office.administrator,
            &json!({ "photo_retention_days": null }),
        )
        .await;
    assert_eq!(off.status(), StatusCode::OK, "{}", off.text());
    assert_eq!(off.json::<Value>()["photo_retention_days"], Value::Null);
    let held: i64 = sqlx::query_scalar("SELECT count(*) FROM candidate_photos")
        .fetch_one(&instance.database.pool)
        .await
        .expect("a count");
    assert_eq!(held, 0);
    let refused = store(
        instance,
        &office.invigilator,
        &office.record,
        "image/jpeg",
        telephone_photo(64, 48, 1),
    )
    .await;
    assert_eq!(refused.json::<Value>()["code"], "photos_off");
}

/// A photo stored while an administrator turns photos off is refused once
/// they are off, since nothing would erase it.
#[tokio::test]
async fn no_photo_is_stored_while_photos_are_turned_off() {
    let office = Office::open().await;
    let pool = &office.instance.database.pool;
    let mut turning_off = organization_transaction(pool, office.organization)
        .await
        .expect("a transaction");
    photos::update_retention(&mut turning_off, None)
        .await
        .expect("photos turned off");

    let (stored, ()) = tokio::join!(
        store(
            &office.instance,
            &office.invigilator,
            &office.record,
            "image/jpeg",
            telephone_photo(64, 48, 1),
        ),
        async {
            wait_for_locks(pool, 1).await;
            turning_off.commit().await.expect("the change committed");
        },
    );

    assert_eq!(stored.status(), StatusCode::CONFLICT, "{}", stored.text());
    assert_eq!(stored.json::<Value>()["code"], "photos_off");
    assert_eq!(held_photos(pool, office.organization).await, 0);
}

/// platform/candidates#Retention passed
#[tokio::test]
async fn a_photo_is_erased_within_an_hour_once_its_retention_has_passed_since_the_last_close() {
    let office = Office::open().await;
    let instance = &office.instance;
    office.store_photo(telephone_photo(64, 48, 1)).await;
    turn_on(instance, &office.administrator, 30).await;
    // The examination closed, and the photo was stored, at times a test
    // cannot wait for.
    sqlx::query(
        "UPDATE examinations SET state = 'closed', closed_at = '2027-03-01T12:00:00Z'
         WHERE examination_id = $1",
    )
    .bind(office.examination.uuid())
    .execute(&instance.database.pool)
    .await
    .expect("the close");
    sqlx::query("UPDATE candidate_photos SET stored_at = '2027-01-02T00:00:00Z'")
        .execute(&instance.database.pool)
        .await
        .expect("the storage");
    let pool = &instance.database.pool;

    photos::erase_due(pool, office.organization, at("2027-03-31T11:00:00Z"))
        .await
        .expect("the photos due erased");
    assert_eq!(held_photos(pool, office.organization).await, 1);
    let due = due_of(pool, office.organization).await;
    assert!(due <= at("2027-03-31T12:00:00Z"), "{due}");

    photos::erase_due(pool, office.organization, due)
        .await
        .expect("the photos due erased");
    assert_eq!(held_photos(pool, office.organization).await, 0);
}

/// A photo whose record has an entry in an examination that is not closed is
/// held, however long ago it was stored.
#[tokio::test]
async fn a_photo_is_held_while_an_examination_of_its_record_is_not_closed() {
    let office = Office::open().await;
    let instance = &office.instance;
    office.store_photo(telephone_photo(64, 48, 1)).await;
    turn_on(instance, &office.administrator, 1).await;
    let pool = &instance.database.pool;

    let later = database_now(pool).await + time::Duration::days(2);
    photos::erase_due(pool, office.organization, later)
        .await
        .expect("the photos due erased");
    assert_eq!(held_photos(pool, office.organization).await, 1);
    assert!(due_of(pool, office.organization).await > later);
}

/// Makes the examination of `office` a draft that closes at `closes_at`.
async fn unpublish(office: &Office, closes_at: OffsetDateTime) {
    sqlx::query(
        "UPDATE examinations SET state = 'draft', delivery_id = NULL,
             opens_at = $2 - interval '4 hours', closes_at = $2
         WHERE examination_id = $1",
    )
    .bind(office.examination.uuid())
    .bind(closes_at)
    .execute(&office.instance.database.pool)
    .await
    .expect("the draft");
}

/// platform/candidates#Photos that are still missing
#[tokio::test]
async fn a_photo_is_missing_while_its_candidate_may_still_enter_an_examination() {
    let office = Office::open().await;
    let instance = &office.instance;
    let listed = async |lacks_photo: bool| {
        let path = format!("/v1/candidate-records?lacks_photo={lacks_photo}");
        let answer = instance.read(&path, &office.invigilator).await;
        answer["data"].as_array().map(Vec::len)
    };
    let entry = format!(
        "/v1/examinations/{}/entries/{}",
        office.examination, office.entry
    );
    let act = async |act: &str| {
        let path = format!("{entry}/{act}");
        let done = instance.post(&path, &office.administrator, None).await;
        assert_eq!(done.status(), StatusCode::OK, "{act}: {}", done.text());
    };
    let pool = &instance.database.pool;
    let now = database_now(pool).await;

    assert_eq!(listed(true).await, Some(1), "an open examination");
    act("withdrawal").await;
    assert_eq!(listed(true).await, Some(0), "a withdrawn entry");
    assert_eq!(listed(false).await, Some(1), "the others");
    act("reinstatement").await;
    office.store_photo(telephone_photo(64, 48, 1)).await;
    assert_eq!(listed(true).await, Some(0), "a photo held");

    sqlx::query("DELETE FROM candidate_photos")
        .execute(pool)
        .await
        .expect("no photo");
    unpublish(&office, now + time::Duration::days(365)).await;
    assert_eq!(listed(true).await, Some(1), "a draft to come");
    unpublish(&office, now - time::Duration::days(1)).await;
    assert_eq!(listed(true).await, Some(0), "a draft never published");
    sqlx::query(
        "UPDATE examinations SET state = 'closed', closed_at = now(), delivery_id = 'dlv_1',
             closes_at = now() + interval '1 hour'",
    )
    .execute(pool)
    .await
    .expect("the close");
    assert_eq!(listed(true).await, Some(0), "an examination closed early");
}

/// platform/candidates#Draft never published
#[tokio::test]
async fn a_draft_never_published_holds_a_photo_no_longer_than_its_closing_time_and_the_retention() {
    let office = Office::open().await;
    let instance = &office.instance;
    let pool = &instance.database.pool;
    office.store_photo(telephone_photo(64, 48, 1)).await;
    turn_on(instance, &office.administrator, 30).await;
    unpublish(&office, at("2027-03-01T12:00:00Z")).await;
    sqlx::query("UPDATE candidate_photos SET stored_at = '2027-01-02T00:00:00Z'")
        .execute(pool)
        .await
        .expect("the storage");

    photos::erase_due(pool, office.organization, at("2027-03-31T11:00:00Z"))
        .await
        .expect("the photos due erased");
    assert_eq!(held_photos(pool, office.organization).await, 1);
    let due = due_of(pool, office.organization).await;
    assert_eq!(due, at("2027-03-31T12:00:00Z"));
    photos::erase_due(pool, office.organization, due)
        .await
        .expect("the photos due erased");
    assert_eq!(held_photos(pool, office.organization).await, 0);
}

/// platform/candidates#Entry deleted from a draft
#[tokio::test]
async fn a_photo_whose_entry_or_draft_is_deleted_is_looked_at_at_once() {
    for of_entry in [true, false] {
        let office = Office::open().await;
        let instance = &office.instance;
        let pool = &instance.database.pool;
        office.store_photo(telephone_photo(64, 48, 1)).await;
        turn_on(instance, &office.administrator, 30).await;
        let now = database_now(pool).await;
        unpublish(&office, now + time::Duration::days(365)).await;
        sqlx::query("UPDATE candidate_photos SET stored_at = now() - interval '31 days'")
            .execute(pool)
            .await
            .expect("the storage");
        // The worker has found that the draft holds the photo for a year.
        photos::erase_due(pool, office.organization, now + time::Duration::days(31))
            .await
            .expect("the photos due erased");
        assert!(due_of(pool, office.organization).await > now + time::Duration::days(365));

        let examination = format!("/v1/examinations/{}", office.examination);
        let path = if of_entry {
            format!("{examination}/entries/{}", office.entry)
        } else {
            examination
        };
        let deleted = instance.delete(&path, &office.administrator).await;
        assert_eq!(deleted.status(), StatusCode::NO_CONTENT, "{path}");

        // The instance's own worker may have erased it already.
        if held_photos(pool, office.organization).await == 1 {
            assert!(due_of(pool, office.organization).await <= database_now(pool).await);
        }
    }
}

/// A photo whose entry is deleted while an administrator shortens the
/// retention is looked at by the shorter one.
#[tokio::test]
async fn an_entry_deleted_while_the_retention_is_shortened_leaves_its_photo_due_by_the_shorter() {
    let office = Office::open().await;
    let instance = &office.instance;
    let pool = &instance.database.pool;
    office.store_photo(telephone_photo(64, 48, 1)).await;
    turn_on(instance, &office.administrator, 1095).await;
    let now = database_now(pool).await;
    unpublish(&office, now + time::Duration::days(1)).await;
    let mut shortening = organization_transaction(pool, office.organization)
        .await
        .expect("a transaction");
    photos::update_retention(&mut shortening, Some(30))
        .await
        .expect("the retention shortened");
    let entry = format!(
        "/v1/examinations/{}/entries/{}",
        office.examination, office.entry
    );

    let (deleted, ()) = tokio::join!(instance.delete(&entry, &office.administrator), async {
        wait_for_locks(pool, 1).await;
        shortening.commit().await.expect("the change committed");
    });

    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let due = due_of(pool, office.organization).await;
    assert!(due <= now + time::Duration::days(30), "{due}");
}

/// The worker looks at a photo by the retention that an administrator gives
/// as it begins, and not by the one before.
#[tokio::test]
async fn a_photo_is_looked_at_by_the_retention_given_as_the_worker_begins() {
    let office = Office::open().await;
    let instance = &office.instance;
    let pool = &instance.database.pool;
    office.store_photo(telephone_photo(64, 48, 1)).await;
    turn_on(instance, &office.administrator, 30).await;
    let now = database_now(pool).await;
    unpublish(&office, now - time::Duration::days(40)).await;
    sqlx::query("UPDATE candidate_photos SET stored_at = now() - interval '31 days'")
        .execute(pool)
        .await
        .expect("the storage");
    let mut extending = organization_transaction(pool, office.organization)
        .await
        .expect("a transaction");
    photos::update_retention(&mut extending, Some(60))
        .await
        .expect("the retention extended");

    let (looked, ()) = tokio::join!(photos::erase_due(pool, office.organization, now), async {
        wait_for_locks(pool, 1).await;
        extending.commit().await.expect("the change committed");
    });

    looked.expect("the photos due erased");
    assert_eq!(held_photos(pool, office.organization).await, 1);
}

/// services/secrets#Copy of the database
#[tokio::test]
async fn no_row_holds_a_photo_that_can_be_read() {
    let office = Office::open().await;
    let instance = &office.instance;
    let file = telephone_photo(640, 480, 1);
    office.store_photo(file).await;
    let returned = photo_of(
        instance,
        &office.invigilator,
        office.examination,
        &office.entry,
    )
    .await;
    let photo = returned.body();

    let sealed: Vec<u8> = sqlx::query_scalar("SELECT photo FROM candidate_photos")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the photo's row");
    // A JPEG starts with its start-of-image marker, and the photo's middle
    // holds its pixels; neither stands in what is sealed.
    let middle = &photo[photo.len() / 2..photo.len() / 2 + 32];
    assert!(!sealed.windows(3).any(|bytes| bytes == [0xFF, 0xD8, 0xFF]));
    assert!(!sealed.windows(middle.len()).any(|bytes| bytes == middle));
}

/// The photos `organization` holds.
async fn held_photos(pool: &sqlx::PgPool, organization: OrganizationId) -> i64 {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    sqlx::query_scalar("SELECT count(*) FROM candidate_photos")
        .fetch_one(&mut *transaction)
        .await
        .expect("a count")
}

/// When the queue next looks at the photos of `organization`.
async fn due_of(pool: &sqlx::PgPool, organization: OrganizationId) -> OffsetDateTime {
    let mut transaction = organization_transaction(pool, organization)
        .await
        .expect("a transaction");
    photos::load_due(&mut transaction)
        .await
        .expect("the time due")
        .expect("a photo")
}

/// The time `text` writes in RFC 3339.
fn at(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).expect("a time")
}

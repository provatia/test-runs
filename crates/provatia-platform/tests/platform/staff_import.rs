//! The import of staff members from comma-separated values: the staff
//! members it creates and assigns, the invitation links it answers with, and
//! the files it refuses whole.

use std::collections::BTreeMap;

use provatia_platform::access::Role;
use provatia_platform::staff::{self, NewStaffMember};
use provatia_service_testing::LogCapture;
use reqwest::header::CONTENT_TYPE;
use reqwest::{Method, StatusCode, Url};
use serde_json::{Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::instance::{Answer, Instance, PASSWORD, PUBLIC_URL, SendChecked, wait_for_locks};
use crate::support::{audit_trail, signed_in, staff_member_id, transaction_of_the_organization};

/// The line that names the columns of a file.
const COLUMNS: &str = "name,email_address,roles,examination,room\r\n";

/// The answer to an import of `rows`, with new links when `query` asks.
async fn import(instance: &Instance, session: &str, query: &str, rows: &[&str]) -> Answer {
    instance
        .with_session(
            Method::POST,
            &format!("/v1/staff-members/import{query}"),
            session,
        )
        .header(CONTENT_TYPE, "text/csv")
        .body(format!("{COLUMNS}{}\r\n", rows.join("\r\n")))
        .send_checked()
        .await
}

/// The secret of the link in the file `answer`, a success, by the address of
/// each of its rows with one, whose links expire 72 hours after they were made.
fn links(answer: &Answer) -> Vec<(String, String)> {
    assert_eq!(answer.status(), StatusCode::OK, "{}", answer.text());
    answer
        .columns(["email_address", "invitation_link", "expires_at"])
        .into_iter()
        .filter(|[_, link, _]| !link.is_empty())
        .map(|[address, link, expires_at]| {
            let expires_at = OffsetDateTime::parse(&expires_at, &Rfc3339).expect("a moment");
            let valid_for = expires_at - OffsetDateTime::now_utc();
            assert!((71..=72).contains(&valid_for.whole_hours()), "{valid_for}");
            let link = Url::parse(&link).expect("a URL");
            let page = link.as_str().split('#').next().expect("a page");
            assert_eq!(page, format!("{PUBLIC_URL}invitation"));
            (address, link.fragment().expect("a secret").to_owned())
        })
        .collect()
}

/// The address in each row of the file `answer` without a link, and whether it
/// says when the link given before expires.
fn waiting(answer: &Answer) -> Vec<(String, bool)> {
    answer
        .columns(["email_address", "invitation_link", "expires_at"])
        .into_iter()
        .filter(|[_, link, _]| link.is_empty())
        .map(|[address, _, expires_at]| (address, !expires_at.is_empty()))
        .collect()
}

/// The row and the column of each fault of `answer`, a refusal of rows.
fn places(answer: &Answer) -> Vec<(u64, String)> {
    assert_eq!(
        answer.status(),
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        answer.text()
    );
    answer.json::<Value>()["errors"]
        .as_array()
        .expect("the faults")
        .iter()
        .map(|fault| {
            let column = fault["column_name"].as_str().expect("a column");
            (fault["row"].as_u64().expect("a row"), column.to_owned())
        })
        .collect()
}

/// The staff members, by name, each with their identifier, their roles, and
/// the rooms they are assigned to.
async fn staff(
    instance: &Instance,
    session: &str,
) -> BTreeMap<String, (String, Value, Vec<String>)> {
    let listed: Value = instance
        .get("/v1/staff-members?limit=100", session)
        .await
        .json();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    listed["data"]
        .as_array()
        .expect("a page")
        .iter()
        .map(|member| {
            let assignments = member["assignments"].as_array().expect("assignments");
            let rooms = assignments.iter().map(|held| text(&held["room"])).collect();
            (
                text(&member["display_name"]),
                (text(&member["id"]), member["roles"].clone(), rooms),
            )
        })
        .collect()
}

/// The identifier of an examination `title`, a draft.
async fn examination(instance: &Instance, session: &str, title: &str) -> String {
    let created = instance
        .post(
            "/v1/examinations",
            session,
            &json!({
                "title": title,
                "test": "tst_01m92px12yf8qvgv88322cfnjs",
                "test_version": 1,
                "opens_at": "2047-01-11T08:00:00Z",
                "closes_at": "2047-01-11T10:00:00Z",
                "attempt_limit": 1,
            }),
        )
        .await;
    assert_eq!(created.status(), StatusCode::CREATED, "{}", created.text());
    created.json::<Value>()["id"]
        .as_str()
        .expect("an identifier")
        .to_owned()
}

/// platform/staff#Invigilator of two rooms
/// platform/staff#File imported again with another room
/// platform/staff#Links handed out before a second import
#[tokio::test]
async fn rows_with_one_address_are_one_staff_member_whom_a_second_import_assigns_more() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    examination(&instance, &session, "Final 2027").await;
    let mut rows = vec![
        "Sari Dewi,sari@example.org,invigilator,Final 2027,Lab 2",
        "Sari Dewi,Sari@Example.org,invigilator,Final 2027,Lab 3",
        "Budi Santoso,budi@example.org,marker;author,,",
    ];

    let first = import(&instance, &session, "", &rows).await;

    let handed_out = links(&first);
    let addresses: Vec<&str> = handed_out.iter().map(|link| link.0.as_str()).collect();
    assert_eq!(
        addresses,
        ["sari@example.org", "Sari@Example.org", "budi@example.org"]
    );
    assert_eq!(handed_out[0].1, handed_out[1].1, "one link for Sari");
    let created = staff(&instance, &session).await;
    let (sari, roles, rooms) = &created["Sari Dewi"];
    assert_eq!(*roles, json!(["invigilator"]));
    assert_eq!(*rooms, ["Lab 2", "Lab 3"]);
    let (budi, roles, rooms) = &created["Budi Santoso"];
    assert_eq!(*roles, json!(["author", "marker"]));
    assert_eq!(*rooms, [""; 0]);
    let trail = audit_trail(&instance).await;
    let imported: Vec<_> = trail[trail.len() - 2..]
        .iter()
        .map(|(_, action, resource)| (action.as_str(), resource))
        .collect();
    assert_eq!(imported.len(), 2);
    assert!(imported.contains(&("staff.create", sari)), "{imported:?}");
    assert!(imported.contains(&("staff.create", budi)), "{imported:?}");

    rows.push("Sari Dewi,sari@example.org,invigilator,Final 2027,Lab 4");
    let second = import(&instance, &session, "", &rows).await;

    assert_eq!(links(&second), []);
    let [sari_named, .., sari_again] = &waiting(&second)[..] else {
        panic!("the second import names nobody");
    };
    let of_sari = ("sari@example.org".to_owned(), true);
    assert_eq!([sari_named, sari_again], [&of_sari; 2]);
    let after = staff(&instance, &session).await;
    assert_eq!(after.len(), created.len());
    assert_eq!(after["Sari Dewi"].0, *sari);
    assert_eq!(after["Sari Dewi"].2, ["Lab 2", "Lab 3", "Lab 4"]);
    let since: Vec<_> = audit_trail(&instance)
        .await
        .split_off(trail.len())
        .into_iter()
        .map(|(_, action, resource)| (action, resource))
        .collect();
    assert_eq!(since, [("staff.update".to_owned(), sari.clone())]);
    let set = instance.set_password(&handed_out[0].1, PASSWORD).await;
    assert_eq!(set.status(), StatusCode::NO_CONTENT, "{}", set.text());
}

/// platform/staff#Unknown role in one row
/// platform/staff#Another name and another role
/// platform/staff#Deactivated staff member in a file
/// platform/staff#Address of another organisation in a file
#[tokio::test]
async fn an_import_with_a_row_that_is_refused_changes_nothing() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    examination(&instance, &session, "Final 2027").await;
    let neighbor = instance.database.store_organization("Southfield").await;
    instance
        .invite(neighbor, "wayan@example.org", &[Role::Marker])
        .await;
    let held = [
        "Sari Dewi,sari@example.org,invigilator,,",
        "Dian Hartono,dian@example.org,marker,,",
        "Eka Putra,eka@example.org,marker,,",
    ];
    links(&import(&instance, &session, "", &held).await);
    let removed = staff_member_id(&instance, "eka@example.org").await;
    for (address, name_removed) in [("dian@example.org", false), ("eka@example.org", true)] {
        let member = staff_member_id(&instance, address).await;
        let path = format!("/v1/staff-members/{member}");
        let mut requests = vec![(Method::POST, format!("{path}/deactivation"))];
        if name_removed {
            requests.push((Method::DELETE, format!("{path}/name")));
        }
        for (method, path) in requests {
            let done = instance.with_session(method, &path, &session);
            assert_eq!(done.send_checked().await.status(), StatusCode::OK, "{path}");
        }
    }
    let before = (
        staff(&instance, &session).await,
        audit_trail(&instance).await,
    );
    let log = LogCapture::start();
    let fresh = "Budi Santoso,budi@example.org,marker,Final 2027,Lab 2";
    for (row, column) in [
        ("Citra Dewi,citra@example.org,proctor,,", "roles"),
        ("Sari Lestari,sari@example.org,invigilator,,", "name"),
        ("Sari Dewi,SARI@example.org,administrator,,", "roles"),
        ("Dian Hartono,dian@example.org,marker,,", "email_address"),
        ("Wayan,Wayan@example.org,marker,,", "email_address"),
        ("Citra Dewi,citra@example.org,marker,,Lab 2", "room"),
    ] {
        let refused = import(&instance, &session, "", &[fresh, row]).await;
        assert_eq!(places(&refused), [(2, column.to_owned())], "{row}");
        let after = (
            staff(&instance, &session).await,
            audit_trail(&instance).await,
        );
        assert_eq!(after, before, "{row}");
    }
    let administrator = staff_member_id(&instance, "rina@example.org").await;
    let sounded = log.records(|record| {
        record["message"] == "an import named addresses of other organisations"
            && record["actor"] == administrator.as_str()
    });
    assert_eq!(sounded.len(), 1, "{sounded:?}");
    assert_eq!(sounded[0]["rows"], 1);
    assert!(!sounded[0].to_string().contains("example.org"));

    let again = "Eka Putra,eka@example.org,marker,,";
    let created = import(&instance, &session, "", &[fresh, again]).await;

    assert_eq!(links(&created).len(), 2);
    assert_ne!(staff(&instance, &session).await["Eka Putra"].0, removed);
}

/// platform/api-conventions#Staff member's name in a file of another system
#[tokio::test]
async fn a_name_in_another_spelling_is_the_staff_member_s_own() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    for name in ["Ren\u{e9}e", "Rene\u{301}e"] {
        let row = format!("{name},renee@example.org,marker,,");
        let imported = import(&instance, &session, "", &[&row]).await;
        assert_eq!(imported.status(), StatusCode::OK, "{}", imported.text());
    }

    for spelled in ["Ren%C3%A9", "Rene%CC%81"] {
        let path = format!("/v1/staff-members?starts_with={spelled}");
        let listed: Value = instance.get(&path, &session).await.json();
        assert_eq!(listed["data"][0]["display_name"], "Ren\u{e9}e", "{listed}");
    }
}

/// platform/staff#Two examinations of one title
/// platform/staff#Closed examination in a file
#[tokio::test]
async fn a_row_names_an_examination_of_the_organization_that_is_not_closed() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    examination(&instance, &session, "Final 2027").await;
    let second = examination(&instance, &session, "Final 2027").await;
    let closed = examination(&instance, &session, "Midterm").await;
    sqlx::query(
        "UPDATE examinations SET state = 'closed', delivery_id = 'dlv_1' WHERE title = 'Midterm'",
    )
    .execute(&instance.database.pool)
    .await
    .expect("the examination closed");
    let neighbor = instance.database.store_organization("Southfield").await;
    let of_neighbor = instance
        .staff_session(neighbor, "wayan@example.org", &[Role::Administrator])
        .await;
    let elsewhere = examination(&instance, &of_neighbor, "Resit 2027").await;
    let row = |named: &str| format!("Sari Dewi,sari@example.org,invigilator,{named},");

    let rows = ["Final 2027", "Midterm", &closed, &elsewhere, "Resit 2027"].map(row);
    let refused = import(
        &instance,
        &session,
        "",
        &rows.each_ref().map(String::as_str),
    )
    .await;

    let all: Vec<_> = (1..=5).map(|row| (row, "examination".to_owned())).collect();
    assert_eq!(places(&refused), all);
    let errors = &refused.json::<Value>()["errors"];
    let detail = |place: usize| {
        errors[place]["detail"]
            .as_str()
            .expect("a detail")
            .to_owned()
    };
    assert!(detail(0).contains("several"), "{errors}");
    for place in 2..5 {
        assert_eq!(detail(place), detail(1), "{errors}");
    }

    links(&import(&instance, &session, "", &[&row(&second)]).await);

    let member = staff_member_id(&instance, "sari@example.org").await;
    let sari: Value = instance
        .get(&format!("/v1/staff-members/{member}"), &session)
        .await
        .json();
    assert_eq!(
        sari["assignments"],
        json!([{ "examination": second, "room": null }])
    );
}

/// platform/staff#Answer that was lost
#[tokio::test]
async fn new_links_replace_those_of_the_staff_members_who_have_not_enrolled() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let rows = [
        "Ani Wijaya,ani@example.org,marker,,",
        "Budi Santoso,budi@example.org,marker,,",
        "Citra Dewi,citra@example.org,marker,,",
    ];
    let first = links(&import(&instance, &session, "", &rows).await);
    let ani = instance.enroll(&first[0].1, "ani@example.org").await;
    // Budi, or whoever holds his link, got as far as a password.
    let set = instance.set_password(&first[1].1, PASSWORD).await;
    assert_eq!(set.status(), StatusCode::NO_CONTENT);
    let created = staff(&instance, &session).await;
    sqlx::query(
        "UPDATE sign_in_links SET expires_at = now()
         WHERE staff_member_id = (
           SELECT staff_member_id FROM staff_members WHERE email_address = 'citra@example.org'
         )",
    )
    .execute(&instance.database.pool)
    .await
    .expect("Citra's invitation expires");
    let trail = audit_trail(&instance).await.len();

    let again = import(&instance, &session, "", &rows).await;

    assert_eq!(links(&again), []);
    assert_eq!(
        waiting(&again),
        [
            ("budi@example.org".to_owned(), true),
            ("citra@example.org".to_owned(), false)
        ]
    );
    assert_eq!(audit_trail(&instance).await.len(), trail);

    let second = links(&import(&instance, &session, "?new_links=true", &rows).await);

    let addresses: Vec<&str> = second.iter().map(|link| link.0.as_str()).collect();
    assert_eq!(addresses, ["budi@example.org", "citra@example.org"]);
    assert_eq!(staff(&instance, &session).await, created);
    let since: Vec<_> = audit_trail(&instance)
        .await
        .split_off(trail)
        .into_iter()
        .map(|(_, action, resource)| (action, resource))
        .collect();
    let of = |name: &str| ("staff.reset".to_owned(), created[name].0.clone());
    assert_eq!(since.len(), 2, "{since:?}");
    assert!(since.contains(&of("Budi Santoso")) && since.contains(&of("Citra Dewi")));
    for (_, secret) in &first[1..] {
        let refused = instance.set_password(secret, PASSWORD).await;
        assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);
    }
    let unset = instance.start_enrollment(&second[0].1).await;
    assert_eq!(unset.status(), StatusCode::CONFLICT, "{}", unset.text());
    for (_, secret) in &second {
        let set = instance.set_password(secret, PASSWORD).await;
        assert_eq!(set.status(), StatusCode::NO_CONTENT);
    }
    instance.signed_in(&ani).await;
}

/// Both wait for the organisation, so that neither has read what the other
/// writes.
///
/// platform/staff#File sent twice at once
#[tokio::test]
async fn a_file_sent_twice_at_once_creates_each_staff_member_once() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let rows: Vec<String> = (0..100)
        .map(|number| format!("Dewi {number},dewi-{number}@example.org,marker,,"))
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    let (mut held, organization) = transaction_of_the_organization(&instance).await;
    sqlx::query("SELECT FROM organizations WHERE organization_id = $1 FOR NO KEY UPDATE")
        .bind(organization.uuid())
        .execute(&mut *held)
        .await
        .expect("the organisation is locked");

    let (first, second, ()) = tokio::join!(
        import(&instance, &session, "", &rows),
        import(&instance, &session, "", &rows),
        async {
            wait_for_locks(&instance.database.pool, 2).await;
            held.rollback().await.expect("the organisation is free");
        },
    );

    let mut issued = [links(&first).len(), links(&second).len()];
    issued.sort_unstable();
    assert_eq!(issued, [0, 100]);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM staff_members")
        .fetch_one(&instance.database.pool)
        .await
        .expect("the staff members");
    assert_eq!(count, 101);
}

/// Each import waits for the address in the middle of its file, so that it
/// holds those it inserted before.
#[tokio::test]
async fn two_organizations_that_import_the_same_addresses_in_opposite_orders_wait_one_way() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    let (mut held, organization) = transaction_of_the_organization(&instance).await;
    let neighbor = instance.database.store_organization("Southfield").await;
    let of_neighbor = instance
        .staff_session(neighbor, "wayan@example.org", &[Role::Administrator])
        .await;
    staff::invite(
        &mut held,
        organization,
        &NewStaffMember {
            email_address: &"budi-2@example.org".parse().expect("an address"),
            display_name: &"Budi".parse().expect("a name"),
            roles: &[Role::Marker],
        },
    )
    .await
    .expect("the address is held");
    let row = |number| format!("Budi,budi-{number}@example.org,marker,,");
    let rows = [1, 2, 3].map(row);
    let mut rows = rows.each_ref().map(String::as_str);
    let ordered = rows;
    rows.reverse();

    let (first, second, ()) = tokio::join!(
        import(&instance, &session, "", &ordered),
        import(&instance, &of_neighbor, "", &rows),
        async {
            wait_for_locks(&instance.database.pool, 2).await;
            held.rollback().await.expect("the address is free");
        },
    );

    let mut statuses = [first.status(), second.status()];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::OK, StatusCode::UNPROCESSABLE_ENTITY],
        "{} {}",
        first.text(),
        second.text()
    );
}

#[tokio::test]
async fn a_staff_member_holds_at_most_1000_assignments_after_an_import() {
    let (instance, session) = signed_in(&[Role::Administrator]).await;
    examination(&instance, &session, "Final 2027").await;
    let rows: Vec<String> = (1..=1001)
        .map(|room| format!("Sari Dewi,sari@example.org,invigilator,Final 2027,Lab {room}"))
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();

    let refused = import(&instance, &session, "", &rows).await;
    assert_eq!(places(&refused)[0], (1, "examination".to_owned()));
    assert!(!staff(&instance, &session).await.contains_key("Sari Dewi"));

    links(&import(&instance, &session, "", &rows[1..]).await);
    assert_eq!(staff(&instance, &session).await["Sari Dewi"].2.len(), 1000);
}

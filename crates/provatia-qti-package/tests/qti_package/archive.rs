use std::error::Error;

use bytes::Bytes;
use provatia_qti_package::{Limits, Package};

use crate::support;

/// qti/content-packages#Path traversal entry
#[test]
fn an_entry_outside_the_package_is_rejected_and_writes_no_file() {
    let mut files = provatia_service_testing::content::files();
    files.push(("../../etc/passwd".to_owned(), b"x".to_vec()));
    let archive = support::archive(&files);
    let before = support::files_on_disk();
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        ["../../etc/passwd: the entry's path leaves the package"]
    );
    assert_eq!(support::files_on_disk(), before, "no file is written");
}

/// qti/content-packages#Path traversal entry
#[test]
fn a_directory_entry_outside_the_package_is_rejected() {
    let archive = support::archive_with_directories(
        &provatia_service_testing::content::files(),
        &["./", "items/", "../../etc/"],
    );
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        ["../../etc/: the entry's path leaves the package"]
    );
}

/// What is said of an entry whose name a file system may refuse.
const REFUSED_NAME: &str = "the entry's name holds a colon, a backslash, a control character, U+FFFE, or U+FFFF, or is longer than 1024 bytes, which a file system may refuse";

/// qti/content-packages#Entry name with a colon or a backslash
/// qti/content-packages#Entry name with a control character
/// qti/content-packages#Entry name with a character that XML has none of
#[test]
fn an_entry_whose_name_a_file_system_may_refuse_is_rejected() {
    let mut files = provatia_service_testing::content::files();
    files.push(("images/ratio 1:2.png".to_owned(), b"x".to_vec()));
    files.push((r"images\mars.png".to_owned(), b"x".to_vec()));
    files.push(("images/a\nb.png".to_owned(), b"x".to_vec()));
    files.push(("images/a\u{ffff}b.png".to_owned(), b"x".to_vec()));
    let archive = support::archive_with_directories(&files, &["images\t/"]);
    let named = [
        "images/ratio 1:2.png",
        r"images\mars.png",
        r"images/a\u{a}b.png",
        r"images/a\u{ffff}b.png",
        r"images\u{9}/",
    ];
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        named.map(|name| format!("{name}: {REFUSED_NAME}"))
    );
}

/// qti/content-packages#Entry name of more than 1,024 bytes
#[test]
fn an_entry_whose_name_is_too_long_is_rejected() {
    let mut files = provatia_service_testing::content::files();
    let name = format!("images/{}.png", "a".repeat(1_014));
    files.push((name.clone(), b"x".to_vec()));
    assert_eq!(name.len(), 1_025);
    assert_eq!(
        support::rejections(&support::archive(&files), Limits::default()),
        [format!("{}…: {REFUSED_NAME}", &name[..1_024])]
    );
}

/// The archive `bytes` with the field at `offset` of the central directory
/// header of the entry `name` given `value`.
fn with_header_field(bytes: &Bytes, name: &str, offset: usize, value: &[u8]) -> Bytes {
    let mut archive = bytes.to_vec();
    // The name follows the 46 bytes of fixed fields, and is found last in
    // the central directory (PKWARE APPNOTE, section 4.3.12).
    let named = archive
        .windows(name.len())
        .rposition(|window| window == name.as_bytes())
        .expect("the archive names the entry");
    let header = named - 46;
    assert!(
        archive[header..].starts_with(b"PK\x01\x02"),
        "{name} has a header"
    );
    archive[header + offset..header + offset + value.len()].copy_from_slice(value);
    Bytes::from(archive)
}

/// qti/content-packages#Encrypted entry
#[test]
fn an_entry_that_is_encrypted_or_larger_than_it_states_is_rejected_by_its_name() {
    let name = "styles/planets.css";
    let archive = support::archive(&provatia_service_testing::content::files());
    let bytes = provatia_service_testing::content::file(name);
    let size = u32::try_from(bytes.len()).expect("the size fits");
    // The flags, whose first bit is that of encryption, and the size
    // (sections 4.4.4 and 4.4.9).
    let encrypted = with_header_field(&archive, name, 8, &[1, 0]);
    let larger = with_header_field(&archive, name, 24, &(size - 1).to_le_bytes());
    for archive in [encrypted, larger] {
        assert_eq!(
            support::rejections(&archive, Limits::default()),
            ["styles/planets.css: the entry cannot be read"]
        );
    }
    let smaller = with_header_field(&archive, name, 24, &(size + 1).to_le_bytes());
    let package = Package::read(&smaller, Limits::default()).expect("the planets package reads");
    let file = package.file(name).expect("the package holds the file");
    assert_eq!(
        (file.size(), file.bytes()),
        (u64::from(size), Bytes::from(bytes)),
        "the size is that of the bytes, whatever the entry states"
    );
}

/// qti/content-packages#Directory archived in place of its content
#[test]
fn an_archive_without_a_manifest_at_its_root_is_rejected_naming_the_nearest() {
    let without = support::text_archive(&[("notes.txt", "")]);
    let directory = support::text_archive(&[
        ("a/b/imsmanifest.xml", ""),
        ("planets/2025/imsmanifest.xml", ""),
        ("planets/imsmanifest.xml", ""),
        ("planets/test.xml", ""),
    ]);
    let rejections =
        [without, directory].map(|archive| support::rejections(&archive, Limits::default()));
    assert_eq!(
        rejections,
        [
            ["the package has no imsmanifest.xml at its root"],
            [
                "the package has no imsmanifest.xml at its root, but one at planets/imsmanifest.xml: archive what that directory holds, and not the directory"
            ],
        ]
    );
}

/// qti/content-packages#Symbolic link
#[test]
fn a_symbolic_link_is_rejected() {
    let archive = support::archive_with_link(
        &provatia_service_testing::content::files(),
        "images/link.png",
        "/etc/passwd",
        &[],
    );
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        ["images/link.png: the entry is a symbolic link"]
    );
}

/// The failure that rejects the whole of `archive`, with its cause.
fn unreadable(archive: &Bytes) -> String {
    let error = Package::read(archive, Limits::default()).expect_err("the archive is rejected");
    let [rejection] = error.rejections() else {
        panic!("the archive is the one problem: {error}")
    };
    assert!(rejection.file.is_none(), "{rejection}");
    let cause = rejection.failure.source().expect("the failure has a cause");
    format!("{}: {cause}", rejection.failure)
}

/// qti/content-packages#Two entries of one name
#[test]
fn an_archive_with_two_entries_of_one_name_is_rejected() {
    let mut files = provatia_service_testing::content::files();
    files.push((
        "styles/jupiter.css".to_owned(),
        b"p { color: red }".to_vec(),
    ));
    let archive = support::patched(
        &support::archive(&files),
        b"styles/jupiter.css",
        b"styles/planets.css",
    );
    assert_eq!(
        unreadable(&archive),
        "the package is not a readable ZIP archive: two of its entries have one name"
    );
}

/// qti/content-packages#Two entries that share data
#[test]
fn an_archive_with_two_entries_that_share_data_is_rejected() {
    let archive = support::archive_sharing_data(
        &provatia_service_testing::content::files(),
        "images/mars.png",
        "images/phobos.png",
    );
    assert_eq!(
        unreadable(&archive),
        "the package is not a readable ZIP archive: two of its entries share data"
    );
}

/// qti/content-packages#Decompression bomb
#[test]
fn a_file_that_expands_beyond_the_limit_stops_reading() {
    let mut files = provatia_service_testing::content::files();
    files.insert(0, ("./images/zeros.png".to_owned(), vec![0; 10_000]));
    let limits = Limits {
        file_bytes: 5_000,
        package_bytes: u64::MAX,
        ..Limits::default()
    };
    assert_eq!(
        support::rejections(&support::archive(&files), limits),
        ["./images/zeros.png: the file expands beyond the limit of 5000 bytes for one file"],
        "reading stops at the first file past the limit, before images/mars.png, which passes it too, and names the entry as written"
    );
}

#[test]
fn an_archive_whose_largest_file_and_entries_are_at_the_limits_is_read() {
    let files = provatia_service_testing::content::files();
    let largest = files.iter().map(|(_, bytes)| bytes.len()).max();
    let limits = Limits {
        file_bytes: u64::try_from(largest.expect("the package has files"))
            .expect("a length fits in 64 bits"),
        entries: files.len(),
        ..Limits::default()
    };
    Package::read(&support::archive(&files), limits).expect("the archive is within the limits");
}

/// qti/content-packages#Package expanding beyond its limit
#[test]
fn files_that_together_expand_beyond_the_limit_stop_reading() {
    let files: Vec<(String, Vec<u8>)> = ["a.txt", "b.txt", "c.txt"]
        .map(|name| (name.to_owned(), vec![0; 4_000]))
        .into();
    let limits = Limits {
        package_bytes: 10_000,
        ..Limits::default()
    };
    assert_eq!(
        support::rejections(&support::archive(&files), limits),
        ["c.txt: the files expand beyond the limit of 10000 bytes for a package"]
    );
}

/// qti/content-packages#Entries of a wrong checksum expanding beyond the limit
#[test]
fn entries_that_prove_unreadable_count_as_far_as_they_expanded() {
    let names = ["a.txt", "b.txt", "c.txt", "d.txt"];
    let files: Vec<(String, Vec<u8>)> = names.map(|name| (name.to_owned(), vec![0; 4_000])).into();
    // The checksum is a field of the header (section 4.4.7).
    let archive = names
        .iter()
        .fold(support::archive(&files), |archive, name| {
            with_header_field(&archive, name, 16, &[0; 4])
        });
    let limits = Limits {
        package_bytes: 10_000,
        ..Limits::default()
    };
    assert_eq!(
        support::rejections(&archive, limits),
        [
            "a.txt: the entry cannot be read",
            "b.txt: the entry cannot be read",
            "c.txt: the files expand beyond the limit of 10000 bytes for a package",
        ]
    );
}

/// qti/content-packages#Too many entries
#[test]
fn an_archive_of_more_entries_than_the_limit_is_rejected_before_any_is_read() {
    // Empty entries stored without compression keep the archive of 65,536
    // entries quick to write.
    let mut files: Vec<(String, Vec<u8>)> = (0..65_535)
        .map(|index| (index.to_string(), Vec::new()))
        .collect();
    files.push(("../escape.txt".to_owned(), Vec::new()));
    assert_eq!(
        support::rejections(&support::stored_archive(&files), Limits::default()),
        ["the archive holds more than 65535 entries"],
        "no entry is read: the one outside the package is not reported"
    );
}

#[test]
fn the_entries_of_an_archive_of_either_format_are_checked_against_the_limit() {
    let files: Vec<(String, Vec<u8>)> = ["a.txt", "b.txt", "../escape.txt"]
        .map(|name| (name.to_owned(), Vec::new()))
        .into();
    let limits = Limits {
        entries: 2,
        ..Limits::default()
    };
    let expected = ["the archive holds more than 2 entries"];
    for archive in [
        support::stored_archive(&files),
        support::zip64_archive(&files),
    ] {
        assert_eq!(support::rejections(&archive, limits), expected);
    }
}

#[test]
fn an_archive_of_the_zip64_format_is_read() {
    let files = provatia_service_testing::content::files();
    let package = Package::read(&support::zip64_archive(&files), Limits::default())
        .expect("the planets package reads");
    assert_eq!(package.items().len(), 3);
}

#[test]
fn an_archive_without_an_end_of_central_directory_is_unreadable() {
    let archive = support::archive(&provatia_service_testing::content::files());
    let end = archive.len() - 1;
    let failure = unreadable(&archive.slice(..end));
    assert!(
        failure.starts_with("the package is not a readable ZIP archive: "),
        "{failure}"
    );
}

#[test]
fn a_stored_file_is_a_slice_of_the_archive() {
    let files = provatia_service_testing::content::files();
    let archive = support::stored_archive(&files);
    let package = Package::read(&archive, Limits::default()).expect("the planets package reads");
    let (_, expected) = files
        .iter()
        .find(|(name, _)| name == "images/mars.png")
        .expect("the planets package holds the image");
    let image = package
        .file("images/mars.png")
        .expect("the package holds the image")
        .bytes();
    assert_eq!(image, expected);
    assert!(
        archive.as_ptr_range().contains(&image.as_ptr()),
        "the image's bytes lie in the archive's memory"
    );
}

#[test]
fn a_compressed_file_is_expanded_anew_each_time_its_bytes_are_asked_for() {
    // DEFLATE writes one byte in three.
    let more_than_doubled = "images/starfield.png";
    let mut files = provatia_service_testing::content::files();
    for (name, bytes) in &mut files {
        if name == more_than_doubled {
            *bytes = b"?".to_vec();
        }
    }
    let archive = support::archive(&files);
    let package = Package::read(&archive, Limits::default()).expect("the planets package reads");
    for (name, expected) in &files {
        let file = package.file(name).expect("the package holds the file");
        let (first, second) = (file.bytes(), file.bytes());
        assert_eq!(first, expected, "{name}");
        assert_eq!(second, expected, "{name} again");
        assert_eq!(
            usize::try_from(file.size()),
            Ok(expected.len()),
            "the size of {name}"
        );
        assert_eq!(
            first.as_ptr() == second.as_ptr(),
            name == more_than_doubled,
            "{name} is held expanded if compressing it more than doubled it"
        );
    }
}

#[test]
fn a_stored_file_whose_bytes_do_not_match_its_checksum_is_rejected() {
    let files = provatia_service_testing::content::files();
    let stylesheet = provatia_service_testing::content::file("styles/planets.css");
    let mut archive = support::stored_archive(&files).to_vec();
    let at = archive
        .windows(stylesheet.len())
        .position(|window| window == stylesheet.as_slice())
        .expect("the archive stores the stylesheet as it is");
    archive[at] ^= 1;
    assert_eq!(
        support::rejections(&Bytes::from(archive), Limits::default()),
        ["styles/planets.css: the entry cannot be read"]
    );
}

#[test]
fn every_problem_of_the_archive_is_reported() {
    let mut files = provatia_service_testing::content::files();
    files.push(("../escape.txt".to_owned(), b"x".to_vec()));
    files.push(("./test.xml".to_owned(), b"<other/>".to_vec()));
    let archive = support::archive_with_link(&files, "link", "/etc/passwd", &[]);
    assert_eq!(
        support::rejections(&archive, Limits::default()),
        [
            "../escape.txt: the entry's path leaves the package",
            "./test.xml: the entry has the path of the entry test.xml",
            "link: the entry is a symbolic link",
        ]
    );
}

/// The defaults of "Archive limits", "Limit on all files", and "Memory for
/// the documents" in `qti/content-packages`.
#[test]
fn a_caller_that_sets_no_limits_reads_within_those_of_the_spec() {
    assert_eq!(
        Limits::default(),
        Limits {
            entries: 65_535,
            file_bytes: 100_000_000,
            package_bytes: 500_000_000,
            document_memory_bytes: 1_000_000_000,
        }
    );
}

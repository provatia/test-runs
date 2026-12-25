// The package of the documentation's examples, `doc/planets/`, as the bytes
// of a ZIP archive: a test whose section refers to the item
// `items/mars.xml` and to the section document `sections/moons.xml`, which
// refers to an item and to the LTI resource link `links/deimos.lti`; an
// item that presents the stimulus `stimuli/red-planet.xml`, is scored by
// the template `rptemplates/half-credit.xml`, and is described by the
// external metadata `metadata/mars.lom`; and the outcome declaration
// `outcomes/score.xml`. An example includes it as an expression, with
// `let archive: Vec<u8> = include!(...)`.
{
    use std::io::Write;

    let files = [
        ("imsmanifest.xml", include_str!("planets/imsmanifest.xml")),
        ("test.xml", include_str!("planets/test.xml")),
        ("sections/moons.xml", include_str!("planets/sections/moons.xml")),
        ("items/mars.xml", include_str!("planets/items/mars.xml")),
        ("items/phobos.xml", include_str!("planets/items/phobos.xml")),
        ("stimuli/red-planet.xml", include_str!("planets/stimuli/red-planet.xml")),
        ("rptemplates/half-credit.xml", include_str!("planets/rptemplates/half-credit.xml")),
        ("outcomes/score.xml", include_str!("planets/outcomes/score.xml")),
        ("links/deimos.lti", include_str!("planets/links/deimos.lti")),
        ("metadata/mars.lom", include_str!("planets/metadata/mars.lom")),
    ];
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in files {
        archive.start_file(name, zip::write::SimpleFileOptions::default())?;
        archive.write_all(text.as_bytes())?;
    }
    archive.finish()?.into_inner()
}

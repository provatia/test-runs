//! Writes the types of the kernel's messages from the description of its API,
//! which the kernel's handlers generate, so that this client cannot disagree
//! with the kernel: each schema that a management endpoint names, under its
//! name. `src/messages.rs` holds them, and the few written by hand.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::{env, fs};

use serde_json::{Map, Value};

const DESCRIPTION: &str = "../../docs/kernel-api/openapi.json";

/// The schemas that give no type of their name: five whose types are written
/// by hand, since they say more than the description or read it otherwise, and
/// two that `ADAPTED` holds under another.
const NOT_WRITTEN: [&str; 7] = [
    "AttemptSummary",
    "Code",
    "Event",
    "EventPage",
    "EventResource",
    "Problem",
    "QtiValue",
];

/// The types that take a schema otherwise than whole and by its name: the
/// type, its schema, and the members that it leaves out, which are passed over
/// as they arrive and never held.
const ADAPTED: [(&str, &str, &[&str]); 5] = [
    ("Attempt", "Attempt", &["pnp_document"]),
    ("AttemptResult", "AttemptResult", &["pnp_document"]),
    ("Import", "Import", &["assets"]),
    ("ProblemCode", "Code", &[]),
    (
        "ScoredItem",
        "ItemResult",
        &["comment", "duration", "num_attempts", "template_values"],
    ),
];

/// The members whose type whoever reads the message chooses: the type that
/// holds the member, the member, the name of its type, and what that is where
/// the reader does not choose.
const CHOSEN: [(&str, &str, &str, &str); 4] = [
    ("AttemptResult", "items", "Items", "Vec<ItemResult>"),
    ("ContentObject", "id", "Id", "ContentId"),
    ("ContentSummary", "id", "Id", "ContentId"),
    ("ScoredItem", "responses", "Responses", "IgnoredAny"),
];

/// The enumerations that a later kernel may add values to.
const OPEN: [&str; 4] = ["Feature", "ProblemCode", "Scope", "TrailKind"];

/// The type of a string, or of each of several, by the member that holds it.
fn string(member: &str) -> &'static str {
    match member {
        "candidate" => "CandidateId",
        "client_secret" | "token" => "Secret",
        "kind" => "ContentKind",
        "awaiting_scores" | "chosen_by" | "identifier" | "item_references" | "outcome"
        | "sections_cut_short" | "test_part" | "unit" | "unsettled_outcomes" | "variable" => {
            "QtiIdentifier"
        }
        _ => "String",
    }
}

/// The type of a content object by the member that holds it: an import says
/// which kind each has.
fn content_object(member: &str) -> &'static str {
    match member {
        "items" => "ContentObject<ItemId>",
        "sections" => "ContentObject<SectionId>",
        "stimuli" => "ContentObject<StimulusId>",
        "tests" => "ContentObject<TestId>",
        _ => "ContentObject",
    }
}

const DERIVED: &str = "#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]";

type Schemas = Map<String, Value>;

/// The members of an object by name, each with its schema and whether every
/// such object has it.
type Members<'d> = BTreeMap<&'d str, (&'d Value, bool)>;

fn main() {
    println!("cargo::rerun-if-changed={DESCRIPTION}");
    let text = fs::read_to_string(DESCRIPTION).expect("the description of the kernel's API");
    let description: Value = serde_json::from_str(&text).expect("the description is JSON");
    let schemas = description["components"]["schemas"]
        .as_object()
        .expect("the description has schemas");
    let (mut named, mut requested) = (BTreeSet::new(), BTreeSet::new());
    let paths = description["paths"].as_object().into_iter().flatten();
    for (_, operation) in paths.flat_map(|(_, path)| path.as_object().into_iter().flatten()) {
        if operation["security"][0].get("api_credential").is_some() {
            refer(schemas, operation, &mut named);
            refer(schemas, &operation["requestBody"], &mut requested);
        }
    }
    let whole = named
        .into_iter()
        .filter(|name| !NOT_WRITTEN.contains(name) && !name.starts_with("Page_"))
        .map(|name| (name, name));
    let types: BTreeMap<_, _> = whole
        .chain(ADAPTED.iter().map(|(name, schema, _)| (*name, *schema)))
        .collect();
    let written: Vec<_> = types
        .into_iter()
        .map(|(name, schema)| type_of(schemas, name, &schemas[schema], requested.contains(name)))
        .collect();
    let directory = env::var_os("OUT_DIR").expect("cargo names a directory");
    fs::write(
        PathBuf::from(directory).join("messages.rs"),
        written.concat(),
    )
    .expect("the directory that cargo names takes a file");
}

/// Adds the names of the schemas that `part` of the description refers to, and
/// of those that they refer to.
fn refer<'d>(schemas: &'d Schemas, part: &'d Value, names: &mut BTreeSet<&'d str>) {
    if let Some(name) = referred(part)
        && names.insert(name)
    {
        refer(schemas, &schemas[name], names);
    }
    match part {
        Value::Object(members) => members
            .values()
            .for_each(|member| refer(schemas, member, names)),
        Value::Array(parts) => parts.iter().for_each(|part| refer(schemas, part, names)),
        _ => {}
    }
}

/// The name of the schema that `schema` refers to, if it only does that.
fn referred(schema: &Value) -> Option<&str> {
    schema["$ref"]
        .as_str()?
        .strip_prefix("#/components/schemas/")
}

/// The Rust of the type `name`, which holds what `schema` describes.
fn type_of(schemas: &Schemas, name: &str, schema: &Value, is_requested: bool) -> String {
    let documentation = documentation(schema);
    if schema["type"] == "string" && name.ends_with("Id") {
        return format!("identifier!({documentation} {name});\n");
    }
    let written = if let Some(values) = schema["enum"].as_array() {
        enumeration(name, values)
    } else if schema["type"] == "string" {
        format!("pub type {name} = String;\n")
    } else if let Some(union) = union(schemas, name, schema) {
        union
    } else {
        structure(name, members(schemas, schema), is_requested)
    };
    documentation + &written
}

fn documentation(schema: &Value) -> String {
    match schema["description"].as_str() {
        Some(text) => format!("#[doc = {text:?}]\n"),
        None => String::new(),
    }
}

fn enumeration(name: &str, values: &[Value]) -> String {
    let values = || values.iter().filter_map(Value::as_str);
    let variants: Vec<_> = values()
        .map(|value| format!("#[serde(rename = {value:?})] {},", variant(value)))
        .collect();
    let names: Vec<_> = values()
        .map(|value| format!("Self::{} => {value:?},", variant(value)))
        .collect();
    let (derived, other, receiver, returned, its_name) = if OPEN.contains(&name) {
        let other = "/// One that a later kernel added.\n#[serde(untagged)] Other(String),";
        ("", other, "&self", "&str", "Self::Other(name) => name,")
    } else {
        ("Copy, ", "", "self", "&'static str", "")
    };
    format!(
        "#[derive({derived}Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum {name} {{ {} {other} }}
        impl {name} {{
            /// Its name in the API.
            #[must_use]
            pub fn as_str({receiver}) -> {returned} {{ match self {{ {} {its_name} }} }}
        }}
        impl fmt::Display for {name} {{
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {{ f.write_str(self.as_str()) }}
        }}\n",
        variants.concat(),
        names.concat(),
    )
}

/// The name of a variant for `value`: `ResultFinalized` for
/// `result.finalized`.
fn variant(value: &str) -> String {
    let words = value.split(|separator: char| !separator.is_ascii_alphanumeric());
    let words: Vec<_> = words
        .map(|word| word[..1].to_uppercase() + &word[1..])
        .collect();
    words.concat()
}

/// The Rust of a type of several forms: each a schema of its own, told apart
/// by its members, or each with a `kind`. None where a form has no name.
fn union(schemas: &Schemas, name: &str, schema: &Value) -> Option<String> {
    let forms = schema["oneOf"].as_array()?;
    let mut told = "untagged";
    let mut variants = Vec::new();
    for form in forms {
        variants.push(if let Some(name) = referred(form) {
            format!("{name}({name}),")
        } else {
            told = "tag = \"kind\"";
            let kind = form["properties"]["kind"]["enum"][0].as_str()?;
            let members: Vec<_> = members(schemas, form)
                .into_iter()
                .filter(|(name, _)| *name != "kind")
                .map(|(name, (schema, always))| member("", name, schema, always, false))
                .collect();
            let members = match &members[..] {
                [] => String::new(),
                members => format!("{{ {} }}", members.concat()),
            };
            let documentation = documentation(form);
            let name = variant(kind);
            format!("{documentation}#[serde(rename = {kind:?})] {name} {members},")
        });
    }
    let variants = variants.concat();
    Some(format!(
        "{DERIVED} #[serde({told})] pub enum {name} {{ {variants} }}\n"
    ))
}

/// The members that `schema` describes: those of all its parts, or of any of
/// its forms.
fn members<'d>(schemas: &'d Schemas, schema: &'d Value) -> Members<'d> {
    if let Some(name) = referred(schema) {
        return members(schemas, &schemas[name]);
    }
    if let Some(parts) = schema["allOf"].as_array() {
        let parts = parts.iter().flat_map(|part| members(schemas, part));
        return parts.collect();
    }
    if let Some(forms) = schema["oneOf"].as_array() {
        let forms: Vec<_> = forms.iter().map(|form| members(schemas, form)).collect();
        let is_in_each = |name: &str| {
            let mut found = forms.iter().map(|form| form.get(name));
            found.all(|member| member.is_some_and(|(_, always)| *always))
        };
        let all = forms.iter().flatten();
        return all
            .map(|(name, (schema, _))| (*name, (*schema, is_in_each(name))))
            .collect();
    }
    let required = schema["required"].as_array();
    let is_required = |name: &str| required.is_some_and(|names| names.iter().any(|it| it == name));
    let properties = schema["properties"].as_object();
    properties
        .unwrap_or_else(|| panic!("an object that names no member: {schema}"))
        .iter()
        .map(|(name, member)| (name.as_str(), (member, is_required(name))))
        .collect()
}

fn structure(name: &str, mut members: Members<'_>, is_requested: bool) -> String {
    if let Some((.., left_out)) = ADAPTED.iter().find(|(adapted, ..)| *adapted == name) {
        members.retain(|member, _| !left_out.contains(member));
    }
    let chosen = CHOSEN.iter().find(|(holder, ..)| *holder == name);
    let parameter = chosen.map_or_else(String::new, |(_, _, parameter, default)| {
        format!("<{parameter} = {default}>")
    });
    let written: Vec<_> = members
        .iter()
        .map(|(name, (schema, always))| match chosen {
            Some((_, chosen, parameter, _)) if chosen == name => {
                format!("{}pub {name}: {parameter},\n", documentation(schema))
            }
            _ => member("pub ", name, schema, *always, is_requested),
        })
        .collect();
    let required = members.values().filter(|(_, always)| *always).count();
    let default = if required == 0 {
        "#[derive(Default)]"
    } else {
        ""
    };
    let constructor = if is_requested && (1..members.len()).contains(&required) {
        constructor(name, &members)
    } else {
        String::new()
    };
    format!(
        "{DERIVED} {default} pub struct {name}{parameter} {{ {} }}\n{constructor}",
        written.concat()
    )
}

/// What makes a request of the members that every one has.
fn constructor(name: &str, members: &Members<'_>) -> String {
    let parameters: Vec<_> = (members.iter())
        .filter(|(_, (_, always))| *always)
        .map(|(name, (schema, _))| {
            let rust = rust_type(name, schema);
            let is_number = rust.starts_with(char::is_lowercase);
            format!("{name}: {}{rust}", if is_number { "" } else { "&" })
        })
        .collect();
    let values: Vec<_> = (members.iter())
        .map(|(name, (_, always))| match always {
            true => format!("{name}: {name}.to_owned()"),
            false => format!("{name}: None"),
        })
        .collect();
    let (parameters, values) = (parameters.join(", "), values.join(", "));
    format!(
        "impl {name} {{
            /// One that leaves out whatever it may.
            #[must_use]
            pub fn of({parameters}) -> Self {{ Self {{ {values} }} }}
        }}\n"
    )
}

/// The member `name`: an `Option` where it may be missing, and in a request
/// that can also set it to `null` an `Option` of one.
fn member(visibility: &str, name: &str, schema: &Value, always: bool, requested: bool) -> String {
    let is_null = |schema: &Value| schema == "null" || schema["type"] == "null";
    let nullable = ["type", "oneOf"]
        .iter()
        .filter_map(|word| schema[word].as_array())
        .any(|kinds| kinds.iter().any(is_null));
    let rust = rust_type(name, schema);
    let is_time = rust == "OffsetDateTime";
    let (rust, time) = match (always && !nullable, requested && nullable) {
        (true, _) => (rust, "with = \"time::serde::rfc3339\""),
        (_, true) => (
            format!("Option<Option<{rust}>>"),
            "serialize_with = \"patch\"",
        ),
        _ => (
            format!("Option<{rust}>"),
            "with = \"time::serde::rfc3339::option\"",
        ),
    };
    let missing = if rust.starts_with("Option") {
        "#[serde(default, skip_serializing_if = \"Option::is_none\")]"
    } else {
        ""
    };
    let time = if is_time {
        format!("#[serde({time})]")
    } else {
        String::new()
    };
    let (renamed, name) = match name {
        "break" => ("#[serde(rename = \"break\")]", "current_break"),
        _ => ("", name),
    };
    let documentation = documentation(schema);
    format!("{documentation}{missing}{time}{renamed} {visibility}{name}: {rust},\n")
}

/// The type of the value of the member `name`, where it is there and not
/// `null`.
fn rust_type(name: &str, schema: &Value) -> String {
    match referred(schema) {
        Some("ContentObject") => return content_object(name).to_owned(),
        Some(referred) => return referred.to_owned(),
        None => {}
    }
    if let Some(forms) = schema["oneOf"].as_array() {
        let form = forms.iter().find(|form| form["type"] != "null");
        return rust_type(name, form.expect("a form"));
    }
    let kinds = schema["type"].as_array().into_iter().flatten();
    let kind = kinds
        .chain([&schema["type"]])
        .find_map(|kind| kind.as_str().filter(|kind| *kind != "null"));
    match kind {
        Some("boolean") => "bool".to_owned(),
        Some("number") => "f64".to_owned(),
        Some("string") if schema["format"] == "date-time" => "OffsetDateTime".to_owned(),
        Some("string") => string(name).to_owned(),
        Some("integer") => {
            let sign = if schema["minimum"].as_i64() >= Some(0) {
                "u"
            } else {
                "i"
            };
            let bits = if schema["format"] == "int64" { 64 } else { 32 };
            format!("{sign}{bits}")
        }
        Some("array") => format!("Vec<{}>", rust_type(name, &schema["items"])),
        // One of maps is by the keys of items.
        Some("object") => {
            let value = rust_type(name, &schema["additionalProperties"]);
            let key = if value.starts_with("BTreeMap") {
                "String"
            } else {
                "QtiIdentifier"
            };
            format!("BTreeMap<{key}, {value}>")
        }
        _ => panic!("no type of Rust is known for {schema}"),
    }
}

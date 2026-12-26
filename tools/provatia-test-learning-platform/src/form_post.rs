//! The page with which the learning platform posts an authentication response
//! through the browser (OAuth 2.0 Form Post Response Mode, section 2), and
//! its reading by [`crate::Browser`], which runs no script.

use std::fmt::Write as _;

/// A form that a page submits by `POST` as soon as it loads.
#[derive(Debug, PartialEq)]
pub(crate) struct FormPost {
    /// Where the form is posted.
    pub(crate) action: String,
    /// The form's fields, as name and value.
    pub(crate) fields: Vec<(String, String)>,
}

impl FormPost {
    /// The page that posts the form.
    pub(crate) fn to_html(&self) -> String {
        let mut inputs = String::new();
        for (name, value) in &self.fields {
            write!(
                inputs,
                r#"<input type="hidden" name="{}" value="{}">"#,
                escape(name),
                escape(value)
            )
            .expect("writing to a string succeeds");
        }
        format!(
            concat!(
                r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8">"#,
                r#"<title>Launching</title></head>"#,
                r#"<body onload="document.forms[0].submit()">"#,
                r#"<form method="post" action="{}">{}</form></body></html>"#,
            ),
            escape(&self.action),
            inputs
        )
    }

    /// The form of a page that [`FormPost::to_html`] wrote, or `None` for
    /// any other page.
    pub(crate) fn parse(html: &str) -> Option<Self> {
        let form = html.split_once(r#"<form method="post" action=""#)?.1;
        let (action, inputs) = form.split_once('"')?;
        let fields = inputs
            .split(r#"<input type="hidden" name=""#)
            .skip(1)
            .map(|input| {
                let (name, rest) = input.split_once('"')?;
                let value = rest.strip_prefix(r#" value=""#)?.split_once('"')?.0;
                Some((unescape(name), unescape(value)))
            })
            .collect::<Option<_>>()?;
        Some(Self {
            action: unescape(action),
            fields,
        })
    }
}

/// `text` with the characters that end an attribute value or begin markup
/// written as character references. Not shared with the tool's own escape:
/// this learning platform stands in for an independent one.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The inverse of [`escape`].
fn unescape(text: &str) -> String {
    text.replace("&gt;", ">")
        .replace("&lt;", "<")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_written_form_is_read_back_whatever_its_values_hold() {
        let form = FormPost {
            action: "https://tool.example/launch?a=1&b=2".to_owned(),
            fields: vec![
                ("id_token".to_owned(), "a.b.c".to_owned()),
                ("state".to_owned(), r#"<"quoted" & &amp;>"#.to_owned()),
            ],
        };
        assert_eq!(FormPost::parse(&form.to_html()), Some(form));
    }

    #[test]
    fn a_page_without_a_posted_form_is_not_read() {
        assert_eq!(FormPost::parse("<!DOCTYPE html><p>Done</p>"), None);
    }
}

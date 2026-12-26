//! Interactions whose response is a file: the upload and drawing
//! interactions, the recording interaction, and the media types each
//! accepts.

use std::collections::BTreeSet;

use provatia_qti::content::{DrawingInteraction, Graphic, UploadInteraction};
use provatia_qti::{Identifier, MimeType, Single, VariableValue};

use super::super::graphic;
use super::{Bound, Interaction, InvalidResponse};
use crate::image::ItemImages;
use crate::unsupported::ItemSupportError;

/// A file of one of the media types `accepted`, in lower case, among them
/// whole types, as `audio/*`, and any, as `*/*`, or of any media type when
/// `accepted` is `None`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FileUpload {
    accepted: Option<BTreeSet<String>>,
}

impl FileUpload {
    /// Checks a response: each file is of a media type the
    /// interaction accepts, compared without regard to case, since "the
    /// type, subtype, and parameter names are not case sensitive" (RFC 2045,
    /// section 5.1).
    pub(super) fn validate(&self, value: &VariableValue) -> Result<(), InvalidResponse> {
        let Some(accepted) = &self.accepted else {
            return Ok(());
        };
        for single in value.singles() {
            if let Single::File(file) = single
                && !accepts(accepted, &media_type(&file.media_type))
            {
                return Err(InvalidResponse::MediaType(file.media_type.clone()));
            }
        }
        Ok(())
    }

    /// A file of the type `audio`, which the recording interaction records.
    pub(super) fn audio() -> Self {
        Self {
            accepted: Some(BTreeSet::from(["audio/*".to_owned()])),
        }
    }

    /// The drawing interaction `interaction`, bound to the response variable
    /// it names, or why the runtime does not run it: the format of its
    /// canvas is not known. A drawing is "a file in the same format as the
    /// original image" (QTI 3.0.1 information model, section 2.4.4.3), so it
    /// may be of each media type in which its canvas may be shown: the
    /// `type` of an `object`, the `type` of each `source` of a `picture`,
    /// and the format of the file of the `img`, or of the `object`, as
    /// `images` identifies it by its content; and PNG, the one format every
    /// browser writes a canvas in (interpretation INT-035).
    pub(super) fn drawing<'i>(
        interaction: &'i DrawingInteraction,
        images: &ItemImages,
    ) -> Result<(&'i Identifier, Interaction), ItemSupportError> {
        let stated: Vec<&MimeType> = match &interaction.graphic {
            Graphic::Img(_) => Vec::new(),
            Graphic::Object(object) => vec![&object.mime_type],
            Graphic::Picture(picture) => picture
                .sources
                .iter()
                .filter_map(|source| source.mime_type.as_ref())
                .collect(),
        };
        let mut types: BTreeSet<String> = stated
            .into_iter()
            .map(media_type)
            .chain(
                graphic::file(&interaction.graphic, images).map(|file| file.media_type.to_owned()),
            )
            .collect();
        if types.is_empty() {
            return Err(ItemSupportError::CanvasFormat(
                interaction.response_identifier.clone(),
            ));
        }
        types.insert("image/png".to_owned());
        let upload = FileUpload {
            accepted: Some(types),
        };
        Ok((&interaction.response_identifier, Interaction::File(upload)))
    }
}

impl Bound for UploadInteraction {
    /// A file of one of the media types of its `type`, or of any when it
    /// has none.
    fn bound(&self) -> (&Identifier, Interaction) {
        let upload = FileUpload {
            accepted: self
                .mime_types
                .as_ref()
                .map(|types| types.value().iter().map(media_type).collect()),
        };
        (&self.response_identifier, Interaction::File(upload))
    }
}

/// Whether `accepted` holds `media_type`, its whole type, as `audio/*`, or
/// `*/*` (interpretation INT-136).
fn accepts(accepted: &BTreeSet<String>, media_type: &str) -> bool {
    accepted.contains(media_type)
        || accepted.contains("*/*")
        || media_type
            .split_once('/')
            .is_some_and(|(whole, _)| accepted.contains(&format!("{whole}/*")))
}

/// `media_type` in lower case.
fn media_type(media_type: &MimeType) -> String {
    media_type.as_str().to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use provatia_qti::File;

    use super::*;
    use crate::image::ImageFile;
    use crate::item_session::interaction::{checked, interactions_of};

    fn file(media_type: &str) -> VariableValue {
        VariableValue::Single(Single::File(File {
            reference: "essay".to_owned(),
            media_type: media_type.parse().expect("the media type is one"),
            name: None,
        }))
    }

    /// qti/item-processing#Upload restricted to PDF
    /// qti/item-processing#Upload of any type
    /// The test of interpretation INT-136 of the conformance suite.
    #[test]
    fn an_upload_takes_a_file_of_a_type_it_accepts_whatever_its_case() {
        let response = Identifier::from_static("RESPONSE");
        let declaration = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#;
        let restricted = interactions_of(
            declaration,
            r#"<qti-upload-interaction response-identifier="RESPONSE" type="application/pdf"/>"#,
        );
        let upload = &restricted[&response];
        assert_eq!(checked(upload, &file("Application/PDF")), Ok(()));
        assert_eq!(
            checked(upload, &file("image/png")),
            Err(InvalidResponse::MediaType(
                "image/png".parse().expect("the media type is one")
            ))
        );
        for any in ["", r#"type="*/*""#, r#"type="application/pdf image/*""#] {
            let open = interactions_of(
                declaration,
                &format!(r#"<qti-upload-interaction response-identifier="RESPONSE" {any}/>"#),
            );
            assert_eq!(
                checked(&open[&response], &file("image/png")),
                Ok(()),
                "{any}"
            );
        }
    }

    #[test]
    fn a_recording_takes_a_sound_file_and_another_portable_interaction_any_file() {
        let response = Identifier::from_static("RESPONSE");
        let interaction = |kind: &str| {
            let body = format!(
                r#"<qti-portable-custom-interaction response-identifier="RESPONSE" module="m" custom-interaction-type-identifier="{kind}"><qti-interaction-markup><div/></qti-interaction-markup></qti-portable-custom-interaction>"#
            );
            interactions_of(
                r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#,
                &body,
            )
            .remove(&response)
            .expect("the interaction is bound")
        };
        let recording = interaction("urn:provatia:interaction:recording");
        assert_eq!(checked(&recording, &file("audio/webm")), Ok(()));
        assert_eq!(
            checked(&recording, &file("image/png")),
            Err(InvalidResponse::MediaType(
                "image/png".parse().expect("the media type is one")
            ))
        );
        let vendor = interaction("urn:example:dial");
        assert_eq!(checked(&vendor, &file("image/png")), Ok(()));
    }

    /// The test of interpretation INT-035 of the conformance suite.
    #[test]
    fn a_drawing_takes_a_file_in_a_format_its_canvas_is_shown_in_and_png() {
        let response = Identifier::from_static("RESPONSE");
        let declaration = r#"<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>"#;
        let item = |canvas: &str| {
            provatia_qti::AssessmentItem::read(&format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">{declaration}<qti-item-body>
                     <qti-drawing-interaction response-identifier="RESPONSE">{canvas}</qti-drawing-interaction>
                   </qti-item-body></qti-assessment-item>"#
            ))
            .expect("the item reads")
        };
        let image = |media_type| ImageFile {
            media_type,
            size: None,
        };
        // A GIF file whose name has the extension of none.
        let images = ItemImages::from([
            ("canvas.PNG".to_owned(), image("image/png")),
            ("grid".to_owned(), image("image/gif")),
        ]);
        let picture = item(
            r#"<picture>
                 <source srcset="canvas.webp" type="image/webp"/>
                 <img src="canvas.PNG" alt="A grid" width="300" height="200"/>
               </picture>"#,
        );
        let drawing = &super::super::interactions(&picture, &images)
            .expect("the runtime runs the drawing")[&response];
        assert_eq!(checked(drawing, &file("image/webp")), Ok(()));
        assert_eq!(checked(drawing, &file("image/png")), Ok(()));
        assert_eq!(
            checked(drawing, &file("image/jpeg")),
            Err(InvalidResponse::MediaType(
                "image/jpeg".parse().expect("the media type is one")
            ))
        );
        let named = item(r#"<img src="grid" alt="A grid" width="300" height="200"/>"#);
        let drawing = &super::super::interactions(&named, &images)
            .expect("the runtime runs the drawing")[&response];
        assert_eq!(checked(drawing, &file("image/gif")), Ok(()));
        assert_eq!(
            checked(drawing, &file("image/png")),
            Ok(()),
            "a browser need write a canvas as PNG alone"
        );
        assert!(checked(drawing, &file("image/jpeg")).is_err());
        let unknown = item(r#"<img src="canvas.png" alt="A grid" width="300" height="200"/>"#);
        assert_eq!(
            super::super::interactions(&unknown, &images),
            Err(ItemSupportError::CanvasFormat(response)),
            "the file of the canvas is not given"
        );
    }
}

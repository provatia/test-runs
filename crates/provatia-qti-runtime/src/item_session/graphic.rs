//! The images of an item's interactions that the runtime reads the files
//! of: the image of each graphic interaction, in whose coordinate space
//! its areas and points lie, and the canvas of each drawing interaction,
//! whose format its drawing takes.

use std::collections::{BTreeMap, BTreeSet};

use provatia_qti::content::{BodyPart, Graphic, Length};
use provatia_qti::{AssessmentItem, Identifier};

use crate::expression::Space;
use crate::image::{ImageFile, ItemImages};

/// The URLs, as the item writes them, of the image files the runtime reads
/// for `item`: the file of the image of each hotspot, select point,
/// graphic order, graphic associate, and graphic gap match interaction and
/// of each position object stage, and the file of the canvas of each
/// drawing interaction, the `img` of a `picture`. Their files, given to
/// [`ItemContent::with_images`](crate::ItemContent::with_images), resolve
/// the percentages of the item's areas and the format of its drawings.
///
/// ```
/// use provatia_qti::AssessmentItem;
///
/// let item = AssessmentItem::read(r#"
///     <qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0"
///         identifier="olympus" title="Olympus Mons" time-dependent="false">
///       <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="point"/>
///       <qti-item-body>
///         <p><img src="images/olympus.png" alt="Olympus Mons from orbit"/></p>
///         <qti-select-point-interaction response-identifier="RESPONSE" max-choices="1">
///           <img src="images/mars.png" alt="Mars"/>
///         </qti-select-point-interaction>
///       </qti-item-body>
///     </qti-assessment-item>"#)?;
/// let files: Vec<&str> = provatia_qti_runtime::image_files(&item).into_iter().collect();
/// assert_eq!(files, ["images/mars.png"]);
/// # Ok::<(), provatia_qti::DocumentError>(())
/// ```
#[must_use]
pub fn image_files(item: &AssessmentItem) -> BTreeSet<&str> {
    let mut files = BTreeSet::new();
    if let Some(body) = &item.item_body {
        body.visit(|part| {
            let graphic = match part {
                BodyPart::DrawingInteraction(interaction) => &interaction.graphic,
                part => match placed(part) {
                    Some((_, graphic)) => graphic,
                    None => return,
                },
            };
            files.insert(image(graphic).0);
        });
    }
    files
}

/// The coordinate space of the image of each interaction of `item` whose
/// areas and points lie in one, by the response variable it is bound to,
/// where `images` gives what the space needs.
pub(crate) fn spaces(item: &AssessmentItem, images: &ItemImages) -> BTreeMap<Identifier, Space> {
    let mut spaces = BTreeMap::new();
    if let Some(body) = &item.item_body {
        body.visit(|part| {
            if let BodyPart::PositionObjectStage(stage) = part {
                if let Some(space) = space(&stage.graphic, images) {
                    for interaction in &stage.interactions {
                        spaces.insert(interaction.response_identifier.clone(), space);
                    }
                }
            } else if let Some((response, graphic)) = placed(part)
                && let Some(space) = space(graphic, images)
            {
                spaces.insert(response.clone(), space);
            }
        });
    }
    spaces
}

/// The file of the image `graphic` gives, as `images` identifies it, if
/// it gives it.
pub(crate) fn file<'i>(graphic: &Graphic, images: &'i ItemImages) -> Option<&'i ImageFile> {
    images.get(image(graphic).0)
}

/// The response variable and the image of `part`, a graphic interaction;
/// or, for a position object stage, the image of the stage with the
/// response variable of its first interaction.
fn placed(part: BodyPart<'_>) -> Option<(&Identifier, &Graphic)> {
    let placed = match part {
        BodyPart::HotspotInteraction(interaction) => {
            (&interaction.response_identifier, &interaction.graphic)
        }
        BodyPart::SelectPointInteraction(interaction) => {
            (&interaction.response_identifier, &interaction.graphic)
        }
        BodyPart::GraphicOrderInteraction(interaction) => {
            (&interaction.response_identifier, &interaction.graphic)
        }
        BodyPart::GraphicAssociateInteraction(interaction) => {
            (&interaction.response_identifier, &interaction.graphic)
        }
        BodyPart::GraphicGapMatchInteraction(interaction) => {
            (&interaction.response_identifier, &interaction.graphic)
        }
        BodyPart::PositionObjectStage(stage) => {
            let first = stage.interactions.first()?;
            (&first.response_identifier, &stage.graphic)
        }
        _ => return None,
    };
    Some(placed)
}

/// The URL of the file of `graphic`, the `img` of a `picture`, with the
/// width and height it declares.
fn image(graphic: &Graphic) -> (&str, Option<&Length>, Option<&Length>) {
    match graphic {
        Graphic::Img(img) => (&img.src, img.width.as_ref(), img.height.as_ref()),
        Graphic::Object(object) => (&object.data, object.width.as_ref(), object.height.as_ref()),
        Graphic::Picture(picture) => (
            &picture.img.src,
            picture.img.width.as_ref(),
            picture.img.height.as_ref(),
        ),
    }
}

/// The coordinate space of `graphic` (interpretation INT-061): the width
/// and height it declares, each a number greater than 0 as the player
/// reads them; with one declared, the other in the proportions of its
/// file; and with neither, the size of its file. `None` where a length it
/// does not declare needs a file whose size `images` does not give.
fn space(graphic: &Graphic, images: &ItemImages) -> Option<Space> {
    let (src, width, height) = image(graphic);
    let declared = |length: Option<&Length>| {
        length
            .and_then(|length| length.as_str().trim().parse::<f64>().ok())
            .filter(|length| length.is_finite() && *length > 0.0)
    };
    let natural = || {
        let size = images.get(src)?.size?;
        let (width, height) = (f64::from(size.width), f64::from(size.height));
        (width > 0.0 && height > 0.0).then_some((width, height))
    };
    let (width, height) = match (declared(width), declared(height)) {
        (Some(width), Some(height)) => (width, height),
        (Some(width), None) => {
            let (natural_width, natural_height) = natural()?;
            (width, width * natural_height / natural_width)
        }
        (None, Some(height)) => {
            let (natural_width, natural_height) = natural()?;
            (height * natural_width / natural_height, height)
        }
        (None, None) => natural()?,
    };
    Some(Space { width, height })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::ImageSize;

    /// The test of interpretation INT-061 of the conformance suite.
    #[test]
    fn the_space_of_an_image_is_its_declared_size_completed_from_its_file() {
        let file = |size| ImageFile {
            media_type: "image/png",
            size,
        };
        let images = ItemImages::from([
            (
                "mars.png".to_owned(),
                file(Some(ImageSize {
                    width: 400,
                    height: 200,
                })),
            ),
            (
                "flat.png".to_owned(),
                file(Some(ImageSize {
                    width: 400,
                    height: 0,
                })),
            ),
            (
                "narrow.png".to_owned(),
                file(Some(ImageSize {
                    width: 0,
                    height: 200,
                })),
            ),
            ("icon.ico".to_owned(), file(None)),
        ]);
        for (image, expected) in [
            (
                r#"src="mars.png" width="100" height="80""#,
                Some((100.0, 80.0)),
            ),
            (
                r#"src="gone.png" width="100" height="80""#,
                Some((100.0, 80.0)),
            ),
            (r#"src="mars.png" width="100""#, Some((100.0, 50.0))),
            (r#"src="mars.png" height="100""#, Some((200.0, 100.0))),
            (r#"src="mars.png""#, Some((400.0, 200.0))),
            (
                r#"src="mars.png" width="0" height="50%""#,
                Some((400.0, 200.0)),
            ),
            (r#"src="flat.png""#, None),
            (r#"src="narrow.png""#, None),
            (r#"src="icon.ico" width="100""#, None),
            (r#"src="gone.png""#, None),
        ] {
            let item = AssessmentItem::read(&format!(
                r#"<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="i" title="t" time-dependent="false">
                     <qti-response-declaration identifier="POINT" cardinality="single" base-type="point"/>
                     <qti-response-declaration identifier="FIRST" cardinality="single" base-type="point"/>
                     <qti-response-declaration identifier="SECOND" cardinality="single" base-type="point"/>
                     <qti-item-body>
                       <qti-select-point-interaction response-identifier="POINT" max-choices="1"><img alt="Mars" {image}/></qti-select-point-interaction>
                       <qti-position-object-stage>
                         <img alt="Mars" {image}/>
                         <qti-position-object-interaction response-identifier="FIRST" max-choices="1"><img src="a.png" alt="A" width="9" height="9"/></qti-position-object-interaction>
                         <qti-position-object-interaction response-identifier="SECOND" max-choices="1"><img src="b.png" alt="B" width="9" height="9"/></qti-position-object-interaction>
                       </qti-position-object-stage>
                     </qti-item-body>
                   </qti-assessment-item>"#
            ))
            .expect("the item reads");
            let spaces = spaces(&item, &images);
            for variable in ["POINT", "FIRST", "SECOND"] {
                assert_eq!(
                    spaces
                        .get(&Identifier::from_static(variable))
                        .map(|space| (space.width, space.height)),
                    expected,
                    "{variable}: {image}"
                );
            }
        }
    }
}

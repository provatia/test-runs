//! The picture of a question whose places a candidate chooses or labels,
//! and the places on it.

use provatia_qti::Identifier;
use serde::Serialize;
use utoipa::ToSchema;

use super::reading::Reading;
use super::tree::{Element, Node};

/// A picture with places on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Picture {
    /// Its file, relative to the document of the question.
    pub file: String,
    /// What it shows, for whoever does not see it.
    #[schema(min_length = 1)]
    pub description: String,
    /// Its width in pixels, in which the places are stated.
    #[schema(minimum = 1)]
    pub width: u32,
    /// Its height in pixels.
    #[schema(minimum = 1)]
    pub height: u32,
}

/// The name of a place on a picture, and where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct Place {
    /// What names the place in a response, unique within the question.
    #[schema(value_type = String, example = "java")]
    pub id: Identifier,
    /// What it is called, which a screen reader says.
    #[schema(min_length = 1, max_length = 200)]
    pub name: String,
    /// Where it is, in pixels from the left and the top of the picture.
    #[serde(flatten)]
    pub shape: Shape,
}

/// Where a place is on a picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Shape {
    /// A rectangle.
    Rectangle {
        /// Its left edge.
        left: u32,
        /// Its top edge.
        top: u32,
        /// How wide it is.
        #[schema(minimum = 1)]
        width: u32,
        /// How high it is.
        #[schema(minimum = 1)]
        height: u32,
    },
    /// A circle.
    Circle {
        /// The distance of its centre from the left.
        x: u32,
        /// The distance of its centre from the top.
        y: u32,
        /// Its radius.
        radius: u32,
    },
    /// An outline.
    Outline {
        /// Its corners, 3 to 100 that do not all lie in one line, each by its
        /// distance from the left and from the top.
        corners: Vec<[u32; 2]>,
    },
}

impl Picture {
    /// The picture as an element of an interaction.
    pub(super) fn write(&self) -> Element {
        Element::new("img")
            .with("src", &self.file)
            .with("alt", &self.description)
            .with("width", self.width)
            .with("height", self.height)
    }

    /// The picture of the interaction of `reading`.
    pub(super) fn read(reading: &mut Reading<'_>) -> Option<Self> {
        let Some(picture) = reading.interaction.first("img") else {
            reading.lacks(&format!("img of {}", reading.interaction.name));
            return None;
        };
        let mut size = |name: &str| {
            let stated = picture.attribute(name);
            let size = stated.and_then(|size| size.trim().parse().ok());
            if size.is_none() {
                reading.lacks(&format!("{name} of img"));
            }
            size
        };
        let (width, height) = (size("width"), size("height"));
        Some(Self {
            file: picture.attribute("src")?.to_owned(),
            description: picture.attribute("alt").unwrap_or_default().to_owned(),
            width: width?,
            height: height?,
        })
    }
}

impl Place {
    /// The place as the element `name` of an interaction.
    pub(super) fn write(&self, name: &str) -> Element {
        let (shape, coordinates) = match &self.shape {
            Shape::Rectangle {
                left,
                top,
                width,
                height,
            } => ("rect", vec![*left, *top, left + width, top + height]),
            Shape::Circle { x, y, radius } => ("circle", vec![*x, *y, *radius]),
            Shape::Outline { corners } => ("poly", corners.concat()),
        };
        let coordinates: Vec<_> = coordinates.iter().map(ToString::to_string).collect();
        Element::new(name)
            .with("identifier", &self.id)
            .with("shape", shape)
            .with("coords", coordinates.join(","))
            .with("hotspot-label", &self.name)
    }

    /// The places that the elements `name` of the interaction of `reading`
    /// are.
    pub(super) fn read_all(reading: &mut Reading<'_>, name: &str) -> Option<Vec<Self>> {
        // Each is read, so that all that stands in the way is noted.
        let places: Vec<_> = reading
            .interaction
            .all(name)
            .map(|element| {
                let shape = Shape::read(element);
                if shape.is_none() {
                    reading.refuses("shape", name);
                }
                Some(Self {
                    id: element.attribute("identifier")?.parse().ok()?,
                    name: element
                        .attribute("hotspot-label")
                        .unwrap_or_default()
                        .to_owned(),
                    shape: shape?,
                })
            })
            .collect();
        places.into_iter().collect()
    }
}

impl Shape {
    /// The shape of the place `element`, if a question states such a one.
    fn read(element: &Element) -> Option<Self> {
        let coordinates: Option<Vec<u32>> = element
            .attribute("coords")?
            .split([',', ' '])
            .filter(|coordinate| !coordinate.is_empty())
            .map(|coordinate| coordinate.parse().ok())
            .collect();
        match (element.attribute("shape")?, coordinates?.as_slice()) {
            ("rect", &[left, top, right, bottom]) => Some(Self::Rectangle {
                left,
                top,
                width: right.checked_sub(left).filter(|width| *width > 0)?,
                height: bottom.checked_sub(top).filter(|height| *height > 0)?,
            }),
            ("circle", &[x, y, radius]) => Some(Self::Circle { x, y, radius }),
            ("poly", corners) if corners.len() >= 6 && corners.len().is_multiple_of(2) => {
                let (corners, _) = corners.as_chunks();
                encloses(corners).then(|| Self::Outline {
                    corners: corners.to_vec(),
                })
            }
            _ => None,
        }
    }
}

/// Whether an outline of `corners` encloses anything a candidate can point at:
/// whether they do not all lie in one line.
pub(crate) fn encloses(corners: &[[u32; 2]]) -> bool {
    let Some((first, others)) = corners.split_first() else {
        return false;
    };
    let mut ways = others
        .iter()
        .map(|corner| [0, 1].map(|axis| i128::from(corner[axis]) - i128::from(first[axis])));
    let Some([along, down]) = ways.find(|way| *way != [0, 0]) else {
        return false;
    };
    ways.any(|[x, y]| x * down != y * along)
}

/// `interaction` with `picture`, after what asks and before its places.
pub(super) fn on_picture(
    interaction: Element,
    picture: &Picture,
    places: impl IntoIterator<Item = Element>,
) -> Element {
    interaction
        .child(picture.write())
        .children(places.into_iter().map(Node::Element))
}

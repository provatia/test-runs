//! The answers of a question about a picture: places on it to choose, and
//! places to put words on.

use std::collections::HashSet;

use provatia_api::text::check_one_line;
use provatia_api::{Members, RequestError, member};
use provatia_qti::Identifier;
use serde_json::Value;

use super::answers::{new_id, number, points_for, points_for_several, right_ones};
use super::places::{bank, right_word, uses};
use super::scope::Scope;
use crate::questions::labels::{LabelledPlace, Labels};
use crate::questions::limits::{MAX_CORNERS, MAX_PLACES};
use crate::questions::pictures::{Picture, Place, Shape, encloses};
use crate::questions::places::Places;

/// The characters of the name of a place at most.
const MAX_NAME_CHARACTERS: usize = 200;

provatia_api::named_values! {
    /// What shape a place has.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ShapeKind("a shape", "What shape a place has.") {
        /// A rectangle.
        Rectangle = "rectangle",
        /// A circle.
        Circle = "circle",
        /// An outline.
        Outline = "outline",
    }
}

/// The picture, its places, and which are right.
pub(super) fn places<E: From<RequestError>>(
    members: &mut Members<E>,
    scope: &mut Scope,
) -> Option<Places> {
    let picture = members.required_object("picture", picture);
    let mut identifiers = HashSet::new();
    let places = members.required_each("places", 1..=MAX_PLACES, |entry| {
        place(entry, picture.as_ref(), &mut identifiers, scope)
    });
    let known = places.as_ref().map(|_| &identifiers);
    let right = right_ones(members, MAX_PLACES, known);
    let most = places.as_ref().map(Vec::len);
    let (points_for, choose) = points_for_several(members, most, right.as_ref());
    Some(Places {
        picture: picture?,
        places: places?,
        right: right?,
        points_for,
        choose: choose?,
    })
}

/// The picture, the words, and which belongs on each place.
pub(super) fn labels<E: From<RequestError>>(
    members: &mut Members<E>,
    scope: &mut Scope,
) -> Option<Labels> {
    let picture = members.required_object("picture", picture);
    // A word and a place name each other in one response.
    let mut identifiers = HashSet::new();
    let bank = bank(members, &mut identifiers, scope);
    let mut uses = uses(bank.as_ref());
    let places = members.required_each("places", 1..=MAX_PLACES, |entry| {
        let right = right_word(entry, bank.as_ref(), &mut uses);
        let place = place(entry, picture.as_ref(), &mut identifiers, scope);
        Some(LabelledPlace {
            place: place?,
            right: right?,
        })
    });
    let points_for = points_for(members);
    Some(Labels {
        picture: picture?,
        places: places?,
        bank: bank?,
        points_for,
    })
}

/// The picture that `members` state.
fn picture<E: From<RequestError>>(members: &mut Members<E>) -> Option<Picture> {
    let words = |value: &Value| {
        let words = member::string(value)?;
        if words.trim().is_empty() {
            return Err("must hold a word".to_owned());
        }
        check_one_line(&words).map_err(|error| error.to_string())?;
        Ok(words)
    };
    let file = members.required("file", words);
    let description = members.required("description", words);
    let width = members.required("width", number);
    let height = members.required("height", number);
    Some(Picture {
        file: file?,
        description: description?,
        width: width?,
        height: height?,
    })
}

/// The place on `picture`, unless that is at fault, that `members` state,
/// whose `id` is none of `identifiers`, to which it is added.
fn place<E: From<RequestError>>(
    members: &mut Members<E>,
    picture: Option<&Picture>,
    identifiers: &mut HashSet<Identifier>,
    scope: &mut Scope,
) -> Option<Place> {
    let id = members.required("id", |value| new_id(value, identifiers, scope));
    let name = members.required("name", |value| member::line(value, MAX_NAME_CHARACTERS));
    let shape = members.required("shape", member::enumerated::<ShapeKind>);
    let (width, height) = picture.map_or((u32::MAX, u32::MAX), |picture| {
        (picture.width, picture.height)
    });
    let shape = match shape {
        Some(ShapeKind::Rectangle) => rectangle(members, width, height),
        Some(ShapeKind::Circle) => circle(members, width, height),
        Some(ShapeKind::Outline) => outline(members, width, height),
        None => {
            members.disregard_unread();
            None
        }
    };
    Some(Place {
        id: id?,
        name: name?,
        shape: shape?,
    })
}

/// The rectangle within a picture of `width` by `height` pixels.
fn rectangle<E: From<RequestError>>(
    members: &mut Members<E>,
    width: u32,
    height: u32,
) -> Option<Shape> {
    let left = members.required("left", |value| pixels(value, width));
    let top = members.required("top", |value| pixels(value, height));
    // Beside an edge at fault, the size is within the picture at least.
    let wide = members.required("width", |value| size(value, width - left.unwrap_or(0)));
    let high = members.required("height", |value| size(value, height - top.unwrap_or(0)));
    Some(Shape::Rectangle {
        left: left?,
        top: top?,
        width: wide?,
        height: high?,
    })
}

/// The circle within a picture of `width` by `height` pixels.
fn circle<E: From<RequestError>>(
    members: &mut Members<E>,
    width: u32,
    height: u32,
) -> Option<Shape> {
    let x = members.required("x", |value| pixels(value, width));
    let y = members.required("y", |value| pixels(value, height));
    let radius = members.required("radius", number);
    let (x, y, radius) = (x?, y?, radius?);
    if radius > x.min(y).min(width - x).min(height - y) {
        members.fault("radius", "must keep the circle within the picture");
    }
    Some(Shape::Circle { x, y, radius })
}

/// The outline within a picture of `width` by `height` pixels.
fn outline<E: From<RequestError>>(
    members: &mut Members<E>,
    width: u32,
    height: u32,
) -> Option<Shape> {
    let corners = members.required_list("corners", 3..=MAX_CORNERS, |corner| {
        match corner.as_array().map(Vec::as_slice) {
            Some([x, y]) => Ok([pixels(x, width)?, pixels(y, height)?]),
            _ => Err("must be an array of two numbers of pixels".to_owned()),
        }
    })?;
    if !encloses(&corners) {
        members.fault("corners", "must not all lie in one line");
    }
    Some(Shape::Outline { corners })
}

/// A number of pixels from an edge, `most` at most.
fn pixels(value: &Value, most: u32) -> Result<u32, String> {
    let pixels = member::non_negative_integer(value)?.unsigned_abs();
    if pixels > most {
        return Err(format!("must be at most {most}, within the picture"));
    }
    Ok(pixels)
}

/// How wide or high a place is, `most` pixels at most.
fn size(value: &Value, most: u32) -> Result<u32, String> {
    let size = pixels(value, most)?;
    if size == 0 {
        return Err("must be above 0".to_owned());
    }
    Ok(size)
}

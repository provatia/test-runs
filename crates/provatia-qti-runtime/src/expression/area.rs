//! Areas of a graphic, as an area mapping and `qti-inside` give them, and
//! whether a point lies in one.

use provatia_qti::{Point, Shape, Single, VariableValue};

use super::boolean;

/// An area, its coordinates in pixels of the graphic, each in the range of
/// a 32-bit integer, so that testing whether a point lies in it overflows
/// no 128-bit integer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Area {
    /// The whole graphic.
    Default,
    /// A rectangle from one corner to the opposite one.
    Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    },
    /// A circle.
    Circle { x: i32, y: i32, radius: i32 },
    /// An ellipse with the horizontal and vertical radii given.
    Ellipse {
        x: i32,
        y: i32,
        horizontal: i32,
        vertical: i32,
    },
    /// A polygon through its corners in order, closed back to the first.
    Poly(Vec<(i32, i32)>),
}

impl Area {
    /// The area `shape` and `coords`, the text of a `coords` attribute,
    /// give (QTI 3.0.1 information model, section 5.75.2), in the
    /// coordinate space `space`; or `None` when a coordinate is a
    /// percentage and the space is not known, when a coordinate is outside
    /// the range of a 32-bit integer, or when the count of coordinates is
    /// not the one `shape` takes, which reading a document rejects. A
    /// percentage of a horizontal length is of the width of the space, of a
    /// vertical one of its height, and of the radius of a circle of the
    /// smaller of the two (section 7.9), rounded to the nearest pixel
    /// within the range of a 32-bit integer (interpretation INT-061). The
    /// default area ignores its coordinates. An ellipse with a radius of 0,
    /// like a circle with one, holds the points of its edge: the segment of
    /// its other radius, or its centre.
    pub(crate) fn of(shape: Shape, coords: &str, space: Option<Space>) -> Option<Self> {
        if shape == Shape::Default {
            return Some(Area::Default);
        }
        let lengths = coords
            .split(',')
            .enumerate()
            .map(|(index, length)| {
                let Some(percentage) = length.strip_suffix('%') else {
                    return length.parse::<i32>().ok();
                };
                let percentage = f64::from(percentage.parse::<i32>().ok()?);
                let Space { width, height } = space?;
                let whole = match (shape, index) {
                    (Shape::Circle, 2) => width.min(height),
                    (_, index) if index % 2 == 0 => width,
                    _ => height,
                };
                // Rust's cast of a float to an integer saturates.
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a length beyond a 32-bit integer is taken as its end"
                )]
                let pixels = (percentage * whole / 100.0).round() as i32;
                Some(pixels)
            })
            .collect::<Option<Vec<i32>>>()?;
        Some(match (shape, lengths.as_slice()) {
            (Shape::Rect, &[left, top, right, bottom]) => Area::Rect {
                left: left.min(right),
                top: top.min(bottom),
                right: left.max(right),
                bottom: top.max(bottom),
            },
            (Shape::Circle, &[x, y, radius]) => Area::Circle { x, y, radius },
            (Shape::Ellipse, &[x, y, horizontal, vertical]) => Area::Ellipse {
                x,
                y,
                horizontal,
                vertical,
            },
            (Shape::Poly, corners) if corners.len() >= 6 && corners.len().is_multiple_of(2) => {
                Area::Poly(
                    corners
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&[x, y]| (x, y))
                        .collect(),
                )
            }
            _ => return None,
        })
    }

    /// The corners a test of a point compares it with: those of a polygon,
    /// and 1 for any other shape.
    pub(crate) fn corners(&self) -> usize {
        match self {
            Area::Poly(corners) => corners.len(),
            _ => 1,
        }
    }

    /// Whether `point` lies in the area, its edge included
    /// (interpretation INT-032). A point outside the rectangle that bounds
    /// the area is outside it; inside that rectangle, each coordinate and
    /// difference is within 2^33, and each product of the tests within
    /// 2^125.
    pub(crate) fn contains(&self, point: Point) -> bool {
        let (x, y) = (i128::from(point.x), i128::from(point.y));
        let (left, top, right, bottom) = self.bounds();
        if !((left..=right).contains(&x) && (top..=bottom).contains(&y)) {
            return false;
        }
        match *self {
            Area::Default | Area::Rect { .. } => true,
            Area::Circle {
                x: center_x,
                y: center_y,
                radius,
            } => {
                let (dx, dy) = (x - i128::from(center_x), y - i128::from(center_y));
                dx * dx + dy * dy <= i128::from(radius) * i128::from(radius)
            }
            Area::Ellipse {
                x: center_x,
                y: center_y,
                horizontal,
                vertical,
            } => {
                let (dx, dy) = (x - i128::from(center_x), y - i128::from(center_y));
                let (h, v) = (i128::from(horizontal), i128::from(vertical));
                dx * dx * v * v + dy * dy * h * h <= h * h * v * v
            }
            Area::Poly(ref corners) => in_polygon(corners, x, y),
        }
    }

    /// `qti-inside`: whether the point `value` holds, or any point of a
    /// container, lies in the area, or NULL when `value` is NULL (QTI 3.0.1
    /// information model, section 2.11.3.7).
    pub(crate) fn inside(&self, value: &VariableValue) -> VariableValue {
        if value.is_null() {
            return VariableValue::Null;
        }
        let inside = value
            .singles()
            .any(|single| matches!(single, Single::Point(point) if self.contains(*point)));
        boolean(inside)
    }

    /// The left, top, right, and bottom of the rectangle that bounds the
    /// area; that of the whole graphic holds every point.
    fn bounds(&self) -> (i128, i128, i128, i128) {
        let around = |x: i32, y: i32, horizontal: i32, vertical: i32| {
            let (x, y) = (i128::from(x), i128::from(y));
            let (horizontal, vertical) = (i128::from(horizontal), i128::from(vertical));
            (x - horizontal, y - vertical, x + horizontal, y + vertical)
        };
        match *self {
            Area::Default => (i128::MIN, i128::MIN, i128::MAX, i128::MAX),
            Area::Rect {
                left,
                top,
                right,
                bottom,
            } => (
                i128::from(left),
                i128::from(top),
                i128::from(right),
                i128::from(bottom),
            ),
            Area::Circle { x, y, radius } => around(x, y, radius, radius),
            Area::Ellipse {
                x,
                y,
                horizontal,
                vertical,
            } => around(x, y, horizontal, vertical),
            Area::Poly(ref corners) => corners.iter().fold(
                (i128::MAX, i128::MAX, i128::MIN, i128::MIN),
                |(left, top, right, bottom), &(x, y)| {
                    let (x, y) = (i128::from(x), i128::from(y));
                    (left.min(x), top.min(y), right.max(x), bottom.max(y))
                },
            ),
        }
    }
}

/// The coordinate space of the image of a graphic interaction, in which
/// its areas and the points it records lie (interpretation INT-061 of the
/// conformance suite): its width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Space {
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// Whether the point (`x`, `y`) lies in the polygon through `corners`, on
/// an edge included: a point on no edge lies inside when a ray from it
/// crosses the edges an odd number of times.
fn in_polygon(corners: &[(i32, i32)], x: i128, y: i128) -> bool {
    let mut inside = false;
    let edges = corners.iter().zip(corners.iter().cycle().skip(1));
    for (&(x1, y1), &(x2, y2)) in edges {
        let (x1, y1) = (i128::from(x1), i128::from(y1));
        let (x2, y2) = (i128::from(x2), i128::from(y2));
        let cross = (x2 - x1) * (y - y1) - (y2 - y1) * (x - x1);
        let within =
            (x1.min(x2)..=x1.max(x2)).contains(&x) && (y1.min(y2)..=y1.max(y2)).contains(&y);
        if cross == 0 && within {
            return true;
        }
        // The edge crosses the horizontal ray to the right of the point:
        // its ends lie on either side of the ray, and the crossing, at
        // x1 + (y - y1)(x2 - x1)/(y2 - y1), lies right of x.
        if (y1 > y) != (y2 > y) {
            inside ^= (cross > 0) == (y2 > y1);
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(shape: Shape, coords: &str) -> Area {
        Area::of(shape, coords, None).expect("the area resolves")
    }

    fn point(x: i64, y: i64) -> Point {
        Point { x, y }
    }

    /// The test of interpretation INT-032 of the conformance suite.
    #[test]
    fn a_point_on_the_edge_of_an_area_lies_in_it() {
        let cases = [
            (
                area(Shape::Rect, "10,10,20,30"),
                point(20, 30),
                point(21, 30),
            ),
            (
                area(Shape::Circle, "50,50,10"),
                point(60, 50),
                point(58, 58),
            ),
            (
                area(Shape::Ellipse, "50,50,20,10"),
                point(70, 50),
                point(50, 61),
            ),
            (
                area(Shape::Ellipse, "50,50,20,10"),
                point(62, 58),
                point(63, 58),
            ),
            (
                area(Shape::Poly, "0,0,10,0,10,10,0,10"),
                point(10, 5),
                point(11, 5),
            ),
            // On the lines of two edges, beyond their ends and between them.
            (
                area(Shape::Poly, "0,0,10,0,10,10,20,10,20,20,0,20"),
                point(5, 0),
                point(15, 0),
            ),
            (
                area(Shape::Poly, "0,0,10,0,10,10,20,10,20,20,0,20"),
                point(15, 10),
                point(25, 10),
            ),
            (
                area(Shape::Poly, "0,0,10,0,10,10,20,10,20,20,0,20"),
                point(10, 20),
                point(25, 20),
            ),
        ];
        for (area, edge, outside) in cases {
            assert!(area.contains(edge), "{area:?} {edge:?}");
            assert!(!area.contains(outside), "{area:?} {outside:?}");
        }
    }

    #[test]
    fn inside_holds_for_a_point_or_any_point_of_a_container_and_is_null_for_null() {
        let circle = area(Shape::Circle, "50,50,10");
        let single = |x, y| VariableValue::Single(Single::Point(point(x, y)));
        let multiple = |points: &[(i64, i64)]| {
            VariableValue::Multiple(
                points
                    .iter()
                    .map(|&(x, y)| Single::Point(point(x, y)))
                    .collect(),
            )
        };
        let cases = [
            (single(56, 58), Some(true)),
            (single(58, 58), Some(false)),
            (multiple(&[(0, 0), (50, 45)]), Some(true)),
            (multiple(&[(0, 0), (100, 45)]), Some(false)),
            (VariableValue::Null, None),
        ];
        for (value, inside) in cases {
            assert_eq!(
                circle.inside(&value),
                inside.map_or(VariableValue::Null, boolean),
                "{value:?}"
            );
        }
    }

    #[test]
    fn the_default_area_ignores_coordinates_in_percent() {
        assert_eq!(
            Area::of(Shape::Default, "0%,0%,100%,100%", None),
            Some(Area::Default)
        );
        assert_eq!(Area::of(Shape::Rect, "0%,0%,100%,100%", None), None);
    }

    /// The test of interpretation INT-061 of the conformance suite.
    #[test]
    fn a_percentage_is_of_the_width_the_height_or_the_smaller_of_the_two() {
        let space = Some(Space {
            width: 300.0,
            height: 150.5,
        });
        let cases = [
            (
                Shape::Rect,
                "10%,10%,50%,100%",
                Area::Rect {
                    left: 30,
                    top: 15,
                    right: 150,
                    bottom: 151,
                },
            ),
            (
                Shape::Circle,
                "50%,50,10%",
                Area::Circle {
                    x: 150,
                    y: 50,
                    radius: 15,
                },
            ),
            (
                Shape::Ellipse,
                "0,0,10%,10%",
                Area::Ellipse {
                    x: 0,
                    y: 0,
                    horizontal: 30,
                    vertical: 15,
                },
            ),
            (
                Shape::Poly,
                "0%,0%,100%,0%,1000000000%,100%",
                Area::Poly(vec![(0, 0), (300, 0), (i32::MAX, 151)]),
            ),
        ];
        for (shape, coords, area) in cases {
            assert_eq!(
                Area::of(shape, coords, space),
                Some(area),
                "{shape} {coords}"
            );
        }
    }

    #[test]
    fn a_polygon_holds_the_points_inside_its_edges() {
        // A triangle and a concave arrowhead.
        let triangle = area(Shape::Poly, "0,0,20,0,10,20");
        assert!(triangle.contains(point(10, 5)));
        assert!(!triangle.contains(point(1, 15)));
        let arrowhead = area(Shape::Poly, "0,0,20,10,0,20,10,10");
        assert!(arrowhead.contains(point(15, 10)));
        assert!(!arrowhead.contains(point(5, 10)));
        assert!(area(Shape::Default, "0,0,1").contains(point(-500, 900)));
    }

    #[test]
    fn a_point_far_outside_an_area_lies_outside_it_without_overflow() {
        let far = point(i64::MAX, i64::MIN);
        for area in [
            area(Shape::Circle, "2147483647,-2147483648,2147483647"),
            area(
                Shape::Ellipse,
                "-2147483648,2147483647,2147483647,2147483647",
            ),
            area(
                Shape::Poly,
                "-2147483648,-2147483648,2147483647,0,0,2147483647",
            ),
        ] {
            assert!(!area.contains(far), "{area:?}");
            assert!(!area.contains(point(i64::MIN, i64::MAX)), "{area:?}");
        }
        assert!(area(Shape::Default, "0,0,1").contains(far));
    }

    #[test]
    fn coordinates_in_percent_of_no_known_space_or_of_another_count_do_not_resolve() {
        for (shape, coords) in [
            (Shape::Circle, "2147483648,50,10"),
            (Shape::Circle, "50%,50,10"),
            (Shape::Circle, "1,2,3,4"),
            (Shape::Rect, "1,2,3"),
            (Shape::Poly, "1,2,3,4"),
        ] {
            assert_eq!(Area::of(shape, coords, None), None, "{shape} {coords}");
        }
    }

    #[test]
    fn an_ellipse_with_a_radius_of_0_holds_its_edge() {
        let flat = area(Shape::Ellipse, "50,50,0,10");
        assert!(flat.contains(point(50, 60)));
        assert!(flat.contains(point(50, 40)));
        assert!(!flat.contains(point(51, 50)));
        assert!(!flat.contains(point(50, 61)));
        let dot = area(Shape::Ellipse, "50,50,0,0");
        assert!(dot.contains(point(50, 50)));
        assert!(!dot.contains(point(50, 51)));
    }
}

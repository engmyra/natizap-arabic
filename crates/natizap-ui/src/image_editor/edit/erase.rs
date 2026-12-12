//! The eraser: which drawn marks a drag through the photo touches, so
//! they can be taken off. What was done to the photo itself stays.

use super::{Area, Op, ShapeKind, Spot};

impl Op {
    /// Whether the eraser can take this step off: the marks drawn on the
    /// photo, not what was done to the photo itself.
    fn drawn(&self) -> bool {
        matches!(
            self,
            Self::Stroke { .. }
                | Self::Shape { .. }
                | Self::Highlight { .. }
                | Self::Text { .. }
                | Self::Stamp { .. }
                | Self::Marker { .. }
                | Self::Pixelate(_)
                | Self::MosaicStroke { .. }
        )
    }

    /// Whether an eraser of `radius` (a fraction of the picture) dragged
    /// through `points` touches this step.
    fn touched(&self, points: &[Spot], radius: f32) -> bool {
        let near = |spot: Spot, reach: f32| {
            points
                .iter()
                .any(|point| (point.x - spot.x).hypot(point.y - spot.y) <= reach)
        };
        let near_line = |from: Spot, to: Spot, reach: f32| {
            points
                .iter()
                .any(|point| segment_distance(*point, from, to) <= reach)
        };
        match self {
            Self::Stroke {
                points: drawn,
                width,
                ..
            }
            | Self::MosaicStroke {
                points: drawn,
                width,
            } => drawn.iter().any(|spot| near(*spot, radius + width / 2.0)),
            Self::Shape {
                kind,
                from,
                to,
                width,
                filled,
                ..
            } => {
                let area = Area::spanning(*from, *to, None, 1.0);
                match kind {
                    ShapeKind::Arrow | ShapeKind::Line => {
                        near_line(*from, *to, radius + width / 2.0)
                    }
                    ShapeKind::Rectangle | ShapeKind::Circle if *filled => {
                        points.iter().any(|point| area.contains(*point))
                    }
                    ShapeKind::Rectangle | ShapeKind::Circle => {
                        let corners = [
                            Spot::new(area.x, area.y),
                            Spot::new(area.x + area.w, area.y),
                            Spot::new(area.x + area.w, area.y + area.h),
                            Spot::new(area.x, area.y + area.h),
                        ];
                        (0..4).any(|side| {
                            near_line(corners[side], corners[(side + 1) % 4], radius + width / 2.0)
                        })
                    }
                }
            }
            Self::Highlight { area, .. } | Self::Pixelate(area) => {
                points.iter().any(|point| area.contains(*point))
            }
            Self::Text { at, size, .. } => near(*at, radius + *size),
            Self::Stamp { at, size, .. } | Self::Marker { at, size, .. } => {
                near(*at, radius + size / 2.0)
            }
            _ => false,
        }
    }
}

/// The steps left after an eraser of `radius` dragged through `points`
/// takes off every drawn mark it touches.
pub(crate) fn erased(ops: &[Op], points: &[Spot], radius: f32) -> Vec<Op> {
    ops.iter()
        .filter(|op| !(op.drawn() && op.touched(points, radius)))
        .cloned()
        .collect()
}

/// How far `point` is from the segment `from` to `to`, in fractions.
fn segment_distance(point: Spot, from: Spot, to: Spot) -> f32 {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let length = dx * dx + dy * dy;
    let along = if length <= f32::EPSILON {
        0.0
    } else {
        (((point.x - from.x) * dx + (point.y - from.y) * dy) / length).clamp(0.0, 1.0)
    };
    (point.x - (from.x + dx * along)).hypot(point.y - (from.y + dy * along))
}

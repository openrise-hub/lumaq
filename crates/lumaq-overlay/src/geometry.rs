use lumaq_core::config::AreaRegion;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    #[must_use]
    pub const fn from_points(p1: Point, p2: Point) -> Self {
        let x = if p1.x < p2.x { p1.x } else { p2.x };
        let y = if p1.y < p2.y { p1.y } else { p2.y };
        let width = p1.x.abs_diff(p2.x);
        let height = p1.y.abs_diff(p2.y);

        Self {
            x,
            y,
            width: if width == 0 { 1 } else { width },
            height: if height == 0 { 1 } else { height },
        }
    }

    #[must_use]
    pub const fn to_area_region(&self) -> AreaRegion {
        AreaRegion {
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
        }
    }

    #[must_use]
    pub fn clamp_to_bounds(&self, max_width: u32, max_height: u32) -> Self {
        if max_width == 0 || max_height == 0 {
            return Self {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            };
        }

        let max_x = i32::try_from(max_width - 1).unwrap_or(i32::MAX);
        let max_y = i32::try_from(max_height - 1).unwrap_or(i32::MAX);
        let x = self.x.clamp(0, max_x);
        let y = self.y.clamp(0, max_y);
        let x_u32 = u32::try_from(x).unwrap_or(0);
        let y_u32 = u32::try_from(y).unwrap_or(0);
        let available_width = max_width.saturating_sub(x_u32);
        let available_height = max_height.saturating_sub(y_u32);
        let width = self.width.clamp(1, available_width);
        let height = self.height.clamp(1, available_height);

        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Point, Rect};

    #[test]
    fn clamp_to_zero_bounds_returns_zero_size() {
        let rect = Rect {
            x: 10,
            y: 20,
            width: 100,
            height: 200,
        };
        let clamped = rect.clamp_to_bounds(0, 0);
        assert_eq!(clamped.width, 0);
        assert_eq!(clamped.height, 0);
        assert_eq!(clamped.x, 0);
        assert_eq!(clamped.y, 0);
    }

    #[test]
    fn clamp_to_large_u32_bounds_stays_non_negative() {
        let rect = Rect {
            x: -50,
            y: 100,
            width: 500,
            height: 400,
        };
        let clamped = rect.clamp_to_bounds(u32::MAX, u32::MAX);
        assert_eq!(clamped.x, 0);
        assert_eq!(clamped.y, 100);
        assert_eq!(clamped.width, 500);
        assert_eq!(clamped.height, 400);
    }

    #[test]
    fn clamp_edge_rect_never_exceeds_bounds() {
        let rect = Rect {
            x: 1919,
            y: 1079,
            width: 50,
            height: 50,
        };
        let clamped = rect.clamp_to_bounds(1920, 1080);
        assert_eq!(clamped.x, 1919);
        assert_eq!(clamped.y, 1079);
        assert_eq!(clamped.width, 1);
        assert_eq!(clamped.height, 1);
    }

    #[test]
    fn from_points_handles_extreme_i32_coordinates_without_overflow() {
        let rect = Rect::from_points(
            Point {
                x: i32::MIN,
                y: i32::MIN,
            },
            Point {
                x: i32::MAX,
                y: i32::MAX,
            },
        );
        assert_eq!(rect.width, u32::MAX);
        assert_eq!(rect.height, u32::MAX);
    }
}

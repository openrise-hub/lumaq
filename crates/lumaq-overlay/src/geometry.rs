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
        let max_x = i32::try_from(max_width.saturating_sub(1)).unwrap_or(i32::MAX);
        let max_y = i32::try_from(max_height.saturating_sub(1)).unwrap_or(i32::MAX);
        let x = self.x.clamp(0, max_x);
        let y = self.y.clamp(0, max_y);
        let x_u32 = u32::try_from(x).unwrap_or(0);
        let y_u32 = u32::try_from(y).unwrap_or(0);
        let width = self.width.min(max_width.saturating_sub(x_u32));
        let height = self.height.min(max_height.saturating_sub(y_u32));

        Self {
            x,
            y,
            width: width.max(1),
            height: height.max(1),
        }
    }
}

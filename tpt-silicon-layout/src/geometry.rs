use serde::{Deserialize, Serialize};

/// A point in nanometer coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

impl Point {
    pub fn new(x: i64, y: i64) -> Self {
        Self { x, y }
    }
}

/// An axis-aligned bounding box in nanometer coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rect {
    pub lo: Point,
    pub hi: Point,
}

impl Rect {
    pub fn new(x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        Self { lo: Point::new(x0, y0), hi: Point::new(x1, y1) }
    }

    pub fn width(&self) -> i64 {
        self.hi.x - self.lo.x
    }

    pub fn height(&self) -> i64 {
        self.hi.y - self.lo.y
    }

    pub fn area(&self) -> i64 {
        self.width() * self.height()
    }

    pub fn center(&self) -> Point {
        Point { x: (self.lo.x + self.hi.x) / 2, y: (self.lo.y + self.hi.y) / 2 }
    }

    pub fn overlaps(&self, other: &Rect) -> bool {
        self.lo.x < other.hi.x
            && self.hi.x > other.lo.x
            && self.lo.y < other.hi.y
            && self.hi.y > other.lo.y
    }

    pub fn contains(&self, p: &Point) -> bool {
        p.x >= self.lo.x && p.x < self.hi.x && p.y >= self.lo.y && p.y < self.hi.y
    }

    /// Minimum distance from a point to this rectangle (0 if inside).
    pub fn distance_to(&self, p: Point) -> i64 {
        let dx = if p.x < self.lo.x {
            self.lo.x - p.x
        } else if p.x > self.hi.x {
            p.x - self.hi.x
        } else {
            0
        };
        let dy = if p.y < self.lo.y {
            self.lo.y - p.y
        } else if p.y > self.hi.y {
            p.y - self.hi.y
        } else {
            0
        };
        // Chebyshev distance (max of x/y distances) for Manhattan geometry
        dx.max(dy)
    }

    /// Minimum distance between two rectangles (0 if overlapping).
    pub fn distance_to_rect(&self, other: &Rect) -> i64 {
        let dx = if self.hi.x <= other.lo.x {
            other.lo.x - self.hi.x
        } else if other.hi.x <= self.lo.x {
            self.lo.x - other.hi.x
        } else {
            0
        };
        let dy = if self.hi.y <= other.lo.y {
            other.lo.y - self.hi.y
        } else if other.hi.y <= self.lo.y {
            self.lo.y - other.hi.y
        } else {
            0
        };
        dx.max(dy)
    }
}

/// A rectilinear polygon (list of vertices, guaranteed axis-aligned edges).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon {
    pub layer: u16,
    pub datatype: u16,
    pub vertices: Vec<Point>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_dimensions() {
        let r = Rect::new(100, 200, 500, 800);
        assert_eq!(r.width(), 400);
        assert_eq!(r.height(), 600);
        assert_eq!(r.area(), 240_000);
    }

    #[test]
    fn rect_center() {
        let r = Rect::new(0, 0, 100, 200);
        assert_eq!(r.center(), Point::new(50, 100));
    }

    #[test]
    fn rect_overlaps() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(50, 50, 150, 150);
        let c = Rect::new(200, 200, 300, 300);
        assert!(a.overlaps(&b));
        assert!(!a.overlaps(&c));
    }

    #[test]
    fn rect_contains_point() {
        let r = Rect::new(0, 0, 100, 100);
        assert!(r.contains(&Point::new(50, 50)));
        assert!(!r.contains(&Point::new(100, 50))); // hi is exclusive
        assert!(!r.contains(&Point::new(150, 50)));
    }

    #[test]
    fn rect_distance_to_point_inside() {
        let r = Rect::new(0, 0, 100, 100);
        assert_eq!(r.distance_to(Point::new(50, 50)), 0);
    }

    #[test]
    fn rect_distance_to_point_outside() {
        let r = Rect::new(0, 0, 100, 100);
        assert_eq!(r.distance_to(Point::new(150, 50)), 50);
        assert_eq!(r.distance_to(Point::new(50, 150)), 50);
    }

    #[test]
    fn rect_distance_to_rect() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(150, 150, 250, 250);
        assert_eq!(a.distance_to_rect(&b), 50);
    }
}

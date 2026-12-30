mod geometry {
    pub mod point {
        use std::ops::{Add, Sub};
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Point {
            pub x: f64,
            pub y: f64,
        }
        impl Point {
            pub const ORIGIN: Point = Point { x: 0.0, y: 0.0 };
            pub fn new(x: f64, y: f64) -> Self {
                Self { x, y }
            }
            pub fn distance(&self, other: &Point) -> f64 {
                ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
            }
        }
        impl Add for Point {
            type Output = Self;
            fn add(self, o: Self) -> Self {
                Self::new(self.x + o.x, self.y + o.y)
            }
        }
        impl Sub for Point {
            type Output = Self;
            fn sub(self, o: Self) -> Self {
                Self::new(self.x - o.x, self.y - o.y)
            }
        }
    }

    pub mod polygon {
        use super::point::Point;

        pub struct Polygon {
            vertices: Vec<Point>,
        }

        impl Polygon {
            pub fn new(vertices: Vec<Point>) -> Option<Self> {
                if vertices.len() < 3 {
                    None
                } else {
                    Some(Self { vertices })
                }
            }

            fn edges(&self) -> Vec<(Point, Point)> {
                let n = self.vertices.len();
                (0..n)
                    .map(|i| (self.vertices[i], self.vertices[(i + 1) % n]))
                    .collect()
            }

            pub fn perimeter(&self) -> f64 {
                self.edges().iter().map(|(a, b)| a.distance(b)).sum()
            }

            pub fn area(&self) -> f64 {
                let twice: f64 = self
                    .edges()
                    .iter()
                    .map(|(a, b)| a.x * b.y - b.x * a.y)
                    .sum();
                twice.abs() / 2.0
            }

            pub fn centroid(&self) -> Point {
                let n = self.vertices.len() as f64;
                let sum = self.vertices.iter().fold(Point::ORIGIN, |acc, p| acc + *p);
                Point::new(sum.x / n, sum.y / n)
            }
        }
    }

    pub use point::Point;
    pub use polygon::Polygon;
}

use geometry::{Point, Polygon};

fn main() {
    let square = Polygon::new(vec![
        Point::new(0.0, 0.0),
        Point::new(4.0, 0.0),
        Point::new(4.0, 4.0),
        Point::new(0.0, 4.0),
    ])
    .expect("enough points");
    println!("perimeter {:.2}", square.perimeter());
    println!("area {:.2}", square.area());
    println!("centroid {:?}", square.centroid());
    println!("{}", Polygon::new(vec![Point::ORIGIN]).is_none());
    println!("{:?}", Point::new(1.0, 2.0) - Point::new(0.5, 0.5));
}

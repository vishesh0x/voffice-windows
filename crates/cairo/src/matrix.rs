/// A change of space, as in Cairo: x' = xx x + xy y + x0, y' = yx x + yy y + y0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    pub xx: f64,
    pub yx: f64,
    pub xy: f64,
    pub yy: f64,
    pub x0: f64,
    pub y0: f64,
}

impl Matrix {
    pub const fn new(xx: f64, yx: f64, xy: f64, yy: f64, x0: f64, y0: f64) -> Matrix {
        Matrix { xx, yx, xy, yy, x0, y0 }
    }

    pub const fn identity() -> Matrix {
        Matrix::new(1.0, 0.0, 0.0, 1.0, 0.0, 0.0)
    }

    /// First `a`, then `b`.
    pub fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
        Matrix {
            xx: a.xx * b.xx + a.yx * b.xy,
            yx: a.xx * b.yx + a.yx * b.yy,
            xy: a.xy * b.xx + a.yy * b.xy,
            yy: a.xy * b.yx + a.yy * b.yy,
            x0: a.x0 * b.xx + a.y0 * b.xy + b.x0,
            y0: a.x0 * b.yx + a.y0 * b.yy + b.y0,
        }
    }

    pub fn translate(&mut self, x: f64, y: f64) {
        *self = Matrix::multiply(&Matrix::new(1.0, 0.0, 0.0, 1.0, x, y), self);
    }

    pub fn scale(&mut self, x: f64, y: f64) {
        *self = Matrix::multiply(&Matrix::new(x, 0.0, 0.0, y, 0.0, 0.0), self);
    }

    pub fn point(&self, x: f64, y: f64) -> (f64, f64) {
        (self.xx * x + self.xy * y + self.x0, self.yx * x + self.yy * y + self.y0)
    }

    pub fn det(&self) -> f64 {
        self.xx * self.yy - self.xy * self.yx
    }

    /// The way back, or None when the space has no area.
    pub fn inverted(&self) -> Option<Matrix> {
        let d = self.det();
        if !d.is_finite() || d == 0.0 || !self.x0.is_finite() || !self.y0.is_finite() {
            return None;
        }
        let (xx, yx, xy, yy) = (self.yy / d, -self.yx / d, -self.xy / d, self.xx / d);
        Some(Matrix { xx, yx, xy, yy, x0: -(self.x0 * xx + self.y0 * xy), y0: -(self.x0 * yx + self.y0 * yy) })
    }
}

/// The affine transformation `[a b c d e f]` of the PDF specification, in the single precision
/// (and the order of operations) of `PDFBox`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Matrix(pub(super) [f32; 6]);

impl Matrix {
    pub(super) const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub(super) const fn translation(x: f32, y: f32) -> Self {
        Self([1.0, 0.0, 0.0, 1.0, x, y])
    }

    /// This transformation followed by `next`.
    pub(super) fn then(self, next: Self) -> Self {
        let (m, n) = (self.0, next.0);
        Self([
            m[0] * n[0] + m[1] * n[2],
            m[0] * n[1] + m[1] * n[3],
            m[2] * n[0] + m[3] * n[2],
            m[2] * n[1] + m[3] * n[3],
            m[4] * n[0] + m[5] * n[2] + n[4],
            m[4] * n[1] + m[5] * n[3] + n[5],
        ])
    }

    /// Moves the origin along the x axis of this coordinate system.
    pub(super) fn advance(&mut self, distance: f32) {
        self.0[4] += distance * self.0[0];
        self.0[5] += distance * self.0[1];
    }

    pub(super) fn x(self) -> f32 {
        self.0[4]
    }

    pub(super) fn y(self) -> f32 {
        self.0[5]
    }

    pub(super) fn scale_x(self) -> f32 {
        length(self.0[0], self.0[1])
    }

    pub(super) fn scale_y(self) -> f32 {
        length(self.0[3], self.0[2])
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "computed in double precision and stored in single precision, like PDFBox"
)]
fn length(along: f32, across: f32) -> f32 {
    if across == 0.0 {
        return along.abs();
    }
    (f64::from(along).powi(2) + f64::from(across).powi(2)).sqrt() as f32
}

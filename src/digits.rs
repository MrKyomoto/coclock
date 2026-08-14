//! The 4×6 pose maps used to build each decimal digit.

/// A pair of clock hands. The names describe which two directions the hands
/// point toward: `BottomRight` points right and down, for example.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pose {
    Horizontal,
    Vertical,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Empty,
}

impl Pose {
    /// Hand angles in degrees, using CSS' convention: 0° points right and 90°
    /// points down. This matches the animation that inspired the application.
    pub const fn angles(self) -> [f64; 2] {
        match self {
            Self::Horizontal => [0.0, 180.0],
            Self::Vertical => [270.0, 90.0],
            Self::TopLeft => [180.0, 270.0],
            Self::TopRight => [0.0, 270.0],
            Self::BottomLeft => [180.0, 90.0],
            Self::BottomRight => [0.0, 90.0],
            Self::Empty => [135.0, 135.0],
        }
    }

    /// A compact, single-cell approximation used when there is not enough
    /// terminal space to draw circular clock faces.
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::Horizontal => "━",
            Self::Vertical => "┃",
            Self::TopLeft => "┛",
            Self::TopRight => "┗",
            Self::BottomLeft => "┓",
            Self::BottomRight => "┏",
            Self::Empty => "╲",
        }
    }
}

use Pose::{
    BottomLeft as BL, BottomRight as BR, Empty as E, Horizontal as H, TopLeft as TL,
    TopRight as TR, Vertical as V,
};

/// Ten digits. Each inner array is row-major and contains a 4×6 grid.
pub const DIGITS: [[Pose; 24]; 10] = [
    [
        BR, H, H, BL, V, BR, BL, V, V, V, V, V, V, V, V, V, V, TR, TL, V, TR, H, H, TL,
    ],
    [
        BR, H, BL, E, TR, BL, V, E, E, V, V, E, E, V, V, E, BR, TL, TR, BL, TR, H, H, TL,
    ],
    [
        BR, H, H, BL, TR, H, BL, V, BR, H, TL, V, V, BR, H, TL, V, TR, H, BL, TR, H, H, TL,
    ],
    [
        BR, H, H, BL, TR, H, BL, V, E, BR, TL, V, E, TR, BL, V, BR, H, TL, V, TR, H, H, TL,
    ],
    [
        BR, BL, BR, BL, V, V, V, V, V, TR, TL, V, TR, H, BL, V, E, E, V, V, E, E, TR, TL,
    ],
    [
        BR, H, H, BL, V, BR, H, TL, V, TR, H, BL, TR, H, BL, V, BR, H, TL, V, TR, H, H, TL,
    ],
    [
        BR, H, H, BL, V, BR, H, TL, V, TR, H, BL, V, BR, BL, V, V, TR, TL, V, TR, H, H, TL,
    ],
    [
        BR, H, H, BL, TR, H, BL, V, E, E, V, V, E, E, V, V, E, E, V, V, E, E, TR, TL,
    ],
    [
        BR, H, H, BL, V, BR, BL, V, V, TR, TL, V, V, BR, BL, V, V, TR, TL, V, TR, H, H, TL,
    ],
    [
        BR, H, H, BL, V, BR, BL, V, V, TR, TL, V, TR, H, BL, V, BR, H, TL, V, TR, H, H, TL,
    ],
];

pub fn poses_for_time(digits: [u8; 6]) -> [Pose; 144] {
    let mut poses = [Pose::Empty; 144];
    for (digit_index, digit) in digits.into_iter().enumerate() {
        let offset = digit_index * 24;
        poses[offset..offset + 24].copy_from_slice(&DIGITS[digit as usize]);
    }
    poses
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pose_uses_a_canonical_angle() {
        for digit in DIGITS {
            for pose in digit {
                for angle in pose.angles() {
                    assert!([0.0, 90.0, 135.0, 180.0, 270.0].contains(&angle));
                }
            }
        }
    }

    #[test]
    fn expands_six_digits_without_crossing_boundaries() {
        let poses = poses_for_time([0, 1, 2, 3, 4, 5]);
        assert_eq!(&poses[0..24], &DIGITS[0]);
        assert_eq!(&poses[120..144], &DIGITS[5]);
    }
}

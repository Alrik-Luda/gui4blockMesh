//! OpenFOAM's small and large numbers in double precision, which its tests and divisions lean
//! on (`doubleScalar.H`).

/// `small`: the relative precision of a number.
pub(crate) const SMALL: f64 = f64::EPSILON;
/// `rootSmall`, its root.
pub(crate) const ROOT_SMALL: f64 = 1.490_116_119_384_765_6e-8;
/// `vSmall`: the smallest ordinary number.
pub(crate) const V_SMALL: f64 = f64::MIN_POSITIVE;
/// `rootVSmall`, its root, which keeps OpenFOAM from dividing by zero.
pub(crate) const ROOT_V_SMALL: f64 = 1.491_668_146_240_041_3e-154;
/// `vGreat`.
pub(crate) const V_GREAT: f64 = f64::MAX / 10.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_roots_are_roots() {
        assert_eq!(ROOT_SMALL, SMALL.sqrt());
        assert_eq!(ROOT_V_SMALL, V_SMALL.sqrt());
    }
}

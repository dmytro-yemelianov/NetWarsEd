use netwars_kernel::fx::*;

#[test]
fn add_is_exact_in_range() {
    assert_eq!(fx_add(FX_ONE, FX_ONE), 2 * FX_ONE);
    assert_eq!(fx_add(FX_ONE, -FX_ONE), 0);
}

#[test]
fn add_saturates_at_both_ends() {
    assert_eq!(fx_add(i32::MAX, 1), i32::MAX);
    assert_eq!(fx_add(i32::MAX, i32::MAX), i32::MAX);
    assert_eq!(fx_add(i32::MIN, -1), i32::MIN);
    assert_eq!(fx_add(i32::MIN, i32::MIN), i32::MIN);
}

#[test]
fn sub_saturates_at_both_ends() {
    assert_eq!(fx_sub(i32::MIN, 1), i32::MIN);
    assert_eq!(fx_sub(i32::MAX, -1), i32::MAX);
    assert_eq!(fx_sub(0, i32::MIN), i32::MAX);
}

#[test]
fn mul_is_exact_in_range() {
    assert_eq!(fx_mul(FX_ONE, FX_ONE), FX_ONE);
    assert_eq!(fx_mul(2 * FX_ONE, 3 * FX_ONE), 6 * FX_ONE);
    assert_eq!(fx_mul(FX_ONE, 0), 0);
    assert_eq!(fx_mul(-2 * FX_ONE, 3 * FX_ONE), -6 * FX_ONE);
}

// Review Focus 1: extremes must saturate, and the i64 intermediate must not overflow.
#[test]
fn mul_saturates_at_extremes() {
    assert_eq!(fx_mul(i32::MAX, i32::MAX), i32::MAX);
    assert_eq!(fx_mul(i32::MIN, i32::MIN), i32::MAX);
    assert_eq!(fx_mul(i32::MIN, i32::MAX), i32::MIN);
    assert_eq!(fx_mul(i32::MAX, i32::MIN), i32::MIN);
}

#[test]
fn mul_shift_truncates_toward_negative_infinity() {
    // 0.5 * 0.5 = 0.25 exactly
    assert_eq!(fx_mul(FX_ONE / 2, FX_ONE / 2), FX_ONE / 4);
    // Documented choice: arithmetic shift floors, it does not round to zero.
    assert_eq!(fx_mul(1, 1), 0);
    assert_eq!(fx_mul(-1, 1), -1);
}

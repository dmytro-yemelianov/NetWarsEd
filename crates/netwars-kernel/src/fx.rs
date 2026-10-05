// Q16.16 fixed-point arithmetic with saturation.
//
// Saturation is chosen deliberately: it makes every operation total, so no
// operation has an error branch and none can panic. Add and sub stay entirely
// in i32 so the guard itself proves the final `a + b` cannot overflow.
pub type Fx = i32;
pub const FX_SHIFT: u32 = 16;
pub const FX_ONE: Fx = 1 << FX_SHIFT;

pub fn fx_from_int(n: i32) -> Fx {
    if n > 32767 {
        i32::MAX
    } else if n < -32768 {
        i32::MIN
    } else {
        n << FX_SHIFT
    }
}

pub fn fx_add(a: Fx, b: Fx) -> Fx {
    if b > 0 && a > i32::MAX - b {
        i32::MAX
    } else if b < 0 && a < i32::MIN - b {
        i32::MIN
    } else {
        a + b
    }
}

pub fn fx_sub(a: Fx, b: Fx) -> Fx {
    if b < 0 && a > i32::MAX + b {
        i32::MAX
    } else if b > 0 && a < i32::MIN + b {
        i32::MIN
    } else {
        a - b
    }
}

pub fn fx_mul(a: Fx, b: Fx) -> Fx {
    // i32 * i32 always fits in i64, so this product cannot overflow.
    let product: i64 = (a as i64) * (b as i64);
    // Arithmetic shift: floors toward negative infinity. Documented choice.
    let shifted: i64 = product >> FX_SHIFT;
    if shifted > 2147483647 {
        i32::MAX
    } else if shifted < -2147483648 {
        i32::MIN
    } else {
        shifted as i32
    }
}

//! Half floats, the bits an `Rgba16Float` or `Rg16Float` texel holds: what
//! a panorama and the BRDF table are uploaded as, and what a test reads
//! back. Written by hand rather than through a crate: two functions.

/// `value` as an IEEE 754 half float's bits, rounded to the nearest (ties
/// to even): past 65504 infinite, under 2⁻²⁴ zero, NaN a quiet NaN.
pub fn to_f16(value: f32) -> u16 {
    let bits = value.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exponent = ((bits >> 23) & 0xff) as i32;
    let mantissa = bits & 0x007f_ffff;
    if exponent == 0xff {
        // Infinite stays infinite; NaN keeps a mantissa bit.
        return sign | 0x7c00 | if mantissa != 0 { 0x0200 } else { 0 };
    }
    let half_exponent = exponent - 127 + 15;
    if half_exponent >= 0x1f {
        return sign | 0x7c00;
    }
    if half_exponent <= 0 {
        // Subnormal: the whole significand shifted down to 2⁻²⁴ steps.
        let shift = (126 - exponent) as u32;
        if shift > 24 {
            return sign;
        }
        let full = mantissa | 0x0080_0000;
        let kept = full >> shift;
        let rest = full & ((1 << shift) - 1);
        let halfway = 1 << (shift - 1);
        let round = rest > halfway || (rest == halfway && kept & 1 == 1);
        // A carry into 0x400 is the smallest normal: the bits say so.
        return sign | (kept + u32::from(round)) as u16;
    }
    let kept = (half_exponent as u32) << 10 | (mantissa >> 13);
    let rest = mantissa & 0x1fff;
    let round = rest > 0x1000 || (rest == 0x1000 && kept & 1 == 1);
    // A carry out of the mantissa steps the exponent, up to infinity.
    sign | (kept + u32::from(round)) as u16
}

/// The value of a half float's `bits`.
pub fn from_f16(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let mantissa = f32::from(bits & 0x03ff);
    match exponent {
        0 => sign * mantissa * 2f32.powi(-24),
        0x1f if mantissa == 0.0 => sign * f32::INFINITY,
        0x1f => f32::NAN,
        _ => sign * (1.0 + mantissa / 1024.0) * 2f32.powi(exponent - 15),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values_round_to_the_nearest_half() {
        for (value, bits) in [
            (0.0f32, 0x0000u16),
            (-0.0, 0x8000),
            (1.0, 0x3c00),
            (0.5, 0x3800),
            (-2.0, 0xc000),
            (65504.0, 0x7bff),
            (65520.0, 0x7c00),
            (f32::INFINITY, 0x7c00),
            (2f32.powi(-24), 0x0001),
            (2f32.powi(-14), 0x0400),
            (1.0e-9, 0x0000),
            // Ties to even: 1 + 2⁻¹¹ is halfway between 1 and 1 + 2⁻¹⁰.
            (1.0 + 2f32.powi(-11), 0x3c00),
            (1.0 + 3.0 * 2f32.powi(-11), 0x3c02),
        ] {
            assert_eq!(to_f16(value), bits, "{value}");
        }
        assert!(from_f16(to_f16(f32::NAN)).is_nan());
    }

    #[test]
    fn every_half_reads_back_as_itself() {
        for bits in 0..=u16::MAX {
            let value = from_f16(bits);
            if value.is_nan() {
                continue;
            }
            assert_eq!(to_f16(value), bits, "{bits:#06x} = {value}");
        }
        // Within half a step of a half float's 11 bits.
        for value in [0.1f32, 2.71, 1234.5, 6.0e-5] {
            let back = from_f16(to_f16(value));
            assert!(
                (back - value).abs() <= value * 2f32.powi(-11),
                "{value} {back}"
            );
        }
    }
}

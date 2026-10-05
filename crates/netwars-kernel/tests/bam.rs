use netwars_kernel::bam::*;
use netwars_kernel::fx::FX_ONE;

#[test]
fn bam_add_wraps_at_full_turn() {
    assert_eq!(bam_add(0, 0), 0);
    assert_eq!(bam_add(60000, 10000), 4464); // 70000 - 65536
    assert_eq!(bam_add(65535, 1), 0);
}

#[test]
fn sin_at_cardinal_points() {
    assert_eq!(bam_sin(0), 0);
    assert_eq!(bam_sin(BAM_QUARTER), FX_ONE);
    assert_eq!(bam_sin(BAM_QUARTER * 2), 0);
    assert_eq!(bam_sin(BAM_QUARTER * 3), -FX_ONE);
}

#[test]
fn cos_is_sin_shifted_by_a_quarter_turn() {
    assert_eq!(bam_cos(0), FX_ONE);
    assert_eq!(bam_cos(BAM_QUARTER), 0);
    assert_eq!(bam_cos(BAM_QUARTER * 2), -FX_ONE);
}

// Every u16 must map into the table without panicking.
#[test]
fn sin_is_total_over_every_angle() {
    let mut a: u32 = 0;
    while a <= 65535 {
        let v = bam_sin(a as u16);
        assert!((-FX_ONE..=FX_ONE).contains(&v), "sin out of range at {a}");
        a += 1;
    }
}

#[test]
fn table_has_exactly_1024_entries() {
    assert_eq!(netwars_kernel::sintable::SIN_TABLE.len(), 1024);
}

use netwars_core::profile::*;

#[test]
fn modern_profile_loads() {
    assert!(load("modern").is_ok());
    assert_eq!(
        load("modern-ir").unwrap().target.as_deref(),
        Some("netwars-ir::combat")
    );
}

#[test]
fn classic_dos_cannot_be_selected() {
    match load("classic-dos") {
        Err(ProfileError::NotSelectable) => {}
        _ => panic!("classic-dos has no measured mechanics and must not be selectable"),
    }
}

#[test]
fn netwarsgl_reference_cannot_be_selected() {
    match load("netwarsgl-reference") {
        Err(ProfileError::NotSelectable) => {}
        _ => panic!("an inferred reconstruction is not a runnable profile"),
    }
}

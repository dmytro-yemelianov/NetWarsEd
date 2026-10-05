use std::collections::BTreeSet;

/// Every entity in the base plan's minimal ontology (§3.1).
const REQUIRED: &[&str] = &[
    "Match",
    "Player",
    "Controller",
    "Ship",
    "Projectile",
    "Weapon",
    "Pose",
    "Velocity",
    "Tick",
    "Resource",
    "ScoreEvent",
    "Observation",
    "RuleProfile",
];

#[derive(serde::Deserialize)]
struct Entity {
    name: String,
    /// A kernel type path, or the literal "not-modelled".
    realized_by: String,
    rationale: String,
}

#[derive(serde::Deserialize)]
struct Ontology {
    entities: Vec<Entity>,
}

fn load() -> Ontology {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/ontology.yaml"
    ))
    .expect("spec/ontology.yaml must exist");
    serde_yaml::from_str(&text).expect("ontology must parse")
}

#[test]
fn every_required_entity_is_present() {
    let o = load();
    let have: BTreeSet<&str> = o.entities.iter().map(|e| e.name.as_str()).collect();
    for want in REQUIRED {
        assert!(have.contains(want), "ontology is missing entity {want}");
    }
}

#[test]
fn every_entity_is_either_realized_or_explicitly_deferred() {
    let o = load();
    for e in &o.entities {
        assert!(
            !e.realized_by.is_empty(),
            "{} must name a kernel type or say not-modelled",
            e.name
        );
        if e.realized_by == "not-modelled" {
            assert!(
                !e.rationale.is_empty(),
                "{} is deferred and must say why",
                e.name
            );
        }
    }
}

#[test]
fn player_and_ship_are_distinct_entities() {
    let o = load();
    let player = o.entities.iter().find(|e| e.name == "Player").unwrap();
    let ship = o.entities.iter().find(|e| e.name == "Ship").unwrap();
    assert_ne!(
        player.realized_by, ship.realized_by,
        "Player and Ship must not collapse to the same type: destroying a ship \
         does not destroy a player or erase their shot history"
    );
}

#[test]
fn projectile_records_a_historical_owner_identity() {
    let o = load();
    let p = o.entities.iter().find(|e| e.name == "Projectile").unwrap();
    assert!(
        p.rationale.contains("owner"),
        "the Projectile entry must document that it carries its owner identity"
    );
}

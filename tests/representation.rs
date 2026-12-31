//! Representation independence: the same subject, however it was built.

use polyglot_conformance::{SubjectState, Value};

fn state_with(fields: &[(&str, Value)]) -> SubjectState {
    let mut state = SubjectState::new(b"agent-rep".to_vec()).unwrap();
    for (name, value) in fields {
        state.identity_mut().insert(name, value.clone()).unwrap();
    }
    state
}

#[test]
fn the_order_fields_were_added_in_does_not_reach_the_bytes() {
    let a = Value::int(1);
    let b = Value::text("two").unwrap();
    let c = Value::bool(true);

    let mut forward = SubjectState::new(b"agent-rep".to_vec()).unwrap();
    for (name, value) in [("a", &a), ("b", &b), ("c", &c)] {
        forward.identity_mut().insert(name, value.clone()).unwrap();
    }

    let mut backward = SubjectState::new(b"agent-rep".to_vec()).unwrap();
    for (name, value) in [("c", &c), ("b", &b), ("a", &a)] {
        backward.identity_mut().insert(name, value.clone()).unwrap();
    }

    assert_eq!(forward.canonical_bytes(), backward.canonical_bytes());
    assert_eq!(forward.state_hash(), backward.state_hash());
}

#[test]
fn the_order_set_elements_were_written_in_does_not_reach_the_bytes() {
    let one = Value::text("one").unwrap();
    let two = Value::text("two").unwrap();

    let forward = state_with(&[("v", Value::set(vec![one.clone(), two.clone()]))]);
    let backward = state_with(&[("v", Value::set(vec![two.clone(), one.clone()]))]);
    let repeated = state_with(&[(
        "v",
        Value::set(vec![one.clone(), two.clone(), one.clone(), two.clone()]),
    )]);

    assert_eq!(forward.canonical_bytes(), backward.canonical_bytes());
    assert_eq!(forward.canonical_bytes(), repeated.canonical_bytes());
    assert_eq!(forward.state_hash(), repeated.state_hash());
}

#[test]
fn the_order_map_keys_were_written_in_does_not_reach_the_bytes() {
    let one = Value::int(1);
    let two = Value::int(2);

    let forward = state_with(&[(
        "v",
        Value::map(vec![("a", one.clone()), ("b", two.clone())]).unwrap(),
    )]);
    let backward = state_with(&[(
        "v",
        Value::map(vec![("b", two.clone()), ("a", one.clone())]).unwrap(),
    )]);

    assert_eq!(forward.canonical_bytes(), backward.canonical_bytes());
    assert_eq!(forward.state_hash(), backward.state_hash());
}

#[test]
fn the_order_of_a_list_does_reach_the_bytes() {
    // A list is ordered, so this is the one place where representation is
    // meaning. Getting this wrong would make two different states share an
    // identity.
    let a = Value::text("a").unwrap();
    let b = Value::text("b").unwrap();

    let forward = state_with(&[("v", Value::list(vec![a.clone(), b.clone()]))]);
    let backward = state_with(&[("v", Value::list(vec![b.clone(), a.clone()]))]);

    assert_ne!(forward.canonical_bytes(), backward.canonical_bytes());
    assert_ne!(forward.state_hash(), backward.state_hash());
}

#[test]
fn an_integer_written_two_ways_is_one_integer() {
    let direct = state_with(&[("v", Value::int(42))]);
    let parsed = state_with(&[("v", Value::from_json_number("42").unwrap())]);
    let negative = state_with(&[("v", Value::from_json_number("-42").unwrap())]);

    assert_eq!(direct.canonical_bytes(), parsed.canonical_bytes());
    assert_ne!(direct.canonical_bytes(), negative.canonical_bytes());
}

#[test]
fn two_states_with_the_same_address_and_fields_are_the_same_subject() {
    let one = state_with(&[("v", Value::int(1))]);
    let two = state_with(&[("v", Value::int(1))]);
    assert!(one.is_same_subject(&two));
    assert_eq!(one, two);
    assert_eq!(one.state_hash(), two.state_hash());
}

#[test]
fn a_different_address_is_a_different_subject() {
    let one = state_with(&[("v", Value::int(1))]);
    let mut two = SubjectState::new(b"agent-other".to_vec()).unwrap();
    two.identity_mut().insert("v", Value::int(1)).unwrap();

    assert!(!one.is_same_subject(&two));
    assert_ne!(one.state_hash(), two.state_hash());
}

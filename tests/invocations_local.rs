#![cfg(feature = "api")]

//! Integration tests for the warlock invocations-known table. They talk to a
//! running dnd5eapi, so they are #[ignore]d by default; run them against the
//! local test stack with:
//!
//! ```text
//! DND_GRAPHQL_API_URL=http://localhost:3001/graphql/2014 \
//!     cargo test --test invocations_local -- --ignored
//! ```

use dnd_character::Character;
use dnd_character::api::classes::ChoosableCustomLevelFeature;

fn new_warlock() -> Character {
    Character::new(
        "warlock".to_string(),
        "Zed".to_string(),
        30,
        "tiefling".to_string(),
        "".to_string(),
        "chaotic-neutral".to_string(),
        "".to_string(),
        "acolyte".to_string(),
        "".to_string(),
    )
}

fn invocation_picks(features: &[ChoosableCustomLevelFeature]) -> Vec<u8> {
    features
        .iter()
        .filter_map(|feature| match feature {
            ChoosableCustomLevelFeature::EldritchInvocations(picks) => Some(*picks),
            _ => None,
        })
        .collect()
}

#[tokio::test]
#[ignore = "requires a running dnd5eapi (set DND_GRAPHQL_API_URL)"]
async fn warlock_gains_invocations_following_the_known_table() {
    let mut character = new_warlock();
    let class = character.classes.0.iter_mut().next().unwrap().1;

    // Creation: no invocations at level 1.
    let features = class.set_level(1).await.expect("set_level(1)");
    assert!(
        invocation_picks(&features).is_empty(),
        "unexpected invocation picks at level 1: {:?}",
        invocation_picks(&features)
    );

    // Level 2: the first two invocations.
    let features = class.set_level(2).await.expect("set_level(2)");
    assert_eq!(invocation_picks(&features), vec![2]);

    // Level 3: none (pact boon level).
    let features = class.set_level(3).await.expect("set_level(3)");
    assert!(invocation_picks(&features).is_empty());

    // Level 4: the third invocation (per the game data table).
    let features = class.set_level(4).await.expect("set_level(4)");
    assert_eq!(invocation_picks(&features), vec![1]);
}

#[tokio::test]
#[ignore = "requires a running dnd5eapi (set DND_GRAPHQL_API_URL)"]
async fn multi_level_jump_grants_all_missed_invocations() {
    let mut character = new_warlock();
    let class = character.classes.0.iter_mut().next().unwrap().1;

    // Jump straight from creation to level 6: the table says 4 invocations.
    class.set_level(1).await.expect("set_level(1)");
    let features = class.set_level(6).await.expect("set_level(6)");
    assert_eq!(invocation_picks(&features), vec![4]);
}

#[tokio::test]
#[ignore = "requires a running dnd5eapi (set DND_GRAPHQL_API_URL)"]
async fn warlock_level_11_no_longer_emits_empty_mystic_arcanum_choice() {
    let mut character = new_warlock();
    let class = character.classes.0.iter_mut().next().unwrap().1;

    class.set_level(10).await.expect("set_level(10)");
    let features = class.set_level(11).await.expect("set_level(11)");

    // The old code mapped mystic-arcanum-6th-level to a choosable feature
    // whose to_options() is vec![vec![]]: an uncompletable pending choice
    // and a guaranteed 404 on apply. It must not be emitted anymore.
    for feature in &features {
        assert!(
            !feature.to_options().iter().any(|slot| slot.is_empty()),
            "feature with an empty option slot leaked into pending choices"
        );
    }
}

#[test]
fn pact_boon_choice_is_saved_on_the_sheet() {
    use dnd_character::api::classes::ChoosableCustomLevelFeatureOption;

    let mut character = new_warlock();
    let class = character.classes.0.iter_mut().next().unwrap().1;

    // The old code printed "not yet implemented" and dropped the choice:
    // the player picked a pact, the request returned 200, nothing was saved.
    class.apply_option(ChoosableCustomLevelFeatureOption::PactOfTheBlade);
    assert_eq!(class.1.warlock_pact.as_deref(), Some("pact-of-the-blade"));

    // The sheet stores the index, and it must survive a serde round trip.
    let json = serde_json::to_value(&character).expect("serialize");
    let back: Character = serde_json::from_value(json).expect("deserialize");
    let class = back.classes.0.values().next().unwrap();
    assert_eq!(class.1.warlock_pact.as_deref(), Some("pact-of-the-blade"));
}

//! Véletlen bemenetekkel ellenőrzött állítások.

use everyname_core::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20000))]

    #[test]
    fn accepted_names_are_unchanged(s in "\\PC{0,60}") {
        if let Ok(n) = PersonName::new(s.clone()) {
            prop_assert_eq!(n.full_name(), s);
        }
    }

    #[test]
    fn any_input_is_handled(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
        if let Ok(s) = decode(&bytes) {
            let _ = flags(s);
            let _ = Query::new(s);
            if let Ok(n) = PersonName::new(s) {
                let _ = (n.keys(), n.sort_as(), n.legacy());
            }
        }
    }

    #[test]
    fn a_name_finds_itself(s in "[\\p{L}\\p{M}\\p{N}' -]{1,40}") {
        if let Ok(n) = PersonName::new(s.clone()) {
            prop_assert!(Query::new(&s).is_empty() || n.matches(&s));
        }
    }

    #[test]
    fn keys_are_stable_when_folded_again(s in "[\\p{L}\\p{M}\\p{N}]{1,20}") {
        let once = Query::new(&s);
        let twice = Query::new(once.joined());
        prop_assert_eq!(twice.joined(), once.joined());
    }
}

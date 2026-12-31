//! Properties checked with random input.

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
        let twice = Query::new(&once.joined().concat());
        prop_assert_eq!(twice.joined(), once.joined());
    }

    #[test]
    fn titles_do_not_change_what_is_found(s in "[\\p{L}\\p{M}\\p{N}' -]{1,40}", t in "(Dr|dr\\.|Prof\\. Dr\\.|PhD|ifj\\.|id\\.)") {
        prop_assume!(!Query::new(&s).is_empty());
        for (titled, plain) in [(format!("{t} {s}"), &s), (format!("{s} {t}"), &s)] {
            let (Ok(a), Ok(b)) = (PersonName::new(titled.clone()), PersonName::new(plain.clone())) else { continue };
            prop_assert!(a.matches(plain) && b.matches(&titled) && a.matches(&titled));
            prop_assert_eq!(a.full_name(), titled);
        }
    }
}

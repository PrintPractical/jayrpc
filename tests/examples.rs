//! Runs the examples, which check themselves what they show.

mod without_serde_json {
    include!("../examples/without_serde_json.rs");

    #[test]
    fn runs() {
        main().unwrap();
    }

    #[test]
    fn keeps_what_its_name_promises() {
        let source = include_str!("../examples/without_serde_json.rs");
        assert!(!source.contains("serde_json"));
    }
}

mod extensions {
    include!("../examples/extensions.rs");

    #[test]
    fn runs() {
        main().unwrap();
    }
}

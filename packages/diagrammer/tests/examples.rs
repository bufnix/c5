use std::fs;
use std::path::Path;

use diagrammer::{canonicalize, parse_cdsl, parse_official, print_cdsl, print_official};

#[test]
fn example_pairs_round_trip() {
    let examples_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let stems = [
        "01-getting-started",
        "02-microservices",
        "03-big-bank",
        "04-e-commerce",
    ];

    for stem in stems {
        let compact_path = examples_dir.join(format!("{stem}.compact.cdsl"));
        let official_path = examples_dir.join(format!("{stem}.official.dsl"));

        let compact_src = fs::read_to_string(&compact_path)
            .unwrap_or_else(|err| panic!("failed to read {}: {err}", compact_path.display()));
        let official_src = fs::read_to_string(&official_path)
            .unwrap_or_else(|err| panic!("failed to read {}: {err}", official_path.display()));

        let compact_ws = parse_cdsl(&compact_src)
            .unwrap_or_else(|err| panic!("{stem}: parse_cdsl failed: {err}"));
        let official_ws = parse_official(&official_src)
            .unwrap_or_else(|err| panic!("{stem}: parse_official failed: {err}"));

        let canon_compact = canonicalize(&compact_ws);
        let canon_official = canonicalize(&official_ws);
        assert_eq!(
            canon_compact, canon_official,
            "{stem}: compact and official models differ"
        );

        let cdsl_from_official = print_cdsl(&official_ws);
        let reparsed_cdsl = parse_cdsl(&cdsl_from_official)
            .unwrap_or_else(|err| panic!("{stem}: reparse print_cdsl(official) failed: {err}"));
        assert_eq!(
            canonicalize(&reparsed_cdsl),
            canon_official,
            "{stem}: official -> cdsl round trip differs"
        );

        let official_from_cdsl = print_official(&compact_ws);
        let reparsed_official = parse_official(&official_from_cdsl)
            .unwrap_or_else(|err| panic!("{stem}: reparse print_official(cdsl) failed: {err}"));
        assert_eq!(
            canonicalize(&reparsed_official),
            canon_compact,
            "{stem}: cdsl -> official round trip differs"
        );
    }
}

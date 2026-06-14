//! Tests for the fuzzy subsequence scoring used by the command palette.

use container_viz::app::palette_score;

#[test]
fn empty_query_scores_nonzero() {
    // An empty query matches everything; callers treat any score as "show it".
    assert!(palette_score("", "Restart") > 0);
}

#[test]
fn non_subsequence_scores_zero() {
    assert_eq!(palette_score("xyz", "Restart"), 0);
    assert_eq!(palette_score("tser", "Restart"), 0, "order matters: chars out of sequence");
}

#[test]
fn matching_is_case_insensitive() {
    assert!(palette_score("RES", "restart") > 0);
    assert!(palette_score("res", "RESTART") > 0);
}

#[test]
fn longer_matches_score_higher() {
    assert!(palette_score("rest", "Restart") > palette_score("re", "Restart"));
}

#[test]
fn score_depends_on_match_length_not_position() {
    // NOTE: the docstring claims "adjacency scores higher", but the current
    // implementation never resets `streak` on a gap, so the score is purely a
    // function of how many query chars match. This test pins the *actual*
    // behaviour; if adjacency weighting is ever implemented, update it.
    assert_eq!(palette_score("sta", "Start"), palette_score("sta", "Restart"));
}

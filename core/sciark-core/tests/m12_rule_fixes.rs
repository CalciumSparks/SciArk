//! M12 regression coverage: conservative negation-aware analysis rules and
//! conflict-safe literature de-duplication.

use sciark_core::analysis::{rule_analysis, PaperAnalysis};
use sciark_core::literature::{dedupe, SearchRecord};

fn analyze(title: &str, abstract_text: &str) -> PaperAnalysis {
    rule_analysis(title, abstract_text, &["sleep".to_string()])
}

fn stance(abstract_text: &str) -> String {
    analyze("Sleep intervention trial", abstract_text).stance
}

fn replicability(abstract_text: &str) -> String {
    analyze("Data and code statement", abstract_text).replicability
}

fn record(
    title: &str,
    authors: &[&str],
    year: Option<i64>,
    doi: Option<&str>,
    abstract_text: &str,
    source: &str,
) -> SearchRecord {
    SearchRecord {
        title: title.to_string(),
        authors: authors.iter().map(|name| name.to_string()).collect(),
        year,
        doi: doi.map(str::to_string),
        abstract_text: abstract_text.to_string(),
        source: source.to_string(),
        ..SearchRecord::default()
    }
}

#[test]
fn negated_safety_does_not_refute_efficacy() {
    assert_eq!(
        stance(
            "The intervention was well tolerated. No significant adverse effects were observed."
        ),
        "unclear"
    );
    assert_eq!(
        stance("No significant adverse effects were observed. The intervention significantly improved working memory."),
        "supports"
    );
    assert_eq!(
        stance("The treatment produced no significant side effects and significantly improved fatigue."),
        "supports"
    );
    assert_eq!(
        stance("The treatment was not associated with significant adverse events, and it significantly improved recovery."),
        "supports"
    );
    assert_eq!(
        stance("The intervention significantly improved not only memory but also mood."),
        "supports"
    );
    assert_eq!(
        stance("The intervention significantly improved outcomes without any significant adverse effects."),
        "supports"
    );
}

#[test]
fn negated_effectiveness_still_refutes() {
    assert_eq!(
        stance("No significant difference in cognition was found between the groups."),
        "refutes"
    );
    assert_eq!(
        stance("The intervention did not significantly improve working memory."),
        "refutes"
    );
    assert_eq!(
        stance("No significant improvement in working memory was observed."),
        "refutes"
    );
    assert_eq!(stance("The treatment was not effective."), "refutes");
    assert_eq!(stance("干预组无显著改善，差异无统计学意义。"), "refutes");
    assert_eq!(
        analyze("睡眠干预试验", "干预组无显著不良反应，且认知显著改善。").stance,
        "supports"
    );
    assert_eq!(
        analyze("睡眠干预安全性", "干预组无显著不良反应。").stance,
        "unclear"
    );
}

#[test]
fn mixed_and_negated_mixed_claims_stay_conservative() {
    assert_eq!(
        stance("The results were mixed across the two outcomes."),
        "mixed"
    );
    assert_eq!(
        stance(
            "The intervention significantly improved mood, but had no significant effect on sleep."
        ),
        "mixed"
    );
    assert_eq!(stance("The results were not mixed."), "unclear");
    assert_eq!(
        stance(
            "No significant adverse effects were reported; cognitive outcomes were not measured."
        ),
        "unclear"
    );
}

#[test]
fn negative_data_and_code_availability_is_not_high_replicability() {
    assert_eq!(
        replicability("No open data and no code availability."),
        "low"
    );
    assert_eq!(
        replicability("The data are not publicly available, and the code is not available."),
        "low"
    );
    assert_eq!(
        replicability("No data were available and no code was available."),
        "low"
    );
    assert_eq!(
        replicability("No open data were available and no code was available."),
        "low"
    );
    assert_eq!(
        replicability("No public data were available, and code was proprietary."),
        "low"
    );
    assert_eq!(
        replicability("Data availability: N/A. Code availability: none."),
        "low"
    );
    assert_eq!(
        replicability("No data sharing was possible; the code was not released."),
        "low"
    );
    assert_eq!(
        replicability("No data or code were deposited in the repository."),
        "low"
    );
    assert_eq!(
        replicability("Data availability: open data. Code availability: not available."),
        "medium"
    );
    assert_eq!(
        replicability("Code is not available and the authors declined to share code."),
        "low"
    );
    assert_eq!(replicability("数据未公开，代码不可获取。"), "low");
}

#[test]
fn positive_availability_baseline_and_restrictions_are_preserved() {
    assert_eq!(replicability("Data availability: open data."), "medium");
    assert_eq!(
        replicability("Data are publicly available at https://example.org/dataset. Code is available on GitHub."),
        "high"
    );
    assert_eq!(replicability("Code is available on GitHub."), "medium");
    assert_eq!(replicability("Data and code are available on OSF."), "high");
    assert_eq!(
        replicability("The study was preregistered; data and code are available on OSF."),
        "high"
    );
    assert_eq!(
        replicability("Data are available on request; code is available on request."),
        "medium"
    );
    assert_eq!(replicability("数据公开，代码可获取。"), "high");
}

#[test]
fn evidence_never_comes_from_a_design_keyword_alone() {
    let trial = analyze(
        "Sleep coaching trial",
        "We randomized 120 adults. The intervention significantly improved working memory.",
    );
    assert_eq!(trial.design, "rct");
    assert_eq!(trial.stance, "supports");
    assert_eq!(trial.sample, "n = 120");
    assert_eq!(trial.evidence, "moderate");
    assert_ne!(trial.evidence, "high");
    assert!(trial.confidence <= 0.8);
    let evidence_label = trial
        .labels
        .iter()
        .find(|label| label.axis == "evidence")
        .expect("evidence label");
    assert!(evidence_label.confidence < 0.8);

    let keyword_only_meta = analyze(
        "A meta-analysis of coaching interventions",
        "This meta-analysis reviews the literature.",
    );
    assert_eq!(keyword_only_meta.design, "meta_analysis");
    assert_eq!(keyword_only_meta.evidence, "low");

    let keyword_only_trial = analyze(
        "A randomized trial of sleep coaching",
        "This randomized trial is described.",
    );
    assert_eq!(keyword_only_trial.design, "rct");
    assert_eq!(keyword_only_trial.evidence, "low");

    let title_only_trial = analyze("A randomized controlled trial of sleep coaching", "");
    assert_eq!(title_only_trial.design, "rct");
    assert_eq!(title_only_trial.evidence, "unknown");

    let cohort = analyze(
        "Sleep coaching cohort",
        "This cohort study followed 300 patients for two years.",
    );
    assert_eq!(cohort.design, "cohort");
    assert_eq!(cohort.evidence, "low");

    let detailed_trial = analyze(
        "Sleep coaching trial",
        "In a randomized trial, the intervention significantly improved cognition (effect size 0.42; 95% CI 0.2 to 0.6).",
    );
    assert_eq!(detailed_trial.design, "rct");
    assert_eq!(detailed_trial.evidence, "moderate");
}

#[test]
fn rule_analysis_is_deterministic() {
    let text = "We randomized 120 adults. No significant adverse effects were observed. The intervention significantly improved mood. Data are available in a repository; code is not available.";
    assert_eq!(
        analyze("Sleep coaching trial", text),
        analyze("Sleep coaching trial", text)
    );
}

#[test]
fn conflicting_dois_never_merge_even_with_identical_title_and_metadata() {
    let records = vec![
        record(
            "Shared title",
            &["Ada Lovelace"],
            Some(2020),
            Some("10.1/a"),
            "first",
            "crossref",
        ),
        record(
            "Shared title",
            &["Ada Lovelace"],
            Some(2020),
            Some("10.1/b"),
            "second",
            "openalex",
        ),
        record(
            "Shared title",
            &["Ada Lovelace"],
            Some(2020),
            None,
            "third",
            "manual",
        ),
    ];
    let (unique, duplicates) = dedupe(records);
    assert_eq!(duplicates, 0);
    assert_eq!(unique.len(), 3);
    assert_eq!(unique[0].doi.as_deref(), Some("10.1/a"));
    assert_eq!(unique[1].doi.as_deref(), Some("10.1/b"));
    assert_eq!(unique[2].doi, None);
    assert_eq!(unique[0].abstract_text, "first");
    assert_eq!(unique[2].abstract_text, "third");
}

#[test]
fn title_chain_cannot_transitively_merge_conflicting_dois() {
    let records = vec![
        record(
            "Shared title",
            &["Ada Lovelace"],
            Some(2020),
            Some("10.1/a"),
            "doi a",
            "crossref",
        ),
        record(
            "Shared title",
            &["Ada Lovelace"],
            Some(2020),
            None,
            "short",
            "openalex",
        ),
        record(
            "Shared title",
            &["Lovelace, A."],
            Some(2020),
            None,
            "a much longer abstract",
            "manual",
        ),
        record(
            "Shared title",
            &["Ada Lovelace"],
            Some(2020),
            Some("10.1/b"),
            "doi b",
            "pubmed",
        ),
    ];
    let (unique, duplicates) = dedupe(records);
    assert_eq!(duplicates, 1);
    assert_eq!(unique.len(), 3);
    assert_eq!(unique[0].doi.as_deref(), Some("10.1/a"));
    assert_eq!(unique[0].abstract_text, "doi a");
    assert_eq!(unique[1].doi, None);
    assert_eq!(unique[1].abstract_text, "a much longer abstract");
    assert_eq!(unique[1].source, "openalex");
    assert_eq!(unique[2].doi.as_deref(), Some("10.1/b"));
    assert_eq!(unique[2].abstract_text, "doi b");
}

#[test]
fn title_fallback_requires_compatible_first_author_and_year() {
    let base = || {
        record(
            "Shared effects of sleep extension",
            &["Ada Lovelace", "Charles Babbage"],
            Some(2020),
            None,
            "short",
            "crossref",
        )
    };

    let matching = record(
        "SHARED effects of <i>sleep</i> extension",
        &["Lovelace, A."],
        Some(2020),
        None,
        "a much longer abstract",
        "openalex",
    );
    let (unique, duplicates) = dedupe(vec![base(), matching]);
    assert_eq!(duplicates, 1);
    assert_eq!(unique.len(), 1);
    assert_eq!(unique[0].abstract_text, "a much longer abstract");
    assert_eq!(unique[0].authors, vec!["Ada Lovelace", "Charles Babbage"]);

    let different_author = record(
        "Shared effects of sleep extension",
        &["Grace Hopper"],
        Some(2020),
        None,
        "other",
        "openalex",
    );
    let (unique, duplicates) = dedupe(vec![base(), different_author]);
    assert_eq!(duplicates, 0);
    assert_eq!(unique.len(), 2);

    let different_year = record(
        "Shared effects of sleep extension",
        &["Ada Lovelace"],
        Some(2021),
        None,
        "other",
        "openalex",
    );
    let (unique, duplicates) = dedupe(vec![base(), different_year]);
    assert_eq!(duplicates, 0);
    assert_eq!(unique.len(), 2);

    let missing_author = record(
        "Shared effects of sleep extension",
        &[],
        Some(2020),
        None,
        "other",
        "openalex",
    );
    let (unique, duplicates) = dedupe(vec![base(), missing_author.clone(), missing_author]);
    assert_eq!(duplicates, 0);
    assert_eq!(unique.len(), 3);

    let missing_year = record(
        "Shared effects of sleep extension",
        &["Ada Lovelace"],
        None,
        None,
        "other",
        "openalex",
    );
    let (unique, duplicates) = dedupe(vec![base(), missing_year.clone(), missing_year]);
    assert_eq!(duplicates, 0);
    assert_eq!(unique.len(), 3);

    let blank_doi = record(
        "Shared effects of sleep extension",
        &["Lovelace, Ada"],
        Some(2020),
        Some("   "),
        "blank doi is absent",
        "manual",
    );
    let (unique, duplicates) = dedupe(vec![base(), blank_doi]);
    assert_eq!(duplicates, 1);
    assert_eq!(unique.len(), 1);
}

#[test]
fn normalized_same_doi_merges_but_one_sided_doi_does_not_title_merge() {
    let first = record(
        "Attention Is All You Need",
        &["Ada Lovelace"],
        Some(2020),
        Some("https://doi.org/10.1000/ABC"),
        "short",
        "crossref",
    );
    let same_doi = record(
        "Attention Is All You Need",
        &["Lovelace, A."],
        Some(2020),
        Some("10.1000/abc."),
        "a much longer abstract",
        "openalex",
    );
    let no_doi = record(
        "Attention Is All You Need",
        &["Ada Lovelace"],
        Some(2020),
        None,
        "no doi copy",
        "manual",
    );
    let (unique, duplicates) = dedupe(vec![first, same_doi, no_doi]);
    assert_eq!(duplicates, 1);
    assert_eq!(unique.len(), 2);
    assert_eq!(
        unique[0].doi.as_deref(),
        Some("https://doi.org/10.1000/ABC")
    );
    assert_eq!(unique[0].abstract_text, "a much longer abstract");
    assert_eq!(unique[0].source, "crossref");
    assert_eq!(unique[1].doi, None);
    assert_eq!(unique[1].abstract_text, "no doi copy");
}

#[test]
fn dedupe_is_deterministic_and_keeps_first_occurrence_order() {
    let records = vec![
        record(
            "Second paper",
            &["Ada Lovelace"],
            Some(2021),
            Some("10.1/two"),
            "short",
            "crossref",
        ),
        record(
            "First paper",
            &["Ada Lovelace"],
            Some(2020),
            None,
            "short",
            "openalex",
        ),
        record(
            "Second paper",
            &["Ada Lovelace"],
            Some(2021),
            Some("10.1/two"),
            "longer abstract for two",
            "openalex",
        ),
        record(
            "First paper",
            &["Ada Lovelace"],
            Some(2020),
            None,
            "longer abstract for one",
            "crossref",
        ),
    ];
    let (unique, duplicates) = dedupe(records.clone());
    assert_eq!(duplicates, 2);
    assert_eq!(unique.len(), 2);
    assert_eq!(unique[0].title, "Second paper");
    assert_eq!(unique[0].abstract_text, "longer abstract for two");
    assert_eq!(unique[1].title, "First paper");
    assert_eq!(unique[1].abstract_text, "longer abstract for one");
    assert_eq!(unique, dedupe(records.clone()).0);
    assert_eq!(duplicates, dedupe(records).1);
}

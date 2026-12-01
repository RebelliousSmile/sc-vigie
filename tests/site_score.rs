//! Note de surveillance (#66, `docs/score.md`) : valeurs de référence,
//! classement des contrôles, permutation, monotonie et codes de raison.

use vigie::capability::{AgentFamily, Control};
use vigie::checks::CheckKind;
use vigie::finding::Severity;
use vigie::site_score::{
    CAP_POINTS_CRITICAL, Cap, Category, Evaluation, FORMULA_VERSION, Input, LABEL_CAP_CRITICAL,
    LABEL_CAP_INTEGRITY, LABEL_CAP_WARNING, Letter, OpenFinding, Reason, SiteScore, category_of,
    compute,
};

const CRIT: Severity = Severity::Critical;
const WARN: Severity = Severity::Warning;
const INFO: Severity = Severity::Info;

/// Contrôle représentatif de chaque catégorie.
fn control_of(category: Category) -> Control {
    match category {
        Category::Transport => Control::Check(CheckKind::Tls),
        Category::Headers => Control::Check(CheckKind::Headers),
        Category::Exposure => Control::Check(CheckKind::Exposed),
        Category::Components => Control::Vulns,
        Category::Integrity => Control::Agent(AgentFamily::Root),
    }
}

fn input(findings: &[(Category, Severity, usize)], evaluated: [bool; 5]) -> Input {
    let mut out = Input::healthy();
    for (category, severity, n) in findings {
        for _ in 0..*n {
            out.findings.push(OpenFinding {
                control: control_of(*category),
                severity: *severity,
            });
        }
    }
    for (i, e) in evaluated.iter().enumerate() {
        out.evaluations[i] = if *e {
            Evaluation::ok()
        } else {
            Evaluation::not(Reason::NeverRun)
        };
    }
    out
}

const ALL: [bool; 5] = [true; 5];

fn points_letter(score: &SiteScore) -> (Option<u8>, Option<Letter>) {
    (score.points, score.letter)
}

#[test]
fn reference_values() {
    // Exposition : 1 critique + 4 avertissements + 33 informations.
    let s = compute(&input(
        &[
            (Category::Exposure, CRIT, 1),
            (Category::Exposure, WARN, 4),
            (Category::Exposure, INFO, 33),
        ],
        ALL,
    ));
    assert_eq!(s.category(Category::Exposure).note, 0);
    assert_eq!(points_letter(&s), (Some(64), Some(Letter::D)));
    // Un avertissement de transport : catégorie 85, 96 plafonné à 89.
    let s = compute(&input(&[(Category::Transport, WARN, 1)], ALL));
    assert_eq!(s.category(Category::Transport).note, 85);
    assert_eq!(points_letter(&s), (Some(89), Some(Letter::B)));
    // Dérive d'intégrité seule : catégorie 85, 97 plafonné à 79.
    let mut i = Input::healthy();
    i.findings.push(OpenFinding {
        control: Control::Integrity,
        severity: WARN,
    });
    let s = compute(&i);
    assert_eq!(s.category(Category::Integrity).note, 85);
    assert_eq!(points_letter(&s), (Some(79), Some(Letter::C)));
    // Site sain.
    let s = compute(&Input::healthy());
    assert_eq!(points_letter(&s), (Some(100), Some(Letter::A)));
    assert_eq!(s.coverage, 100);
    assert_eq!(s.version, FORMULA_VERSION);
    // Sans agent : intégrité non évaluée, couverture 85, lettre B.
    let s = compute(&input(&[], [true, true, true, true, false]));
    assert_eq!(s.coverage, 85);
    assert_eq!(points_letter(&s), (Some(100), Some(Letter::B)));
    // Couverture 40 (transport 25 + intégrité 15) : ni points ni lettre.
    let s = compute(&input(&[], [true, false, false, false, true]));
    assert_eq!(s.coverage, 40);
    assert_eq!(points_letter(&s), (None, None));
    // Racine introuvable sur un site sain : intégrité 60, 94 plafonné à 64.
    let s = compute(&input(&[(Category::Integrity, CRIT, 1)], ALL));
    assert_eq!(s.category(Category::Integrity).note, 60);
    assert_eq!(points_letter(&s), (Some(64), Some(Letter::D)));
    // Perte d'évaluation de transport : 91 points inchangés, lettre A puis B.
    let findings = [
        (Category::Transport, INFO, 9),
        (Category::Components, INFO, 1),
        (Category::Integrity, INFO, 1),
        (Category::Headers, INFO, 1),
    ];
    let before = compute(&input(&findings, ALL));
    let after = compute(&input(&findings, [false, true, true, true, true]));
    assert_eq!(points_letter(&before), (Some(91), Some(Letter::A)));
    assert_eq!(points_letter(&after), (Some(91), Some(Letter::B)));
    assert_eq!(after.coverage, 75);
}

#[test]
fn dispute_values_and_coverage() {
    // Dix composants dérogés (informations) : 92 points.
    let s = compute(&input(&[(Category::Components, INFO, 10)], ALL));
    assert_eq!(s.category(Category::Components).note, 70);
    assert_eq!(s.points, Some(92));
    // Couvertures 85, 75, 60.
    assert_eq!(
        compute(&input(&[], [true, true, true, true, false])).coverage,
        85
    );
    assert_eq!(
        compute(&input(&[], [true, true, true, false, true])).coverage,
        75
    );
    assert_eq!(
        compute(&input(&[], [true, true, true, false, false])).coverage,
        60
    );
    // Aucune catégorie évaluée : ni points ni lettre, sans panique.
    let s = compute(&input(&[], [false; 5]));
    assert_eq!((s.coverage, s.points, s.letter), (0, None, None));
}

#[test]
fn caps_and_labels() {
    // Critique d'un contrôle hors note : sans effet.
    let mut i = Input::healthy();
    for control in [
        Control::Check(CheckKind::Content),
        Control::Check(CheckKind::Custom),
        Control::Heartbeat,
        Control::Logs,
        Control::Typology,
        Control::VulnsSync,
        Control::Errors,
    ] {
        i.findings.push(OpenFinding {
            control,
            severity: CRIT,
        });
    }
    let s = compute(&i);
    assert_eq!(points_letter(&s), (Some(100), Some(Letter::A)));
    assert_eq!(s.caps, 0);
    // Libellés et cause liante : critique avant dérive avant avertissement.
    let mut i = Input::healthy();
    i.findings.push(OpenFinding {
        control: Control::Integrity,
        severity: WARN,
    });
    let s = compute(&i);
    assert_eq!(s.cap_label().as_deref(), Some(LABEL_CAP_INTEGRITY));
    i.findings.push(OpenFinding {
        control: Control::Check(CheckKind::Exposed),
        severity: CRIT,
    });
    let s = compute(&i);
    assert_eq!(s.cap_label().as_deref(), Some(LABEL_CAP_CRITICAL));
    assert!(s.points.unwrap() <= CAP_POINTS_CRITICAL as u8);
    let s = compute(&input(&[(Category::Transport, WARN, 1)], ALL));
    assert_eq!(s.cap_label().as_deref(), Some(LABEL_CAP_WARNING));
    // À égalité de lettre, l'avertissement passe avant la couverture.
    let s = compute(&input(
        &[(Category::Transport, WARN, 1)],
        [true, true, true, true, false],
    ));
    assert_eq!(s.binding_cap(), Some(Cap::Warning));
    let s = compute(&input(&[], [true, true, true, true, false]));
    assert_eq!(s.cap_label().as_deref(), Some("plafond : couverture 85"));
}

#[test]
fn agent_root_and_must_contain_are_critical_but_not_integrity_drift() {
    for family in [
        AgentFamily::Root,
        AgentFamily::MustContain,
        AgentFamily::CriticalFile,
    ] {
        let mut i = Input::healthy();
        i.findings.push(OpenFinding {
            control: Control::Agent(family),
            severity: CRIT,
        });
        let s = compute(&i);
        assert!(s.has_cap(Cap::Critical));
        assert!(!s.has_cap(Cap::Integrity));
        assert_eq!(s.letter, Some(Letter::D));
    }
}

#[test]
fn a_critical_with_an_inconclusive_check_keeps_its_cap() {
    // Contrôle en erreur : catégorie non évaluée, mais le constat ouvert compte.
    let s = compute(&input(
        &[(Category::Transport, CRIT, 1)],
        [false, true, true, true, true],
    ));
    assert!(s.has_cap(Cap::Critical));
    assert_eq!(s.letter, Some(Letter::D));
}

#[test]
fn every_control_is_classified() {
    use Category::*;
    let expected = |c: Control| -> Option<Category> {
        Some(match c.name() {
            "tls" => Transport,
            "headers" => Headers,
            "exposed" | "installer" | "agent:uploads-php" => Exposure,
            "vulns" => Components,
            "agent:integrity" | "agent:root" | "agent:critical-file" | "agent:must-contain" => {
                Integrity
            }
            "content" | "custom" | "heartbeat" | "logs" | "agent:errors" | "typology"
            | "vulns-sync" => return None,
            other => panic!("contrôle non classé dans le test : {other}"),
        })
    };
    assert_eq!(Control::ALL.len(), 17);
    for control in Control::ALL {
        assert_eq!(category_of(control), expected(control), "{control}");
    }
    let scored = Control::ALL
        .iter()
        .filter(|c| category_of(**c).is_some())
        .count();
    assert_eq!(scored, 10);
}

#[test]
fn permutation_has_no_effect() {
    let mut i = input(
        &[
            (Category::Exposure, CRIT, 1),
            (Category::Transport, WARN, 2),
            (Category::Headers, INFO, 3),
            (Category::Components, WARN, 1),
        ],
        ALL,
    );
    let a = compute(&i);
    i.findings.reverse();
    assert_eq!(compute(&i), a);
    i.findings.rotate_left(3);
    assert_eq!(compute(&i), a);
}

#[test]
fn reasons_follow_the_precedence_table() {
    let order = [
        Reason::NoAgent,
        Reason::NoReference,
        Reason::NoInventory(None),
        Reason::EmptyInventory,
        Reason::Stale,
        Reason::Reconcile,
        Reason::SourceUndeclared("a".into()),
        Reason::SourceRefused("a".into()),
        Reason::SourceNotLoaded("a".into()),
        Reason::VulnsSync("a".into()),
        Reason::NeverRun,
    ];
    for pair in order.windows(2) {
        assert!(pair[0].precedence() < pair[1].precedence());
    }
    for reason in &order {
        assert!(reason.code().is_ascii());
        assert_eq!(Reason::parse(&reason.code()).as_ref(), Some(reason));
    }
    assert_eq!(
        Reason::SourceRefused("wordfence".into()).to_string(),
        "source wordfence refusée"
    );
    assert_eq!(
        Reason::SourceRefused("wordfence".into()).code(),
        "source-refusee:wordfence"
    );
}

#[test]
fn rank_orders_worst_first_with_empty_lowest() {
    let empty = compute(&input(&[], [false; 5]));
    let f = compute(&input(&[(Category::Exposure, CRIT, 9)], ALL));
    let b95 = compute(&input(&[], [true, true, true, true, false]));
    let a100 = compute(&Input::healthy());
    assert!(empty.rank() < f.rank());
    assert!(f.rank() < b95.rank());
    assert!(b95.rank() < a100.rank());
    // 95 B avant 100 A : la lettre d'abord.
    let b = compute(&input(&[], [true, true, true, false, true]));
    assert_eq!(b.letter, Some(Letter::B));
    assert!(b.rank() < a100.rank());
    // À lettre et points égaux, la couverture la plus basse est la pire.
    let lo = compute(&input(&[], [true, true, true, false, false]));
    assert!(lo.rank() < b.rank());
}

/// Rang numérique pour comparer des états : vide < F < … < A.
fn letter_rank(l: Option<Letter>) -> u8 {
    match l {
        None => 0,
        Some(Letter::F) => 1,
        Some(Letter::E) => 2,
        Some(Letter::D) => 3,
        Some(Letter::C) => 4,
        Some(Letter::B) => 5,
        Some(Letter::A) => 6,
    }
}

/// Un état n'est jamais meilleur qu'un autre qui a plus de constats ou moins
/// d'évaluations : points et lettre ne montent pas.
fn not_better(worse: &SiteScore, better: &SiteScore) -> bool {
    match (worse.points, better.points) {
        (Some(w), Some(b)) => w <= b && letter_rank(worse.letter) <= letter_rank(better.letter),
        (None, _) => letter_rank(worse.letter) <= letter_rank(better.letter),
        (Some(_), None) => false,
    }
}

struct Xorshift(u64);

impl Xorshift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }
}

#[test]
fn adding_a_finding_or_losing_an_evaluation_never_raises_the_score() {
    // Grille : 32 états d'évaluation × une catégorie × 0, 1, 2 et 5 constats
    // par gravité × un pas d'ajout.
    let levels = [0usize, 1, 2, 5];
    for mask in 0u8..32 {
        let evaluated: [bool; 5] = std::array::from_fn(|i| mask & (1 << i) != 0);
        for category in Category::ALL {
            for &c in &levels {
                for &w in &levels {
                    for &i in &levels {
                        let base = [
                            (category, CRIT, c),
                            (category, WARN, w),
                            (category, INFO, i),
                        ];
                        let before = compute(&input(&base, evaluated));
                        for severity in [CRIT, WARN, INFO] {
                            let mut more = base.to_vec();
                            more.push((category, severity, 1));
                            let after = compute(&input(&more, evaluated));
                            assert!(
                                not_better(&after, &before),
                                "{mask} {category:?} {severity:?}"
                            );
                        }
                        for lost in 0..5 {
                            if evaluated[lost] {
                                let mut fewer = evaluated;
                                fewer[lost] = false;
                                let after = compute(&input(&base, fewer));
                                assert!(not_better(&after, &before), "perte {lost}");
                            }
                        }
                    }
                }
            }
        }
    }
    // Tirage à graine fixe : cinq catégories à la fois, dérive d'intégrité
    // comprise.
    let mut rng = Xorshift(0x9E37_79B9_7F4A_7C15);
    for _ in 0..100_000 {
        let evaluated: [bool; 5] = std::array::from_fn(|_| rng.below(10) < 7);
        let mut base: Vec<(Category, Severity, usize)> = Vec::new();
        for category in Category::ALL {
            base.push((category, CRIT, [0, 0, 1, 2][rng.below(4)]));
            base.push((category, WARN, [0, 1, 2, 4][rng.below(4)]));
            base.push((category, INFO, [0, 1, 3, 9, 33][rng.below(5)]));
        }
        let drift = rng.below(2) == 1;
        let before = compute(&input_with_drift(&base, evaluated, drift));
        let category = Category::ALL[rng.below(5)];
        let severity = [CRIT, WARN, INFO][rng.below(3)];
        let mut more = base.clone();
        more.push((category, severity, 1));
        let after = compute(&input_with_drift(&more, evaluated, drift));
        assert!(not_better(&after, &before));
        let lost = rng.below(5);
        let mut fewer = evaluated;
        fewer[lost] = false;
        let after = compute(&input_with_drift(&base, fewer, drift));
        assert!(not_better(&after, &before));
    }
}

fn input_with_drift(
    findings: &[(Category, Severity, usize)],
    evaluated: [bool; 5],
    drift: bool,
) -> Input {
    let mut i = input(findings, evaluated);
    if drift {
        i.findings.push(OpenFinding {
            control: Control::Integrity,
            severity: WARN,
        });
    }
    i
}

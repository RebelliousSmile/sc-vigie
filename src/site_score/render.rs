//! Rendu texte de la note (#66) pour `vigie status` et `vigie site list` :
//! lecture de la ligne courante seulement, jamais de recalcul. Les libellés
//! de plafond et la phrase de cadrage sont ceux du module (`docs/score.md`).

use super::storage::StoredScore;
use super::{Category, FRAMING};

/// Dernière colonne de `vigie site list` : `lettre points/couverture`
/// (`B 100/85`), `- -/40` sous couverture 50, `n/d` sans ligne de note.
pub fn list_column(score: Option<&StoredScore>) -> String {
    let Some(s) = score else {
        return "n/d".to_owned();
    };
    match (s.letter, s.points) {
        (Some(letter), Some(points)) => format!("{letter} {points}/{}", s.coverage),
        _ => format!("- -/{}", s.coverage),
    }
}

/// Lignes de `vigie status` pour un site (sans la phrase de cadrage, que
/// l'appelant affiche une fois).
pub fn status_lines(
    score: &StoredScore,
    trend: Option<i32>,
    age: &str,
    unreachable: bool,
) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    match (score.letter, score.points) {
        (Some(letter), Some(points)) => parts.push(format!("{letter} {points}/100")),
        _ => parts.push("aucune note (sous couverture 50 : ni points ni lettre)".to_owned()),
    }
    parts.push(format!("couverture {} %", score.coverage));
    parts.push(format!("formule v{}", score.version));
    parts.push(format!("calculée il y a {age}"));
    if let Some(trend) = trend {
        parts.push(format!("tendance {trend:+} sur 30 j"));
    }
    if score.waived_groups > 0 {
        parts.push(format!("dont {} groupe(s) dérogé(s)", score.waived_groups));
    }
    if unreachable {
        parts.push("injoignable".to_owned());
    }
    let mut lines = vec![format!("    note : {}", parts.join(", "))];
    if score.points.is_none() && score.counts[0] > 0 {
        lines.push(format!("    critiques ouverts : {}", score.counts[0]));
    }
    if let Some(label) = score.cap_label() {
        lines.push(format!("    {label}"));
    }
    for category in Category::ALL {
        if score.evaluated[category.index()] {
            continue;
        }
        let reason = score
            .reason_of(category)
            .map_or_else(|| "raison inconnue".to_owned(), |r| r.to_string());
        lines.push(format!("    {} : {reason}", category.not_evaluated()));
    }
    lines
}

/// Phrase de cadrage, affichée une fois après les notes.
pub fn framing() -> &'static str {
    FRAMING
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site_score::{Evaluation, Input, Reason, compute};

    fn stored(input: &Input) -> StoredScore {
        StoredScore::from_score("site-a", 1, &compute(input))
    }

    #[test]
    fn the_list_column_has_three_shapes() {
        let mut input = Input::healthy();
        input.evaluations[4] = Evaluation::not(Reason::NoAgent);
        assert_eq!(list_column(Some(&stored(&input))), "B 100/85");
        let mut input = Input::healthy();
        input.evaluations = std::array::from_fn(|i| {
            if i == 0 || i == 4 {
                Evaluation::ok()
            } else {
                Evaluation::not(Reason::NeverRun)
            }
        });
        assert_eq!(list_column(Some(&stored(&input))), "- -/40");
        assert_eq!(list_column(None), "n/d");
    }

    #[test]
    fn status_names_the_cap_and_the_reason_of_each_unevaluated_category() {
        let mut input = Input::healthy();
        input.evaluations[3] = Evaluation::not(Reason::SourceRefused("wordfence".into()));
        let lines = status_lines(&stored(&input), Some(-3), "2 min", true).join("\n");
        assert!(lines.contains("B 100/100"), "{lines}");
        assert!(lines.contains("couverture 75 %"), "{lines}");
        assert!(lines.contains("tendance -3 sur 30 j"), "{lines}");
        assert!(lines.contains("injoignable"), "{lines}");
        assert!(lines.contains("plafond : couverture 75"), "{lines}");
        assert!(
            lines.contains("composants non évalués : source wordfence refusée"),
            "{lines}"
        );
    }
}

//! Note de surveillance d'un site (issue #66, `docs/score.md`) : fonction
//! pure, sans horloge, sans base et sans flottant. Les points disent ce que
//! Vigie a observé de mauvais ; la couverture dit combien Vigie a pu observer,
//! et seule elle sanctionne un manque de mesure.
#![deny(clippy::float_arithmetic)]

pub mod inputs;
pub mod render;
pub mod storage;

use std::fmt;

use crate::capability::{AgentFamily, Control};
use crate::checks::CheckKind;
use crate::finding::Severity;

/// Version de la formule, enregistrée avec chaque point : à incrémenter à
/// chaque changement de barème, de table de rattachement ou de contrôle noté.
pub const FORMULA_VERSION: u16 = 1;

/// Pénalités par gravité, sur une note de catégorie qui part de 100.
pub const PENALTY_CRITICAL: u32 = 40;
pub const PENALTY_WARNING: u32 = 15;
pub const PENALTY_INFO: u32 = 3;

/// Plafonds de points : un critique ouvert, une dérive d'empreinte, un
/// avertissement ouvert.
pub const CAP_POINTS_CRITICAL: u32 = 64;
pub const CAP_POINTS_INTEGRITY: u32 = 79;
pub const CAP_POINTS_WARNING: u32 = 89;
/// Sous cette couverture : ni points ni lettre.
pub const MIN_COVERAGE: u8 = 50;

/// Libellés exacts, repris dans `docs/score.md` et assertés par les tests.
pub const LABEL_CAP_CRITICAL: &str = "plafond : critique ouvert";
pub const LABEL_CAP_INTEGRITY: &str = "plafond : dérive d'empreinte";
pub const LABEL_CAP_WARNING: &str = "plafond : avertissement ouvert";
pub const FRAMING: &str =
    "Note de surveillance : mesure ce que Vigie observe, ne garantit pas que le site est sûr.";

/// Catégories de la note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Transport,
    Headers,
    Exposure,
    Components,
    Integrity,
}

impl Category {
    pub const ALL: [Self; 5] = [
        Self::Transport,
        Self::Headers,
        Self::Exposure,
        Self::Components,
        Self::Integrity,
    ];

    /// Poids, de somme 100.
    pub fn weight(self) -> u32 {
        match self {
            Self::Transport => 25,
            Self::Exposure => 25,
            Self::Components => 25,
            Self::Integrity => 15,
            Self::Headers => 10,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Transport => 0,
            Self::Headers => 1,
            Self::Exposure => 2,
            Self::Components => 3,
            Self::Integrity => 4,
        }
    }

    /// Nom stable (API, base).
    pub fn name(self) -> &'static str {
        match self {
            Self::Transport => "transport",
            Self::Headers => "headers",
            Self::Exposure => "exposure",
            Self::Components => "components",
            Self::Integrity => "integrity",
        }
    }

    /// Catégorie nommée dans une phrase « … non évalué » (`status`).
    pub fn not_evaluated(self) -> &'static str {
        match self {
            Self::Transport => "transport non évalué",
            Self::Headers => "en-têtes non évalués",
            Self::Exposure => "exposition non évaluée",
            Self::Components => "composants non évalués",
            Self::Integrity => "intégrité non évaluée",
        }
    }

    /// Libellé affiché.
    pub fn label(self) -> &'static str {
        match self {
            Self::Transport => "transport",
            Self::Headers => "en-têtes",
            Self::Exposure => "exposition",
            Self::Components => "composants",
            Self::Integrity => "intégrité",
        }
    }
}

/// Rattachement d'un contrôle à une catégorie ; `None` pour les contrôles
/// hors note (disponibilité et exploitation, pas sécurité). `match` sans
/// joker : un contrôle ajouté au registre ne compile plus sans être classé.
pub fn category_of(control: Control) -> Option<Category> {
    match control {
        Control::Check(kind) => match kind {
            CheckKind::Tls => Some(Category::Transport),
            CheckKind::Headers => Some(Category::Headers),
            CheckKind::Exposed | CheckKind::Installer => Some(Category::Exposure),
            CheckKind::Content | CheckKind::Custom => None,
        },
        Control::Agent(family) => match family {
            AgentFamily::UploadsPhp => Some(Category::Exposure),
            AgentFamily::Root | AgentFamily::CriticalFile | AgentFamily::MustContain => {
                Some(Category::Integrity)
            }
        },
        Control::Integrity => Some(Category::Integrity),
        Control::Vulns => Some(Category::Components),
        Control::Heartbeat
        | Control::Errors
        | Control::Logs
        | Control::Typology
        | Control::VulnsSync => None,
    }
}

/// Lettre de la note, de la meilleure à la pire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Letter {
    A,
    B,
    C,
    D,
    E,
    F,
}

impl Letter {
    pub fn from_points(points: u32) -> Self {
        match points {
            90..=u32::MAX => Self::A,
            80..=89 => Self::B,
            65..=79 => Self::C,
            50..=64 => Self::D,
            35..=49 => Self::E,
            _ => Self::F,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
            Self::F => "F",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "A" => Self::A,
            "B" => Self::B,
            "C" => Self::C,
            "D" => Self::D,
            "E" => Self::E,
            "F" => Self::F,
            _ => return None,
        })
    }

    /// Valeur de rang : A la plus haute, F la plus basse ; « vide » vaut 0
    /// ([`letter_rank`]).
    pub fn rank(self) -> u8 {
        match self {
            Self::A => 6,
            Self::B => 5,
            Self::C => 4,
            Self::D => 3,
            Self::E => 2,
            Self::F => 1,
        }
    }
}

/// Rang d'une lettre éventuelle : « vide » (0) est plus bas que F (1).
pub fn letter_rank(letter: Option<Letter>) -> u8 {
    letter.map_or(0, Letter::rank)
}

impl fmt::Display for Letter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Pourquoi une catégorie n'est pas évaluée. Le code (ASCII) est stocké en
/// base et servi par l'API ; le libellé accentué vient de [`fmt::Display`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reason {
    NoAgent,
    NoReference,
    /// Aucune source d'inventaire déclarée ou aucun inventaire reçu ; avec
    /// l'identifiant de la source (`agent`, `ci`) quand deux sont déclarées
    /// et qu'une seule manque.
    NoInventory(Option<String>),
    EmptyInventory,
    Stale,
    Reconcile,
    SourceUndeclared(String),
    SourceRefused(String),
    SourceNotLoaded(String),
    VulnsSync(String),
    NeverRun,
}

impl Reason {
    /// Rang dans la table de précédence : le plus petit gagne.
    pub fn precedence(&self) -> u8 {
        match self {
            Self::NoAgent => 0,
            Self::NoReference => 1,
            Self::NoInventory(_) => 2,
            Self::EmptyInventory => 3,
            Self::Stale => 4,
            Self::Reconcile => 5,
            Self::SourceUndeclared(_) => 6,
            Self::SourceRefused(_) => 7,
            Self::SourceNotLoaded(_) => 8,
            Self::VulnsSync(_) => 9,
            Self::NeverRun => 10,
        }
    }

    /// Code court ASCII.
    pub fn code(&self) -> String {
        match self {
            Self::NoAgent => "sans-agent".to_owned(),
            Self::NoReference => "sans-reference".to_owned(),
            Self::NoInventory(None) => "sans-inventaire".to_owned(),
            Self::NoInventory(Some(source)) => format!("sans-inventaire:{source}"),
            Self::EmptyInventory => "inventaire-vide".to_owned(),
            Self::Stale => "perime".to_owned(),
            Self::Reconcile => "rapprochement".to_owned(),
            Self::SourceUndeclared(id) => format!("source-non-declaree:{id}"),
            Self::SourceRefused(id) => format!("source-refusee:{id}"),
            Self::SourceNotLoaded(id) => format!("source-non-chargee:{id}"),
            Self::VulnsSync(id) => format!("vulns-sync:{id}"),
            Self::NeverRun => "jamais-execute".to_owned(),
        }
    }

    /// Relit un code stocké ; `None` pour un code inconnu (binaire plus
    /// ancien que la base).
    pub fn parse(code: &str) -> Option<Self> {
        let (head, id) = match code.split_once(':') {
            Some((head, id)) => (head, Some(id.to_owned())),
            None => (code, None),
        };
        Some(match (head, id) {
            ("sans-agent", None) => Self::NoAgent,
            ("sans-reference", None) => Self::NoReference,
            ("sans-inventaire", id) => Self::NoInventory(id),
            ("inventaire-vide", None) => Self::EmptyInventory,
            ("perime", None) => Self::Stale,
            ("rapprochement", None) => Self::Reconcile,
            ("source-non-declaree", Some(id)) => Self::SourceUndeclared(id),
            ("source-refusee", Some(id)) => Self::SourceRefused(id),
            ("source-non-chargee", Some(id)) => Self::SourceNotLoaded(id),
            ("vulns-sync", Some(id)) => Self::VulnsSync(id),
            ("jamais-execute", None) => Self::NeverRun,
            _ => return None,
        })
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAgent => f.write_str("agent absent ou sans runtime php"),
            Self::NoReference => f.write_str("aucune référence d'empreintes"),
            Self::NoInventory(None) => f.write_str("aucun inventaire reçu"),
            Self::NoInventory(Some(source)) => write!(f, "aucun inventaire reçu ({source})"),
            Self::EmptyInventory => f.write_str("inventaire vide"),
            Self::Stale => f.write_str("données périmées"),
            Self::Reconcile => f.write_str("rapprochement des failles à jour requis"),
            Self::SourceUndeclared(id) => write!(f, "source {id} non déclarée"),
            Self::SourceRefused(id) => write!(f, "source {id} refusée"),
            Self::SourceNotLoaded(id) => write!(f, "source {id} non chargée"),
            Self::VulnsSync(id) => write!(f, "synchronisation de {id} en défaut"),
            Self::NeverRun => f.write_str("jamais exécuté"),
        }
    }
}

/// Constat ouvert, tel que la note le lit : un incident ouvert compte une
/// fois. `ack` et `snooze` n'y figurent pas, ce sont des états de
/// notification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenFinding {
    pub control: Control,
    pub severity: Severity,
}

/// État d'évaluation d'une catégorie, fourni par l'appelant.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Evaluation {
    pub evaluated: bool,
    pub reason: Option<Reason>,
}

impl Evaluation {
    pub fn ok() -> Self {
        Self {
            evaluated: true,
            reason: None,
        }
    }

    pub fn not(reason: Reason) -> Self {
        Self {
            evaluated: false,
            reason: Some(reason),
        }
    }
}

/// Entrée du calcul.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub findings: Vec<OpenFinding>,
    /// Indexé par [`Category::index`].
    pub evaluations: [Evaluation; 5],
    /// Groupes de failles dérogés, pour l'affichage seulement.
    pub waived_groups: u32,
}

impl Input {
    /// Toutes les catégories évaluées, aucun constat.
    pub fn healthy() -> Self {
        Self {
            findings: Vec::new(),
            evaluations: std::array::from_fn(|_| Evaluation::ok()),
            waived_groups: 0,
        }
    }
}

/// Plafond de points ou de lettre actif.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    Critical,
    Integrity,
    Warning,
    Coverage,
}

impl Cap {
    /// Ordre de liant : le plus bas d'abord, l'avertissement avant la
    /// couverture à égalité de lettre.
    pub const ORDER: [Self; 4] = [
        Self::Critical,
        Self::Integrity,
        Self::Warning,
        Self::Coverage,
    ];

    pub fn bit(self) -> u8 {
        match self {
            Self::Critical => 1,
            Self::Integrity => 2,
            Self::Warning => 4,
            Self::Coverage => 8,
        }
    }
}

/// Plafond liant d'un masque : le plus bas, l'avertissement avant la
/// couverture à égalité de lettre.
pub fn binding_cap(caps: u8) -> Option<Cap> {
    Cap::ORDER.into_iter().find(|cap| caps & cap.bit() != 0)
}

/// Libellé exact de la cause du plafond liant d'un masque.
pub fn cap_label(caps: u8, coverage: u8) -> Option<String> {
    Some(match binding_cap(caps)? {
        Cap::Critical => LABEL_CAP_CRITICAL.to_owned(),
        Cap::Integrity => LABEL_CAP_INTEGRITY.to_owned(),
        Cap::Warning => LABEL_CAP_WARNING.to_owned(),
        Cap::Coverage => format!("plafond : couverture {coverage}"),
    })
}

/// Note d'une catégorie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryScore {
    pub category: Category,
    /// 0 à 100 ; part de 100 et baisse selon les constats ouverts.
    pub note: u8,
    pub evaluated: bool,
    pub reason: Option<Reason>,
}

/// Rang « pire d'abord » : « vide » le plus bas, puis lettre, points,
/// couverture. Le plus petit est le pire état.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank {
    pub letter: u8,
    pub points: u8,
    pub coverage: u8,
}

/// Résultat du calcul.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SiteScore {
    /// `None` sous couverture 50.
    pub points: Option<u8>,
    pub letter: Option<Letter>,
    /// Somme des poids des catégories évaluées, 0 à 100.
    pub coverage: u8,
    pub categories: [CategoryScore; 5],
    /// Masque de [`Cap::bit`] des plafonds actifs.
    pub caps: u8,
    /// Effectifs de constats notés : critiques, avertissements, informations.
    pub counts: [u32; 3],
    pub waived_groups: u32,
    pub version: u16,
}

impl SiteScore {
    pub fn rank(&self) -> Rank {
        Rank {
            letter: letter_rank(self.letter),
            points: self.points.unwrap_or(0),
            coverage: self.coverage,
        }
    }

    pub fn has_cap(&self, cap: Cap) -> bool {
        self.caps & cap.bit() != 0
    }

    /// Cause du plafond liant, le plus bas ; `None` sans plafond actif.
    pub fn binding_cap(&self) -> Option<Cap> {
        binding_cap(self.caps)
    }

    /// Libellé exact de la cause du plafond liant.
    pub fn cap_label(&self) -> Option<String> {
        cap_label(self.caps, self.coverage)
    }

    pub fn category(&self, category: Category) -> &CategoryScore {
        &self.categories[category.index()]
    }
}

fn penalty(severity: Severity) -> u32 {
    match severity {
        Severity::Critical => PENALTY_CRITICAL,
        Severity::Warning => PENALTY_WARNING,
        Severity::Info => PENALTY_INFO,
    }
}

/// Calcule la note. Calculs en `u32`, conversion en `u8` à la fin.
pub fn compute(input: &Input) -> SiteScore {
    let mut penalties = [0u32; 5];
    let mut counts = [0u32; 3];
    let mut caps = 0u8;
    for finding in &input.findings {
        let Some(category) = category_of(finding.control) else {
            continue;
        };
        penalties[category.index()] += penalty(finding.severity);
        match finding.severity {
            Severity::Critical => {
                counts[0] += 1;
                caps |= Cap::Critical.bit();
            }
            Severity::Warning => {
                counts[1] += 1;
                caps |= Cap::Warning.bit();
            }
            Severity::Info => counts[2] += 1,
        }
        if finding.control == Control::Integrity {
            caps |= Cap::Integrity.bit();
        }
    }
    let mut coverage = 0u32;
    let mut weighted = 0u32;
    let categories: [CategoryScore; 5] = std::array::from_fn(|i| {
        let category = Category::ALL[i];
        let note = 100u32.saturating_sub(penalties[i].min(100));
        let evaluation = &input.evaluations[i];
        weighted += category.weight() * note;
        if evaluation.evaluated {
            coverage += category.weight();
        }
        CategoryScore {
            category,
            note: u8::try_from(note).unwrap_or(0),
            evaluated: evaluation.evaluated,
            reason: if evaluation.evaluated {
                None
            } else {
                evaluation.reason.clone()
            },
        }
    });
    let coverage = u8::try_from(coverage.min(100)).unwrap_or(100);
    if coverage < 100 {
        caps |= Cap::Coverage.bit();
    }
    let (points, letter) = if coverage < MIN_COVERAGE {
        (None, None)
    } else {
        let mut points = weighted / 100;
        if caps & Cap::Critical.bit() != 0 {
            points = points.min(CAP_POINTS_CRITICAL);
        }
        if caps & Cap::Integrity.bit() != 0 {
            points = points.min(CAP_POINTS_INTEGRITY);
        }
        if caps & Cap::Warning.bit() != 0 {
            points = points.min(CAP_POINTS_WARNING);
        }
        let mut letter = Letter::from_points(points);
        if coverage < 100 && letter == Letter::A {
            letter = Letter::B;
        }
        (
            Some(u8::try_from(points.min(100)).unwrap_or(100)),
            Some(letter),
        )
    };
    SiteScore {
        points,
        letter,
        coverage,
        categories,
        caps,
        counts,
        waived_groups: input.waived_groups,
        version: FORMULA_VERSION,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_sum_to_one_hundred() {
        let sum: u32 = Category::ALL.iter().map(|c| c.weight()).sum();
        assert_eq!(sum, 100);
    }

    #[test]
    fn reason_codes_round_trip() {
        for reason in [
            Reason::NoAgent,
            Reason::NoReference,
            Reason::NoInventory(None),
            Reason::NoInventory(Some("ci".to_owned())),
            Reason::EmptyInventory,
            Reason::Stale,
            Reason::Reconcile,
            Reason::SourceUndeclared("wordfence".to_owned()),
            Reason::SourceRefused("wordfence".to_owned()),
            Reason::SourceNotLoaded("osv-npm".to_owned()),
            Reason::VulnsSync("kev".to_owned()),
            Reason::NeverRun,
        ] {
            assert!(reason.code().is_ascii());
            assert_eq!(Reason::parse(&reason.code()), Some(reason));
        }
        assert_eq!(Reason::parse("inconnu"), None);
    }
}

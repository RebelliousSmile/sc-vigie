//! Stockage de la note (#66) : ligne courante, historique, tendance et
//! purge. Seul `tick` écrit ; `status` et l'API lisent. Toutes les fonctions
//! sont gardées par [`SCHEMA_SCORE`] : sur une base plus ancienne (lecteur
//! pendant un déploiement), rien n'est lu ni écrit.

use std::collections::HashMap;

use anyhow::Result;
use rusqlite::{OptionalExtension, Row, Transaction, TransactionBehavior, params};

use super::{Category, FORMULA_VERSION, Letter, Rank, SiteScore, letter_rank};
use crate::inventory::Source;
use crate::store::{InventoryHead, SCHEMA_SCORE, Store};

/// Une ligne courante au plus de 10 minutes sans changement de valeur.
pub const REWRITE_AFTER: i64 = 600;
/// Au plus un point `letter` par heure.
pub const LETTER_POINT_EVERY: i64 = 3600;
/// Conservation de l'historique : 400 jours.
pub const RETENTION: i64 = 400 * 86_400;
/// Tendance : écart avec le point `day` de J − 30.
pub const TREND_DAYS: i64 = 30;

/// Note relue en base, sans aucune donnée libre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredScore {
    pub site: String,
    /// Instant du calcul.
    pub at: i64,
    pub points: Option<u8>,
    pub letter: Option<Letter>,
    pub coverage: u8,
    pub version: u16,
    /// Indexés par [`Category::index`].
    pub notes: [u8; 5],
    pub evaluated: [bool; 5],
    pub reasons: [Option<String>; 5],
    pub caps: u8,
    /// Critiques, avertissements, informations.
    pub counts: [u32; 3],
    pub waived_groups: u32,
}

impl StoredScore {
    pub fn from_score(site: &str, at: i64, score: &SiteScore) -> Self {
        Self {
            site: site.to_owned(),
            at,
            points: score.points,
            letter: score.letter,
            coverage: score.coverage,
            version: score.version,
            notes: std::array::from_fn(|i| score.categories[i].note),
            evaluated: std::array::from_fn(|i| score.categories[i].evaluated),
            reasons: std::array::from_fn(|i| score.categories[i].reason.as_ref().map(|r| r.code())),
            caps: score.caps,
            counts: score.counts,
            waived_groups: score.waived_groups,
        }
    }

    /// Mêmes valeurs, instant du calcul mis à part.
    pub fn same_measures(&self, other: &Self) -> bool {
        Self {
            at: other.at,
            ..self.clone()
        } == *other
    }

    pub fn rank(&self) -> Rank {
        Rank {
            letter: letter_rank(self.letter),
            points: self.points.unwrap_or(0),
            coverage: self.coverage,
        }
    }

    pub fn cap_label(&self) -> Option<String> {
        super::cap_label(self.caps, self.coverage)
    }

    /// Raison de non-évaluation d'une catégorie, rendue en texte.
    pub fn reason_of(&self, category: Category) -> Option<super::Reason> {
        self.reasons[category.index()]
            .as_deref()
            .and_then(super::Reason::parse)
    }
}

const CURRENT_COLUMNS: &str = "site, at, points, letter, coverage, version,
    transport_note, transport_evaluated, transport_reason,
    headers_note, headers_evaluated, headers_reason,
    exposure_note, exposure_evaluated, exposure_reason,
    components_note, components_evaluated, components_reason,
    integrity_note, integrity_evaluated, integrity_reason,
    caps, n_critical, n_warning, n_info, waived_groups";

fn current_row(row: &Row<'_>) -> rusqlite::Result<StoredScore> {
    let points: Option<i64> = row.get(2)?;
    let letter: Option<String> = row.get(3)?;
    let mut notes = [0u8; 5];
    let mut evaluated = [false; 5];
    let mut reasons: [Option<String>; 5] = Default::default();
    for i in 0..5 {
        let base = 6 + i * 3;
        notes[i] = u8::try_from(row.get::<_, i64>(base)?).unwrap_or(0);
        evaluated[i] = row.get::<_, i64>(base + 1)? != 0;
        reasons[i] = row.get(base + 2)?;
    }
    let count = |i: usize| -> rusqlite::Result<u32> {
        Ok(u32::try_from(row.get::<_, i64>(i)?).unwrap_or(0))
    };
    Ok(StoredScore {
        site: row.get(0)?,
        at: row.get(1)?,
        points: points.and_then(|p| u8::try_from(p).ok()),
        letter: letter.as_deref().and_then(Letter::parse),
        coverage: u8::try_from(row.get::<_, i64>(4)?).unwrap_or(0),
        version: u16::try_from(row.get::<_, i64>(5)?).unwrap_or(FORMULA_VERSION),
        notes,
        evaluated,
        reasons,
        caps: u8::try_from(row.get::<_, i64>(21)?).unwrap_or(0),
        counts: [count(22)?, count(23)?, count(24)?],
        waived_groups: count(25)?,
    })
}

fn write_current(tx: &Transaction<'_>, s: &StoredScore) -> rusqlite::Result<()> {
    tx.execute(
        &format!(
            "INSERT OR REPLACE INTO score_current ({CURRENT_COLUMNS})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
                     ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26)"
        ),
        params![
            s.site,
            s.at,
            s.points,
            s.letter.map(Letter::as_str),
            s.coverage,
            s.version,
            s.notes[0],
            s.evaluated[0],
            s.reasons[0],
            s.notes[1],
            s.evaluated[1],
            s.reasons[1],
            s.notes[2],
            s.evaluated[2],
            s.reasons[2],
            s.notes[3],
            s.evaluated[3],
            s.reasons[3],
            s.notes[4],
            s.evaluated[4],
            s.reasons[4],
            s.caps,
            s.counts[0],
            s.counts[1],
            s.counts[2],
            s.waived_groups,
        ],
    )?;
    Ok(())
}

fn insert_history(
    tx: &Transaction<'_>,
    s: &StoredScore,
    day: &str,
    kind: &str,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO score_history
           (site, at, day, kind, points, letter, coverage, version, caps,
            transport_note, headers_note, exposure_note, components_note, integrity_note)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            s.site,
            s.at,
            day,
            kind,
            s.points,
            s.letter.map(Letter::as_str),
            s.coverage,
            s.version,
            s.caps,
            s.notes[0],
            s.notes[1],
            s.notes[2],
            s.notes[3],
            s.notes[4],
        ],
    )?;
    Ok(())
}

/// Jour UTC `AAAA-MM-JJ` d'un instant.
pub fn day_of(secs: i64) -> String {
    crate::iso_utc(secs).chars().take(10).collect()
}

/// Ce qu'un calcul a écrit : pour les tests et le journal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Written {
    pub current: bool,
    pub day: bool,
    pub letter: bool,
}

impl Store {
    fn has_score(&self) -> Result<bool> {
        Ok(self.schema_version()? >= SCHEMA_SCORE)
    }

    /// Écrit la note d'un site dans une seule transaction `Immediate` : la
    /// ligne courante (seulement si une valeur a changé ou si elle a plus de
    /// 10 minutes), le point `day` du jour UTC (le pire état du jour, jamais
    /// écrit sans points) et le point `letter` (lettre, vide comprise,
    /// différente de celle du dernier point `letter`, au plus un par heure).
    /// Les points sont évalués à chaque calcul, indépendamment de la
    /// réécriture de la ligne courante.
    pub fn record_score(&mut self, site: &str, now: i64, score: &SiteScore) -> Result<Written> {
        if !self.has_score()? {
            return Ok(Written::default());
        }
        let stored = StoredScore::from_score(site, now, score);
        let day = day_of(now);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut written = Written::default();
        let current: Option<StoredScore> = tx
            .query_row(
                &format!("SELECT {CURRENT_COLUMNS} FROM score_current WHERE site = ?1"),
                [site],
                current_row,
            )
            .optional()?;
        if current
            .as_ref()
            .is_none_or(|c| !c.same_measures(&stored) || now - c.at >= REWRITE_AFTER)
        {
            write_current(&tx, &stored)?;
            written.current = true;
        }
        if stored.points.is_some() {
            let existing: Option<(Option<i64>, Option<String>, i64, i64)> = tx
                .query_row(
                    "SELECT points, letter, coverage, version FROM score_history
                     WHERE site = ?1 AND day = ?2 AND kind = 'day'",
                    params![site, day],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;
            let replace = match existing {
                None => true,
                Some((points, letter, coverage, version)) => {
                    let old = Rank {
                        letter: letter_rank(letter.as_deref().and_then(Letter::parse)),
                        points: points.and_then(|p| u8::try_from(p).ok()).unwrap_or(0),
                        coverage: u8::try_from(coverage).unwrap_or(0),
                    };
                    // Une autre version de formule remplace l'ancienne ; sinon
                    // le pire état est gardé.
                    i64::from(stored.version) != version || stored.rank() < old
                }
            };
            if replace {
                tx.execute(
                    "DELETE FROM score_history WHERE site = ?1 AND day = ?2 AND kind = 'day'",
                    params![site, day],
                )?;
                insert_history(&tx, &stored, &day, "day")?;
                written.day = true;
            }
        }
        let last: Option<(Option<String>, i64)> = tx
            .query_row(
                "SELECT letter, at FROM score_history WHERE site = ?1 AND kind = 'letter'
                 ORDER BY at DESC LIMIT 1",
                [site],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let write_letter = match last {
            // Le premier calcul non vide écrit un point ; un tout premier
            // calcul vide n'en écrit pas.
            None => stored.letter.is_some(),
            Some((letter, at)) => {
                letter.as_deref().and_then(Letter::parse) != stored.letter
                    && now - at >= LETTER_POINT_EVERY
            }
        };
        if write_letter {
            insert_history(&tx, &stored, &day, "letter")?;
            written.letter = true;
        }
        tx.commit()?;
        Ok(written)
    }

    /// Ligne courante d'un site ; `None` sans ligne ou avant [`SCHEMA_SCORE`].
    pub fn score_current(&self, site: &str) -> Result<Option<StoredScore>> {
        if !self.has_score()? {
            return Ok(None);
        }
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {CURRENT_COLUMNS} FROM score_current WHERE site = ?1"),
                [site],
                current_row,
            )
            .optional()?)
    }

    /// Lignes courantes de tous les sites, la plus ancienne d'abord : un
    /// site sans ligne n'y figure pas (l'appelant le met en tête).
    pub fn score_all(&self) -> Result<Vec<StoredScore>> {
        if !self.has_score()? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {CURRENT_COLUMNS} FROM score_current ORDER BY at, site"
        ))?;
        let rows = stmt.query_map([], current_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Tendance : points courants moins ceux du point `day` de J − 30, de
    /// même version de formule ; `None` si ce point manque, si la version
    /// diffère ou sans points courants.
    pub fn score_trend(
        &self,
        site: &str,
        version: u16,
        now: i64,
        points: Option<u8>,
    ) -> Result<Option<i32>> {
        let Some(points) = points else {
            return Ok(None);
        };
        if !self.has_score()? {
            return Ok(None);
        }
        let day = day_of(now - TREND_DAYS * 86_400);
        let reference: Option<Option<i64>> = self
            .conn
            .query_row(
                "SELECT points FROM score_history
                 WHERE site = ?1 AND day = ?2 AND kind = 'day' AND version = ?3",
                params![site, day, version],
                |row| row.get(0),
            )
            .optional()?;
        Ok(reference
            .flatten()
            .map(|before| i32::from(points) - i32::try_from(before).unwrap_or(0)))
    }

    /// Points de l'historique d'un site, du plus récent au plus ancien :
    /// `(jour, genre, points, lettre)`.
    pub fn score_history(&self, site: &str) -> Result<Vec<HistoryPoint>> {
        if !self.has_score()? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT day, kind, points, letter FROM score_history WHERE site = ?1
             ORDER BY at DESC, kind",
        )?;
        let rows = stmt.query_map([site], |row| {
            let points: Option<i64> = row.get(2)?;
            let letter: Option<String> = row.get(3)?;
            Ok(HistoryPoint {
                day: row.get(0)?,
                kind: row.get(1)?,
                points: points.and_then(|p| u8::try_from(p).ok()),
                letter: letter.as_deref().and_then(Letter::parse),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Conservation de 400 jours ; le dernier point `letter` de chaque site
    /// est gardé (sinon un site à lettre stable verrait un point initial
    /// parasite). Rend le nombre de points supprimés.
    pub fn purge_score_history(&mut self, now: i64) -> Result<usize> {
        if !self.has_score()? {
            return Ok(0);
        }
        let limit = now.saturating_sub(RETENTION);
        Ok(self.conn.execute(
            "DELETE FROM score_history
             WHERE at < ?1
               AND NOT (kind = 'letter' AND at = (
                   SELECT max(h.at) FROM score_history h
                   WHERE h.site = score_history.site AND h.kind = 'letter'))",
            [limit],
        )?)
    }

    /// Supprime la ligne courante des sites absents de la configuration ;
    /// leur historique part par l'âge.
    pub fn forget_scores_except(&mut self, sites: &[&str]) -> Result<usize> {
        if !self.has_score()? {
            return Ok(0);
        }
        let mut removed = 0;
        for current in self.score_all()? {
            if !sites.contains(&current.site.as_str()) {
                removed += self
                    .conn
                    .execute("DELETE FROM score_current WHERE site = ?1", [&current.site])?;
            }
        }
        Ok(removed)
    }

    /// Dernier passage concluant de chaque contrôle, par (site, contrôle) :
    /// `check_results()` ne lit pas `last_ok`, pour que les routes de lecture
    /// restent valides sur une base non migrée.
    pub fn last_ok_by_check(&self) -> Result<HashMap<(String, String), i64>> {
        if !self.has_score()? {
            return Ok(HashMap::new());
        }
        let mut stmt = self.conn.prepare(
            "SELECT site, check_name, last_ok FROM check_runs WHERE last_ok IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                (row.get::<_, String>(0)?, row.get::<_, String>(1)?),
                row.get(2)?,
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Dernier inventaire d'une source, avec son nombre de composants et les
    /// écosystèmes qu'il contient.
    pub fn inventory_summary(
        &self,
        site: &str,
        source: Source,
    ) -> Result<Option<InventorySummary>> {
        let Some(head) = self.last_inventory(site, source)? else {
            return Ok(None);
        };
        let components: i64 = self.conn.query_row(
            "SELECT components FROM site_inventory WHERE id = ?1",
            [head.id],
            |row| row.get(0),
        )?;
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT ecosystem FROM site_inventory_components WHERE inventory = ?1
             ORDER BY ecosystem",
        )?;
        let ecosystems = stmt
            .query_map([head.id], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Some(InventorySummary {
            head,
            components,
            ecosystems,
        }))
    }
}

/// Point de l'historique d'un site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPoint {
    /// Jour UTC `AAAA-MM-JJ`.
    pub day: String,
    /// `day` (pire état du jour) ou `letter` (changement de lettre).
    pub kind: String,
    pub points: Option<u8>,
    pub letter: Option<Letter>,
}

/// Dernier inventaire d'une source, résumé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventorySummary {
    pub head: InventoryHead,
    pub components: i64,
    pub ecosystems: Vec<String>,
}

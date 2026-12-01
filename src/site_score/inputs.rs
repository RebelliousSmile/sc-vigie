//! Assemblage de l'entrée de la note depuis la base (#66) : constats
//! ouverts, état « évalué » de chaque catégorie et groupes dérogés. Tout ce
//! qui est lu l'est par des fonctions déjà gardées par version de schéma ; le
//! calcul lui-même (`super::compute`) reste pur.

use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::Result;

use super::{Category, Evaluation, Input, OpenFinding, Reason};
use crate::capability::{self, Control, WATCHER_SITE};
use crate::checks::CheckKind;
use crate::config::{Config, Runtime, Site, SiteKind};
use crate::finding::Severity;
use crate::inventory::{Source, stale_after};
use crate::store::{Agent, Incident, Store};
use crate::vulns::matching::{epoch, report, store as matching_store, waiver_store};
use crate::vulns::store as vulns_store;
use crate::vulns::sync::{NotReady, SyncContext, registry};

/// Une catégorie évaluée garde un contrôle réussi depuis au moins un jour.
const FRESH: i64 = 86_400;

/// Sources de failles qui servent un site, dans l'ordre de `registry::KNOWN` :
/// celle de son CMS (attendue pour tout site WordPress ou PrestaShop, même
/// sans composant de ce CMS) et les sources OSV des écosystèmes présents dans
/// ses inventaires. `kev` et `epss` ne sont pas attendues chargées : seul un
/// constat `vulns-sync` ouvert les concerne (voir [`SYNC_WATCHED_ONLY`]).
pub fn sources_for(kind: SiteKind, ecosystems: &[String]) -> Vec<&'static str> {
    let mut wanted: Vec<&'static str> = Vec::new();
    match kind {
        SiteKind::Wordpress => wanted.push("wordfence"),
        SiteKind::Prestashop => wanted.push("friends-of-presta"),
        SiteKind::Generic => {}
    }
    for (ecosystem, source) in [
        ("composer", "osv-packagist"),
        ("npm", "osv-npm"),
        ("cargo", "osv-crates-io"),
    ] {
        if ecosystems.iter().any(|e| e == ecosystem) {
            wanted.push(source);
        }
    }
    registry::KNOWN
        .iter()
        .copied()
        .filter(|id| wanted.contains(id))
        .collect()
}

/// Tables d'enrichissement : jamais exigées chargées, mais un constat
/// `vulns-sync` ouvert pour l'une d'elles rend les composants non évalués.
pub const SYNC_WATCHED_ONLY: &[&str] = registry::ENRICHMENT;

/// État des sources de failles, lu une fois par passage de `tick`.
pub struct Shared {
    /// `registry::declared(config)`.
    pub declared: Vec<&'static str>,
    /// Sources de failles déclarées, sans KEV ni EPSS (époque du rapprochement).
    pub declared_vulns: Vec<&'static str>,
    /// Sources déclarées dont `ready` est en erreur (par exemple Wordfence
    /// avant la relecture de ses conditions) ; `ready` ne fait aucune
    /// écriture ni requête réseau.
    pub refused: HashSet<&'static str>,
    /// Génération active de chaque source connue en base.
    pub generation: HashMap<String, i64>,
    /// Clés des constats `vulns-sync` ouverts du pseudo-site du veilleur.
    pub sync_open: HashSet<String>,
    /// Époque du rapprochement attendue.
    pub epoch: Option<String>,
}

impl Shared {
    pub fn read(store: &Store, config: &Config, open: &[Incident], now: i64) -> Self {
        let declared = registry::declared(config);
        let declared_vulns = epoch::declared_vulns(config);
        let ctx = SyncContext { now, state: None };
        let refused = declared
            .iter()
            .copied()
            .filter(|id| {
                registry::build_with(config, id)
                    .is_some_and(|source| matches!(source.ready(&ctx), Err(NotReady(_))))
            })
            .collect();
        let generation = match vulns_store::available(store) {
            Ok(true) => vulns_store::sources(store)
                .map(|rows| {
                    rows.into_iter()
                        .map(|row| (row.id, row.active_generation))
                        .collect()
                })
                .unwrap_or_else(|err| {
                    log::error!("note de surveillance : sources de failles illisibles : {err:#}");
                    HashMap::new()
                }),
            _ => HashMap::new(),
        };
        let sync_open = open
            .iter()
            .filter(|i| i.site == WATCHER_SITE && i.check_name == capability::VULNS_SYNC)
            .filter_map(|i| i.finding_key().map(str::to_owned))
            .collect();
        let epoch = epoch::match_epoch(&store.conn, &declared_vulns).ok();
        Self {
            declared,
            declared_vulns,
            refused,
            generation,
            sync_open,
            epoch,
        }
    }
}

/// Contexte de lecture d'un passage.
pub struct Reader<'a> {
    pub store: &'a Store,
    pub shared: &'a Shared,
    pub agents: &'a [Agent],
    pub baselines: &'a [String],
    pub open: &'a [Incident],
    pub last_ok: &'a HashMap<(String, String), i64>,
    pub now: i64,
}

/// Contrôles de chaque catégorie, dans l'ordre de `Control::ALL`.
fn controls_of(category: Category) -> Vec<Control> {
    Control::ALL
        .into_iter()
        .filter(|control| super::category_of(*control) == Some(category))
        .collect()
}

fn pick(reasons: Vec<Reason>) -> Option<Reason> {
    // Rang le plus petit ; à égalité, le premier (le tri est stable).
    reasons.into_iter().min_by_key(Reason::precedence)
}

impl Reader<'_> {
    /// Entrée de la note d'un site.
    pub fn assemble(&self, site: &Site) -> Result<Input> {
        let ctx = capability::Ctx {
            agent: self.agents.iter().any(|a| a.site == site.id),
            baseline: self.baselines.contains(&site.id),
        };
        let mut findings: Vec<OpenFinding> = self
            .open
            .iter()
            .filter(|i| i.site == site.id)
            .filter_map(|i| {
                let control = Control::from_name(&i.check_name)?;
                super::category_of(control)?;
                Some(OpenFinding {
                    control,
                    severity: i.severity,
                })
            })
            .collect();
        let components = self.components(site)?;
        // Un rapprochement en échec n'est pas un incident : il devient un
        // constat de composants en avertissement tant qu'il dure.
        if components.match_errors {
            findings.push(OpenFinding {
                control: Control::Vulns,
                severity: Severity::Warning,
            });
        }
        let agent = self.agents.iter().find(|a| a.site == site.id);
        let evaluations = std::array::from_fn(|i| {
            let category = Category::ALL[i];
            self.evaluate(site, &ctx, agent, category, &components)
        });
        let waived_groups = self.waived_groups(site).unwrap_or_else(|err| {
            log::error!("{} : groupes dérogés illisibles : {err:#}", site.id);
            0
        });
        Ok(Input {
            findings,
            evaluations,
            waived_groups,
        })
    }

    fn evaluate(
        &self,
        site: &Site,
        ctx: &capability::Ctx,
        agent: Option<&Agent>,
        category: Category,
        components: &Components,
    ) -> Evaluation {
        let php = site.effective_runtime() == Some(Runtime::Php);
        if category == Category::Integrity && !Control::Integrity.watched(site, ctx) {
            // Sans référence d'empreintes, l'intégrité ne compare rien.
            return Evaluation::not(if ctx.agent && php {
                Reason::NoReference
            } else {
                Reason::NoAgent
            });
        }
        let watched: Vec<Control> = controls_of(category)
            .into_iter()
            .filter(|control| control.watched(site, ctx))
            .collect();
        if watched.is_empty() {
            return Evaluation::not(match category {
                Category::Components => Reason::NoInventory(None),
                _ => Reason::NoAgent,
            });
        }
        let reasons: Vec<Reason> = watched
            .iter()
            .filter_map(|control| match control {
                Control::Check(kind) => self.external_reason(site, *kind),
                Control::Agent(_) | Control::Integrity => Self::agent_reason(site, agent, self.now),
                Control::Vulns => components.reason.clone(),
                _ => None,
            })
            .collect();
        match pick(reasons) {
            None => Evaluation::ok(),
            Some(reason) => Evaluation::not(reason),
        }
    }

    /// Dernier succès d'un contrôle externe (`check_runs.last_ok`), jamais
    /// son dernier passage : une erreur transitoire ne fait pas perdre
    /// l'évaluation.
    fn external_reason(&self, site: &Site, kind: CheckKind) -> Option<Reason> {
        match self.last_ok.get(&(site.id.clone(), kind.name().to_owned())) {
            None => Some(Reason::NeverRun),
            Some(ok) => {
                let window = FRESH.max(2 * i64::try_from(kind.interval(site)).unwrap_or(FRESH));
                (self.now - ok > window).then_some(Reason::Stale)
            }
        }
    }

    /// Dernier rapport accepté de l'agent : une seule source pour toutes les
    /// familles, que `check_runs` n'écrit pas pour un site sain.
    fn agent_reason(site: &Site, agent: Option<&Agent>, now: i64) -> Option<Reason> {
        match agent.and_then(|a| a.last_valid_at) {
            None => Some(Reason::NeverRun),
            Some(at) => {
                let window = FRESH.max(i64::try_from(site.agent_silence).unwrap_or(FRESH));
                (now - at > window).then_some(Reason::Stale)
            }
        }
    }

    fn components(&self, site: &Site) -> Result<Components> {
        let sources = capability::inventory_sources(site);
        if sources.is_empty() {
            return Ok(Components::default());
        }
        let shared = self.shared;
        let states = matching_store::site_states(&self.store.conn, &site.id)?;
        let match_errors = states.iter().any(|s| s.error_count > 0);
        let multi = sources.len() > 1;
        let mut reasons: Vec<Reason> = Vec::new();
        let mut ecosystems: BTreeSet<String> = BTreeSet::new();
        let mut received = false;
        let mut any_components = false;
        for declared in sources {
            let source: Source = declared.into();
            let Some(summary) = self.store.inventory_summary(&site.id, source)? else {
                reasons.push(Reason::NoInventory(
                    multi.then(|| source.as_str().to_owned()),
                ));
                continue;
            };
            received = true;
            if summary.components > 0 {
                any_components = true;
                ecosystems.extend(summary.ecosystems.iter().cloned());
            }
            let stale = i64::try_from(stale_after(source).as_secs()).unwrap_or(i64::MAX);
            if self.now - summary.head.seen_at > stale {
                reasons.push(Reason::Stale);
            }
            let reconciled = states.iter().any(|state| {
                state.source == Some(source)
                    && state.inventory_id == Some(summary.head.id)
                    && state.active_run.is_some()
                    && state.match_epoch.is_some()
                    && state.match_epoch == shared.epoch
                    && state.error_count == 0
            });
            if !reconciled {
                reasons.push(Reason::Reconcile);
            }
        }
        if received && !any_components {
            reasons.push(Reason::EmptyInventory);
        }
        let ecosystems: Vec<String> = ecosystems.into_iter().collect();
        let expected = if any_components {
            sources_for(site.kind, &ecosystems)
        } else {
            Vec::new()
        };
        for id in &expected {
            if !shared.declared.contains(id) {
                reasons.push(Reason::SourceUndeclared((*id).to_owned()));
            } else if shared.refused.contains(id) {
                reasons.push(Reason::SourceRefused((*id).to_owned()));
            } else if shared.generation.get(*id).copied().unwrap_or(0) <= 0 {
                reasons.push(Reason::SourceNotLoaded((*id).to_owned()));
            }
        }
        for id in expected.iter().chain(SYNC_WATCHED_ONLY.iter()) {
            if shared.sync_open.contains(*id) {
                reasons.push(Reason::VulnsSync((*id).to_owned()));
            }
        }
        Ok(Components {
            reason: pick(reasons),
            match_errors,
        })
    }

    /// Groupes dérogés du site, lus seulement si un incident `vulns` est
    /// ouvert (un groupe dérogé garde un incident en information).
    fn waived_groups(&self, site: &Site) -> Result<u32> {
        let has_open = self
            .open
            .iter()
            .any(|i| i.site == site.id && i.check_name == crate::vulns::matching::finding::CHECK);
        if !has_open {
            return Ok(0);
        }
        let results = report::site_results(self.store, &site.id)?;
        let rows = waiver_store::rows(self.store, &site.id)?;
        Ok(u32::try_from(report::waived_groups(&results, &rows, self.now)).unwrap_or(0))
    }
}

/// Lecture des composants d'un site : sa raison de non-évaluation, et un
/// rapprochement en échec.
#[derive(Debug, Default)]
struct Components {
    reason: Option<Reason>,
    match_errors: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_source_is_classified() {
        let mut classified: BTreeSet<&str> = BTreeSet::new();
        for kind in [SiteKind::Generic, SiteKind::Wordpress, SiteKind::Prestashop] {
            let all = ["composer", "npm", "cargo"].map(str::to_owned);
            classified.extend(sources_for(kind, &all));
        }
        classified.extend(SYNC_WATCHED_ONLY.iter().copied());
        for id in registry::KNOWN {
            assert!(classified.contains(id), "source non classée : {id}");
        }
    }

    #[test]
    fn cms_source_is_expected_even_without_cms_components() {
        assert_eq!(sources_for(SiteKind::Wordpress, &[]), ["wordfence"]);
        assert_eq!(
            sources_for(SiteKind::Prestashop, &[]),
            ["friends-of-presta"]
        );
        assert!(sources_for(SiteKind::Generic, &[]).is_empty());
        assert_eq!(
            sources_for(
                SiteKind::Generic,
                &["npm".to_owned(), "composer".to_owned()]
            ),
            ["osv-packagist", "osv-npm"]
        );
    }
}

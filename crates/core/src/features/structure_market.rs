//! Prices at a player structure's market (an alliance's staging keepstar, say), for pricing doctrine ships where
//! they're bought. ESI only shows a structure's market to a character that can dock there and has
//! [`STRUCTURE_MARKET_SCOPE`], so the read goes through the first character that can; which one worked is
//! remembered for the session.

pub use crate::market::STRUCTURE_MARKET_SCOPE;
use crate::esi::EsiError;
use crate::Core;
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Characters tried per read at most: access is almost always by corporation or alliance, so one per corporation,
/// and a structure nobody can see shouldn't mean a hundred requests.
const MAX_TRIES: usize = 8;

/// Structure → the character whose read worked.
static READER: LazyLock<Mutex<HashMap<i64, i64>>> = LazyLock::new(Mutex::default);

/// Why a structure's prices couldn't be read.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// No logged-in character has [`STRUCTURE_MARKET_SCOPE`].
    NoScope,
    /// Every character that tried was refused (no docking or market access).
    NoAccess,
    /// ESI or the network failed.
    Failed(String),
}

/// Lowest sell order per type at `structure` (`None` where nobody sells).
pub async fn lowest_sell(core: &Core, structure: i64, type_ids: &[i64], force: bool) -> Result<HashMap<i64, Option<f64>>, Problem> {
    let corp_of: HashMap<i64, i64> = core.characters().iter().filter_map(|c| Some((c.id, c.info.as_ref()?.corporation_id))).collect();
    let mut candidates: Vec<i64> = Vec::new();
    if let Some(id) = READER.lock().get(&structure) {
        candidates.push(*id);
    }
    let mut corps: HashSet<i64> = HashSet::new();
    let mut with_scope = 0;
    for a in core.auth.all() {
        if a.needs_reauth() || !a.has_scope(STRUCTURE_MARKET_SCOPE) {
            continue;
        }
        with_scope += 1;
        if candidates.contains(&a.id) {
            continue;
        }
        if let Some(corp) = corp_of.get(&a.id) {
            if !corps.insert(*corp) {
                continue;
            }
        }
        candidates.push(a.id);
    }
    if with_scope == 0 {
        return Err(Problem::NoScope);
    }
    for id in candidates.into_iter().take(MAX_TRIES) {
        let auth = match core.auth.auth(&core.esi.http, id, 120).await {
            Ok(a) => a,
            Err(e) => {
                tracing::debug!("structure market {structure}: no token for {id}: {e}");
                continue;
            }
        };
        match core.market.structure_sell(&core.esi, &auth, structure, type_ids, force).await {
            Ok(prices) => {
                READER.lock().insert(structure, id);
                return Ok(prices);
            }
            // refused: this character can't see that market, another one may
            Err(EsiError::Http { status: 401 | 403 | 404, message }) => {
                tracing::debug!("structure market {structure} refused {id}: {message}");
                READER.lock().remove(&structure);
            }
            Err(EsiError::ScopeMissing(_)) => {}
            Err(e) => return Err(Problem::Failed(e.to_string())),
        }
    }
    Err(Problem::NoAccess)
}

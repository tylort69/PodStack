//! Prices at a player structure's market (an alliance's staging keepstar, say), for pricing doctrine ships where
//! they're bought. ESI only shows a structure's market to a character that can dock there and has
//! [`STRUCTURE_MARKET_SCOPE`], and gives the whole market in pages. ESI rate-limits each character separately, so
//! the pages are spread over every character that can see that market, one page each in turn, instead of one
//! character reading them all. Which characters can and can't is learned as they're tried and remembered for the
//! session, and each read starts with the character after the one the last read started with.

pub use crate::market::STRUCTURE_MARKET_SCOPE;
use crate::esi::EsiError;
use crate::market::StructureOrder;
use crate::Core;
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::LazyLock;

/// Characters a read may find refused before it gives up on untried ones: access is almost always by corporation
/// or alliance, and refusals count against ESI's error limit, so a structure nobody can see shouldn't cost a
/// request per character.
const MAX_REFUSALS: usize = 8;

/// Pages asked for at once (each by a different character).
const CONCURRENCY: usize = 4;

/// What's known about who can read one structure's market.
#[derive(Default)]
struct Access {
    /// Characters whose reads worked, in the order they were found.
    readers: Vec<i64>,
    /// Characters ESI refused.
    refused: HashSet<i64>,
    /// Where the next read starts among the readers, so reads take turns too.
    next: usize,
}

/// Structure → who can read it, for this session.
static ACCESS: LazyLock<Mutex<HashMap<i64, Access>>> = LazyLock::new(Mutex::default);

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
    if let Some(prices) = core.market.structure_cached(structure, type_ids, force) {
        return Ok(prices);
    }
    let able: Vec<i64> =
        core.auth.all().iter().filter(|a| !a.needs_reauth() && a.has_scope(STRUCTURE_MARKET_SCOPE)).map(|a| a.id).collect();
    if able.is_empty() {
        return Err(Problem::NoScope);
    }
    let corp_of: HashMap<i64, i64> = core.characters().iter().filter_map(|c| Some((c.id, c.info.as_ref()?.corporation_id))).collect();
    let mut turn = Turns::new(structure, &able, &corp_of);

    // The first page says how many there are.
    let mut first = None;
    while first.is_none() {
        let id = turn.next().ok_or(Problem::NoAccess)?;
        match read_page(core, id, structure, 1).await {
            Ok(page) => {
                turn.worked(id);
                first = Some(page);
            }
            Err(e) => turn.failed(id, e)?,
        }
    }
    let (mut orders, pages) = first.unwrap_or_default();

    let mut queue: VecDeque<u32> = (2..=pages).collect();
    while !queue.is_empty() {
        let mut round = Vec::new();
        while round.len() < CONCURRENCY {
            let Some(page) = queue.pop_front() else { break };
            let Some(id) = turn.next() else {
                queue.push_front(page);
                break;
            };
            round.push((page, id));
        }
        if round.is_empty() {
            return Err(Problem::NoAccess);
        }
        let reads = round.iter().map(|&(page, id)| async move { (page, id, read_page(core, id, structure, page).await) });
        for (page, id, result) in futures::future::join_all(reads).await {
            match result {
                Ok((more, _)) => {
                    turn.worked(id);
                    orders.extend(more);
                }
                Err(e) => {
                    turn.failed(id, e)?;
                    queue.push_back(page);
                }
            }
        }
    }
    tracing::debug!("structure market {structure}: {pages} pages over {} characters", turn.used.len());
    turn.finish();
    Ok(core.market.structure_store(structure, type_ids, &orders))
}

async fn read_page(core: &Core, id: i64, structure: i64, page: u32) -> Result<(Vec<StructureOrder>, u32), EsiError> {
    // a login that can't be refreshed just sits this read out
    let auth = core.auth.auth(&core.esi.http, id, 120).await.map_err(|e| {
        tracing::debug!("structure market {structure}: no token for {id}: {e}");
        EsiError::NotAuthorized
    })?;
    core.esi.get(format!("markets/structures/{structure}/")).auth(&auth).scope(STRUCTURE_MARKET_SCOPE).page(page).json_paged().await
}

/// Whose turn it is to read a page, for one read of one structure.
struct Turns {
    structure: i64,
    /// Characters known to work first (starting where the last read left off), then untried ones, those whose
    /// corporation can see the market before those whose corporation can't.
    order: Vec<i64>,
    readers: HashSet<i64>,
    /// Left out of this read: refused, or no usable login.
    out: HashSet<i64>,
    used: HashSet<i64>,
    refusals: usize,
    cursor: usize,
}

impl Turns {
    fn new(structure: i64, able: &[i64], corp_of: &HashMap<i64, i64>) -> Turns {
        let access = ACCESS.lock();
        let empty = Access::default();
        let a = access.get(&structure).unwrap_or(&empty);
        let mut readers: Vec<i64> = a.readers.iter().copied().filter(|id| able.contains(id)).collect();
        if !readers.is_empty() {
            let start = a.next % readers.len();
            readers.rotate_left(start);
        }
        let corps_in: HashSet<i64> = readers.iter().filter_map(|id| corp_of.get(id).copied()).collect();
        let corps_out: HashSet<i64> = a.refused.iter().filter_map(|id| corp_of.get(id).copied()).collect();
        let mut untried: Vec<i64> = able.iter().copied().filter(|id| !readers.contains(id) && !a.refused.contains(id)).collect();
        untried.sort_by_key(|id| match corp_of.get(id) {
            Some(c) if corps_in.contains(c) => 0,
            Some(c) if corps_out.contains(c) => 2,
            _ => 1,
        });
        Turns {
            structure,
            readers: readers.iter().copied().collect(),
            order: readers.into_iter().chain(untried).collect(),
            out: HashSet::new(),
            used: HashSet::new(),
            refusals: 0,
            cursor: 0,
        }
    }

    /// The next character to read a page, going round all of them; untried ones only while refusals are few.
    fn next(&mut self) -> Option<i64> {
        let n = self.order.len();
        for _ in 0..n {
            let id = self.order[self.cursor % n];
            self.cursor = (self.cursor + 1) % n;
            let usable = self.readers.contains(&id) || self.refusals < MAX_REFUSALS;
            if usable && !self.out.contains(&id) {
                return Some(id);
            }
        }
        None
    }

    fn worked(&mut self, id: i64) {
        self.used.insert(id);
        if self.readers.insert(id) {
            let mut access = ACCESS.lock();
            let a = access.entry(self.structure).or_default();
            if !a.readers.contains(&id) {
                a.readers.push(id);
            }
            a.refused.remove(&id);
        }
    }

    /// Takes `id` out of this read when ESI refused it (another character may be let in) or its login can't be
    /// used; any other failure fails the read, since a market with pages missing would call items unsold.
    fn failed(&mut self, id: i64, e: EsiError) -> Result<(), Problem> {
        match e {
            EsiError::Http { status: 401 | 403 | 404, message } => {
                tracing::debug!("structure market {} refused {id}: {message}", self.structure);
                self.out.insert(id);
                self.readers.remove(&id);
                self.refusals += 1;
                let mut access = ACCESS.lock();
                let a = access.entry(self.structure).or_default();
                a.readers.retain(|r| *r != id);
                a.refused.insert(id);
                Ok(())
            }
            EsiError::ScopeMissing(_) | EsiError::NotAuthorized => {
                self.out.insert(id);
                Ok(())
            }
            e => Err(Problem::Failed(e.to_string())),
        }
    }

    /// Moves the next read's start along by how many characters this one used.
    fn finish(&self) {
        if let Some(a) = ACCESS.lock().get_mut(&self.structure) {
            a.next = a.next.wrapping_add(self.used.len().max(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused() -> EsiError {
        EsiError::Http { status: 403, message: "Forbidden".into() }
    }

    #[test]
    fn pages_go_round_every_character_that_can_read() {
        let s = 9_000_000_001;
        let corp: HashMap<i64, i64> = [(1, 10), (2, 20), (3, 10), (4, 20)].into();
        let mut t = Turns::new(s, &[1, 2, 3, 4], &corp);
        assert_eq!(t.next(), Some(1));
        t.worked(1);
        assert_eq!(t.next(), Some(2));
        t.failed(2, refused()).unwrap();
        assert_eq!(t.next(), Some(3));
        t.worked(3);
        assert_eq!(t.next(), Some(4));
        t.failed(4, refused()).unwrap();
        // only the two that can read are left, taking turns
        assert_eq!([t.next(), t.next(), t.next()], [Some(1), Some(3), Some(1)]);
        t.finish();

        // the next read skips the refused and tries a new corp-mate of a
        // reader before anyone else
        let corp: HashMap<i64, i64> = [(1, 10), (2, 20), (3, 10), (4, 20), (5, 20), (6, 10)].into();
        let t = Turns::new(s, &[1, 2, 3, 4, 5, 6], &corp);
        assert_eq!(t.order, vec![1, 3, 6, 5]);
    }

    #[test]
    fn few_refusals_before_only_known_readers() {
        let s = 9_000_000_002;
        let ids: Vec<i64> = (1..=20).collect();
        let mut t = Turns::new(s, &ids, &HashMap::new());
        let first = t.next().unwrap();
        t.worked(first);
        for _ in 0..MAX_REFUSALS {
            let id = t.next().unwrap();
            t.failed(id, refused()).unwrap();
        }
        assert_eq!([t.next(), t.next()], [Some(first), Some(first)]);
        assert!(matches!(t.failed(first, EsiError::Http { status: 500, message: String::new() }), Err(Problem::Failed(_))));
    }
}

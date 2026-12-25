//! Whose patch a message is. A relay takes the lease under a random term, ends its message ids with
//! it and holds a Postgres advisory lock on it for as long as it leads. A follower that meets a new
//! term asks its own database whether the lock is held. No copy of a database can say yes: a
//! dump, a base backup and a snapshot have the lease row, but a lock belongs to a session.
//!
//! A message whose term is not proven is never applied, because its rows may be another
//! database's, and never just dropped, because it may be this one's (its relay has gone, or
//! Postgres was slow to answer). It is a hint to compare the feed with Postgres
//! ([`Hub::hint`](crate::hub::Hub::hint)).
//!
//! A relay of 0.7.0 or older sends no term and holds no lock. Its messages are taken while the
//! lease is such a relay's and has been seen renewed, which a copied one is not.

use std::{
    collections::VecDeque,
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

use async_nats::HeaderMap;
use sqlx::PgPool;

use crate::{store, Error, Options};

/// How many terms a follower remembers of each kind.
const TERMS: usize = 64;

/// The id of a feed's patch, or of the reload marker in its place.
pub(crate) fn message_id(feed: &str, generation: &str, seq: i64, term: &str) -> String {
    format!("{feed}:{generation}:{seq}:{term}")
}

/// The feed sequence a message is for, and the term it was sent under: `None` from a relay that
/// sends none.
pub(crate) fn of<'a>(headers: Option<&'a HeaderMap>, feed: &str, generation: &str) -> (Option<u64>, Option<&'a str>) {
    let rest = headers
        .and_then(|headers| headers.get(async_nats::header::NATS_MESSAGE_ID))
        .and_then(|id| id.as_str().strip_prefix(feed)?.strip_prefix(':')?.strip_prefix(generation)?.strip_prefix(':'));
    match rest.map(|rest| rest.split_once(':').unwrap_or((rest, ""))) {
        Some((seq, term)) => (seq.parse().ok(), Some(term).filter(|term| !term.is_empty())),
        None => (None, None),
    }
}

/// The senders this instance knows. Only its consumer task asks, so each question is bounded: at
/// most `lease` long, and at most one per `lease` about a term and one per quarter of it about
/// messages without one.
pub(crate) struct Terms {
    pool: PgPool,
    options: Arc<Options>,
    /// Terms a relay of this database held, newest last.
    ours: VecDeque<String>,
    /// Terms not proven, and when to ask about each again: a relay that takes the lease again
    /// under its term does not hold it in between.
    unproven: VecDeque<(String, Instant)>,
    /// The relay without terms that had the lease when last asked.
    unmarked: Option<Seen>,
    /// Messages without a term are taken until then.
    unmarked_until: Option<Instant>,
    /// When to ask about them again.
    unmarked_again: Option<Instant>,
}

struct Seen {
    lease: store::Unmarked,
    renewed: bool,
    /// How long to wait for its first renewal.
    until: Instant,
}

impl Terms {
    pub fn new(pool: PgPool, options: Arc<Options>) -> Self {
        Terms {
            pool,
            options,
            ours: VecDeque::new(),
            unproven: VecDeque::new(),
            unmarked: None,
            unmarked_until: None,
            unmarked_again: None,
        }
    }

    /// Whether a message with this term is known to be this database's, without asking it.
    pub fn known(&self, term: Option<&str>) -> bool {
        match term {
            Some(term) => self.ours.iter().rev().any(|ours| ours == term),
            None => self.unmarked_until.is_some_and(|until| Instant::now() < until),
        }
    }

    /// Whether this database says that a message whose term is not [`known`](Self::known) is its own.
    pub async fn prove(&mut self, term: Option<&str>) -> bool {
        match term {
            Some(term) => self.prove_term(term).await,
            None => self.prove_unmarked().await,
        }
    }

    async fn prove_term(&mut self, term: &str) -> bool {
        if let Some(at) = self.unproven.iter().position(|(unproven, _)| unproven == term) {
            if Instant::now() < self.unproven[at].1 {
                return false;
            }
            self.unproven.remove(at);
        }
        let ours = self.ask(store::holds(&self.pool, term)).await.unwrap_or(false);
        if ours {
            remember(&mut self.ours, term.to_string());
        } else {
            remember(&mut self.unproven, (term.to_string(), Instant::now() + self.options.lease));
        }
        ours
    }

    async fn prove_unmarked(&mut self) -> bool {
        if self.unmarked_again.is_some_and(|again| Instant::now() < again) {
            return false;
        }
        while let Some(lease) = self.ask(store::unmarked(&self.pool)).await.flatten() {
            let now = Instant::now();
            let left = lease.left;
            let seen = match self.unmarked.take() {
                Some(seen) if seen.lease.pid == lease.pid && seen.lease.holder == lease.holder => {
                    Seen { renewed: seen.renewed || seen.lease.expires != lease.expires, lease, ..seen }
                }
                _ => Seen { lease, renewed: false, until: now + self.options.lease },
            };
            let (renewed, until) = (seen.renewed, seen.until);
            self.unmarked = Some(seen);
            if renewed {
                self.unmarked_until = Some(now + left.min(self.options.lease / 4));
                return true;
            }
            if now >= until {
                break;
            }
            // This database's relay renews it within a quarter of the lease, a copied one lapses.
            tokio::time::sleep(left.min(self.options.lease / 16) + Duration::from_millis(1)).await;
        }
        self.unmarked_again = Some(Instant::now() + self.options.lease / 4);
        false
    }

    /// `None` when Postgres fails or takes longer than a lease: the messages behind this one wait.
    async fn ask<T>(&self, question: impl Future<Output = Result<T, Error>>) -> Option<T> {
        let error = match tokio::time::timeout(self.options.lease, question).await {
            Ok(Ok(answer)) => return Some(answer),
            Ok(Err(error)) => error,
            Err(late) => late.into(),
        };
        let error: &(dyn std::error::Error + 'static) = &*error;
        tracing::warn!(target: "corten::feed", instance = %self.options.instance, error,
            "asking Postgres whose patches these are failed: comparing their feeds with it instead");
        None
    }
}

pub(crate) fn remember<T>(terms: &mut VecDeque<T>, term: T) {
    if terms.len() == TERMS {
        terms.pop_front();
    }
    terms.push_back(term);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_gives_back_its_term_whatever_the_key() {
        let with = |id: &str| {
            let mut headers = HeaderMap::new();
            headers.insert("Nats-Msg-Id", id);
            headers
        };
        for feed in ["prices", "a:b", "a:g1:7:x", "caf\u{e9}.\u{5e02}"] {
            assert_eq!(of(Some(&with(&message_id(feed, "g1", 7, "t1"))), feed, "g1"), (Some(7), Some("t1")));
            // As relays from before terms write it.
            assert_eq!(of(Some(&with(&format!("{feed}:g1:7"))), feed, "g1"), (Some(7), None));
        }
        for other in ["", "prices", "prices:g2:7:t", "price:g1:7:t"] {
            assert_eq!(of(Some(&with(other)), "prices", "g1"), (None, None), "{other}");
        }
        assert_eq!(of(None, "prices", "g1"), (None, None));
    }
}

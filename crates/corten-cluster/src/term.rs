//! Whose patch a message is. Each time a relay takes the lease, Postgres makes a random term and
//! keeps it beside the lease; the relay marks its messages with it. A follower takes a term
//! once it sees that its own database made or renewed it, which no copy of the database can show:
//! a copy has the old terms, but nothing renews them there. A message that is not this database's
//! is dropped, so apps that share a stream do not change each other's feeds.
//!
//! A relay from before terms sends none. It renews the lease but not the term's copy of the
//! expiry, so the lease shows when such a relay holds it. Once a follower sees it renewed, that
//! relay's messages are taken while it leads.

use std::{
    collections::VecDeque,
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

use async_nats::HeaderMap;
use sqlx::PgPool;

use crate::{store, Error, Options};

/// How many terms the database and each follower remember.
pub(crate) const TERMS: usize = 16;
/// How many terms of other databases a follower remembers.
const REFUSED: usize = 64;

/// How a relay marks its messages.
#[derive(Clone, Debug)]
pub(crate) struct Mark {
    /// The lease's term it holds.
    pub term: String,
    /// The term its message ids end with: that one, or an earlier one of its own when it took the
    /// lease again with no other holder in between (a failed attempt gives the lease up). Its
    /// retries then keep their ids, and JetStream drops the copies.
    pub id_term: String,
}

impl Mark {
    /// The id of a feed's patch, or of the reload marker in its place.
    pub fn message_id(&self, feed: &str, generation: &str, seq: i64) -> String {
        format!("{feed}:{generation}:{seq}:{}", self.id_term)
    }

    /// The term for [`TERM_HEADER`](crate::TERM_HEADER), when the ids do not give it.
    pub fn header(&self) -> Option<&str> {
        (self.term != self.id_term).then_some(&self.term)
    }

    /// The bytes the mark adds to a message.
    pub fn bytes(&self) -> usize {
        // The colon before it; the header's own colon, space and line end.
        1 + self.id_term.len() + self.header().map_or(0, |term| crate::TERM_HEADER.len() + 4 + term.len())
    }
}

/// The feed sequence a message is for, and the term it was sent under: `None` from a relay that
/// sends none.
pub(crate) fn of<'a>(headers: Option<&'a HeaderMap>, feed: &str, generation: &str) -> (Option<u64>, Option<&'a str>) {
    let Some(headers) = headers else { return (None, None) };
    let rest = headers
        .get(async_nats::header::NATS_MESSAGE_ID)
        .and_then(|id| id.as_str().strip_prefix(feed)?.strip_prefix(':')?.strip_prefix(generation)?.strip_prefix(':'));
    let (seq, term) = match rest.map(|rest| rest.split_once(':').unwrap_or((rest, ""))) {
        Some((seq, term)) => (seq.parse().ok(), Some(term).filter(|term| !term.is_empty())),
        None => (None, None),
    };
    (seq, headers.get(crate::TERM_HEADER).map(|term| term.as_str()).or(term))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Sender {
    /// This database's relay.
    Ours,
    /// Another database's relay.
    Other,
    /// Perhaps this database's, from a relay that lost the lease within the last `lease`: ask
    /// [`Terms::committed_here`].
    Unsure,
}

/// The senders this instance knows.
pub(crate) struct Terms {
    pool: PgPool,
    options: Arc<Options>,
    /// The lease as first read, once this instance's consumer existed. A copied database starts
    /// with the copied lease, so only what changed since then was made here.
    first: store::Lease,
    /// This database's terms, newest first.
    ours: Vec<String>,
    /// Terms refused, and when to look again at one this database had.
    refused: VecDeque<(String, Option<Instant>)>,
    /// Messages without a term are taken until then.
    unmarked_until: Option<Instant>,
    /// The lease's holder when a message without a term was last refused, and until when such a
    /// message may be from the holder before it.
    unmarked_holder: String,
    unsure_until: Instant,
    unmarked_warning: Option<Instant>,
    unmarked_warned: bool,
}

impl Terms {
    pub async fn new(pool: PgPool, options: Arc<Options>) -> Result<Self, Error> {
        let first = store::look(&pool).await?;
        Ok(Terms {
            unmarked_holder: first.holder(),
            unsure_until: Instant::now() + options.lease,
            pool,
            options,
            first,
            ours: Vec::new(),
            refused: VecDeque::new(),
            unmarked_until: None,
            unmarked_warning: None,
            unmarked_warned: false,
        })
    }

    /// Whether a message with this term is known to be this database's, without asking it.
    pub fn known(&self, term: Option<&str>) -> bool {
        match term {
            Some(term) => self.ours.iter().any(|ours| ours == term),
            None => self.unmarked_until.is_some_and(|until| Instant::now() < until),
        }
    }

    /// Who sent a message whose term is not [`known`](Self::known).
    pub async fn ask(&mut self, term: Option<&str>) -> Sender {
        match term {
            Some(term) => self.ask_term(term).await,
            None => self.ask_unmarked().await,
        }
    }

    async fn ask_term(&mut self, term: &str) -> Sender {
        if let Some(at) = self.refused.iter().position(|(refused, _)| refused == term) {
            let Some(again) = self.refused[at].1 else { return Sender::Other };
            if Instant::now() < again {
                return Sender::Unsure;
            }
            // A term this database had, still sending a lease later. A renewal that Postgres was
            // committing as this instance found the lease lapsed can be why.
            if held(&self.look().await, term) {
                self.refused.remove(at);
                self.take(term);
                return Sender::Ours;
            }
            self.refused[at].1 = None;
            self.warn(Some(term));
            return Sender::Other;
        }
        let here = loop {
            let lease = self.look().await;
            if !held(&lease, term) {
                break lease.terms.iter().any(|t| t == term);
            }
            if lease.expires != self.first.expires || !self.first.terms.iter().any(|t| t == term) {
                self.take(term);
                return Sender::Ours;
            }
            self.renewal(&lease).await;
        };
        if self.refused.len() == REFUSED {
            self.refused.pop_front();
        }
        // A term this database had may be its own relay's last messages: say nothing yet.
        self.refused.push_back((term.to_string(), here.then(|| Instant::now() + self.options.lease)));
        if here {
            return Sender::Unsure;
        }
        self.warn(Some(term));
        Sender::Other
    }

    fn take(&mut self, term: &str) {
        self.ours.insert(0, term.to_string());
        self.ours.truncate(TERMS);
        self.unmarked_until = None;
    }

    async fn ask_unmarked(&mut self) -> Sender {
        let lease = loop {
            let lease = self.look().await;
            if lease.marked || lease.left.is_zero() {
                break lease;
            }
            if lease.expires != self.first.expires {
                self.unmarked_until = Some(Instant::now() + lease.left.min(self.options.lease / 4));
                return Sender::Ours;
            }
            self.renewal(&lease).await;
        };
        let now = Instant::now();
        let warn_at = *self.unmarked_warning.get_or_insert(now + self.options.lease);
        if now >= warn_at && !self.unmarked_warned {
            self.unmarked_warned = true;
            self.warn(None);
        }
        // Another holder than last time: a relay without terms may have had the lease in between.
        let holder = lease.holder();
        if holder != self.unmarked_holder {
            self.unmarked_holder = holder;
            self.unsure_until = now + self.options.lease;
        }
        if now < self.unsure_until {
            Sender::Unsure
        } else {
            Sender::Other
        }
    }

    /// Whether an [`Unsure`](Sender::Unsure) message's sequence is in this database. A row is
    /// committed before it is sent, so if it is not, another database sent the message. If it is, a
    /// follower that lacks it reads its rows from Postgres rather than take the message's.
    pub async fn committed_here(&mut self, term: Option<&str>, feed: &str, generation: &str, seq: u64) -> bool {
        let here = self.read(|| store::position(&self.pool, feed)).await;
        let Some((_, last)) = here.filter(|(here, _)| here == generation) else { return false };
        if last as u64 >= seq {
            return true;
        }
        if let Some(refused) = self.refused.iter_mut().find(|(refused, _)| Some(refused.as_str()) == term) {
            refused.1 = None;
            self.warn(term);
        }
        false
    }

    /// Waits a little for a lease that is as first read to change: this database's relay renews it
    /// within a quarter of the lease, and a copied one lapses.
    async fn renewal(&self, lease: &store::Lease) {
        tokio::time::sleep(lease.left.min(self.options.lease / 16) + Duration::from_millis(1)).await;
    }

    async fn look(&self) -> store::Lease {
        self.read(|| store::look(&self.pool)).await
    }

    /// Reads until Postgres answers; the messages behind this one wait.
    async fn read<T, F: Future<Output = Result<T, Error>>>(&self, query: impl Fn() -> F) -> T {
        loop {
            match query().await {
                Ok(read) => return read,
                Err(e) => {
                    let error: &(dyn std::error::Error + 'static) = &*e;
                    tracing::warn!(target: "corten::feed", instance = %self.options.instance, error,
                        "reading the relay lease failed: patches wait");
                }
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    }

    fn warn(&self, term: Option<&str>) {
        tracing::warn!(target: "corten::feed", instance = %self.options.instance, stream = %self.options.stream,
            subject_prefix = %self.options.subject_prefix, term,
            "another database's patches are on this stream: ignoring them; give each deployment its own \
             NATS account, or its own stream and subject_prefix");
    }
}

/// Whether the relay that holds the lease now has this term.
fn held(lease: &store::Lease, term: &str) -> bool {
    lease.marked && !lease.left.is_zero() && lease.terms.first().is_some_and(|t| t == term)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_gives_back_its_term_whatever_the_key() {
        let with = |pairs: &[(&str, String)]| {
            let mut headers = HeaderMap::new();
            for (name, value) in pairs {
                headers.insert(*name, value.as_str());
            }
            headers
        };
        let first = Mark { term: "t1".into(), id_term: "t1".into() };
        let again = Mark { term: "t2".into(), id_term: "t1".into() };
        assert_eq!((first.header(), again.header()), (None, Some("t2")));
        for feed in ["prices", "a:b", "a:g1:7:x", "caf\u{e9}.\u{5e02}"] {
            let id = first.message_id(feed, "g1", 7);
            assert_eq!(id, again.message_id(feed, "g1", 7), "a retry keeps its id");
            assert_eq!(of(Some(&with(&[("Nats-Msg-Id", id.clone())])), feed, "g1"), (Some(7), Some("t1")));
            assert_eq!(of(Some(&with(&[("Nats-Msg-Id", id), ("Corten-Term", "t2".into())])), feed, "g1"), (Some(7), Some("t2")));
            // As relays from before terms write it.
            assert_eq!(of(Some(&with(&[("Nats-Msg-Id", format!("{feed}:g1:7"))])), feed, "g1"), (Some(7), None));
        }
        for other in ["", "prices", "prices:g2:7:t", "price:g1:7:t"] {
            assert_eq!(of(Some(&with(&[("Nats-Msg-Id", other.into())])), "prices", "g1"), (None, None), "{other}");
        }
        assert_eq!(of(None, "prices", "g1"), (None, None));
    }
}

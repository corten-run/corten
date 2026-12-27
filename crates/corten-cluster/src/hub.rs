//! The feeds this instance serves. A feed is loaded from Postgres on first use and then follows
//! the JetStream subject the relay publishes it to.
//!
//! No patch is missed between the load and the stream: this instance's consumer starts (at "new
//! messages only") before any feed loads. A patch published before a load began was committed
//! before it, so the load's rows include it; a patch that arrives while a load runs is buffered and
//! applied after it, and `Feed::apply` drops the ones the load already had. A gap (a lost message,
//! a consumer restart) or a reload marker reloads the feed and tells its live clients to resync.
//!
//! A load also reads the feed's last `REPLAY` patches from the outbox into the replay log, so an
//! instance that loads a feed late (it just restarted, and its peer died) still resumes the cursors
//! clients bring from that peer instead of sending all of them back for a snapshot.
//!
//! A feed nobody has read for `Options::idle_unload` (no live stream open, no snapshot asked
//! for) is dropped, so one feed per entity (an item's live price, an order's status) does not
//! keep every entity ever viewed in memory. The next request loads it again, replay log included.
//!
//! Only a message that this database's relay is known to have sent is applied (`crate::term`). Any
//! other is a hint to look at Postgres ([`Hub::hint`]).

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use async_nats::jetstream::{
    self,
    consumer::{pull::OrderedConfig, DeliverPolicy},
    stream,
};
use corten::feed::{ApplyError, Feed, REPLAY};
use futures_util::StreamExt;
use sqlx::PgPool;
use tokio::sync::watch;

use crate::{
    store,
    term::{self, Terms},
    valid_key, Error, Options, Source, RELOAD_HEADER,
};

struct Message {
    generation: String,
    update: Update,
}

enum Update {
    Patch(String),
    Reload(u64),
}

enum Slot<T: corten::feed::Row> {
    /// Loading from Postgres. Patches that arrive meanwhile wait in `buffer`. `current` is the
    /// feed being reloaded, if any; requests keep using it until the reload resets it.
    Loading {
        buffer: Vec<Message>,
        done: watch::Sender<bool>,
        current: Option<Feed<T>>,
    },
    Ready(Feed<T>),
}

// Only validated keys get a slot; keep all miss work out of the cached lookup.
#[cold]
#[inline(never)]
fn insert_loading<T: corten::feed::Row>(slots: &mut HashMap<String, Slot<T>>, key: &str) -> bool {
    if !valid_key(key) {
        return false;
    }
    let (done, _) = watch::channel(false);
    slots.insert(key.to_string(), Slot::Loading { buffer: Vec::new(), done, current: None });
    true
}

pub(crate) struct Hub<S: Source> {
    pool: PgPool,
    source: S,
    options: Arc<Options>,
    slots: Mutex<HashMap<String, Slot<S::Row>>>,
    /// Ready feeds with no subscribers, and since when. Locked after `slots`.
    idle: Mutex<HashMap<String, Instant>>,
    /// Never locked together with `slots`.
    hints: Mutex<Hints>,
}

/// Loaded feeds to compare with Postgres, because of a message that may be this database's.
#[derive(Default)]
struct Hints {
    /// Each feed's last such message.
    feeds: HashMap<String, Hint>,
    /// Whether [`Hub::check_hints`] runs.
    checking: bool,
    /// The terms already named in a warning, oldest first.
    warned: VecDeque<Option<String>>,
}

pub(crate) struct Hint {
    pub generation: String,
    pub seq: Option<u64>,
    pub term: Option<String>,
}

impl<S: Source> Hub<S> {
    pub fn new(pool: PgPool, source: S, options: Arc<Options>) -> Arc<Self> {
        Arc::new(Hub { pool, source, options, slots: Mutex::default(), idle: Mutex::default(), hints: Mutex::default() })
    }

    fn slots(&self) -> MutexGuard<'_, HashMap<String, Slot<S::Row>>> {
        self.slots.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The feed for `key`, loading it on first use.
    pub async fn feed(self: &Arc<Self>, key: &str) -> Result<Option<Feed<S::Row>>, Error> {
        loop {
            enum Next {
                Wait(watch::Receiver<bool>),
                Load(bool),
            }
            let next = {
                let mut slots = self.slots();
                match slots.get(key) {
                    Some(Slot::Ready(feed)) | Some(Slot::Loading { current: Some(feed), .. }) => {
                        self.idle.lock().unwrap_or_else(|e| e.into_inner()).remove(key);
                        return Ok(Some(feed.clone()));
                    }
                    Some(Slot::Loading { done, .. }) => Next::Wait(done.subscribe()),
                    None => Next::Load(insert_loading(&mut slots, key)),
                }
            };
            match next {
                Next::Load(false) => return Ok(None),
                // Its own task, so the load finishes (and its waiters get the feed) even if this
                // request goes away first.
                Next::Load(true) => {
                    let (hub, key) = (self.clone(), key.to_string());
                    return match tokio::spawn(async move { hub.load(key).await }).await {
                        Ok(loaded) => loaded,
                        Err(e) if e.is_panic() => Err("loading the feed panicked".into()),
                        Err(e) => Err(e.into()),
                    };
                }
                // Loaded, or the load failed and the slot is gone; either way look again.
                Next::Wait(mut wait) => {
                    let _ = wait.wait_for(|loaded| *loaded).await;
                }
            }
        }
    }

    /// Loads (or reloads) `key` into its `Loading` slot, then applies what arrived meanwhile.
    ///
    /// The hub's lock is held only to read and change the slot map. Building the feed from its rows
    /// and backfilling its replay log take time in proportion to the feed, so they run on a
    /// blocking thread, outside that lock (every request on the instance takes it to find its
    /// feed) and off the worker threads requests run on. The slot stays `Loading` until the buffer
    /// is empty under the lock, so a patch that arrives while the buffer is drained is buffered too,
    /// and the patches are applied in the order they came. If the load does not finish (reading
    /// the rows failed, or building the feed panicked), [`Unfinished`] puts the slot back.
    async fn load(self: &Arc<Self>, key: String) -> Result<Option<Feed<S::Row>>, Error> {
        let mut unfinished = Unfinished { hub: self.clone(), key: Some(key.clone()), retry: false };
        let loaded = store::load(&self.pool, &self.source, &key, REPLAY).await;
        let (loaded, current) = {
            let mut slots = self.slots();
            match loaded {
                Ok(Some(loaded)) => {
                    let Some(Slot::Loading { current, .. }) = slots.get(&key) else {
                        unreachable!("only load() leaves the Loading state")
                    };
                    (loaded, current.clone())
                }
                Ok(None) => {
                    unfinished.key = None;
                    let Some(Slot::Loading { done, current, .. }) = slots.remove(&key) else {
                        unreachable!("only load() leaves the Loading state")
                    };
                    drop(slots);
                    let _ = done.send(true);
                    if let Some(old) = current {
                        // The feed was deleted; its clients resync and get 404. Its rows are freed
                        // off the workers.
                        tokio::task::spawn_blocking(move || old.reset(0, []));
                    }
                    return Ok(None);
                }
                Err(e) => {
                    drop(slots);
                    // Keeps serving the old rows, if any, and tries again shortly.
                    unfinished.retry = true;
                    drop(unfinished);
                    return Err(e);
                }
            }
        };
        // A feed of another generation replaces `current`, which is reset once the new one is in
        // its slot, so no request is handed the old one emptied.
        let instance = self.options.instance.clone();
        let log_key = key.clone();
        let built = tokio::task::spawn_blocking(move || {
            let (feed, replaced) = match current {
                Some(feed) if feed.generation() == loaded.generation => {
                    feed.reset(loaded.seq, loaded.rows);
                    (feed, None)
                }
                other => (Feed::follow(loaded.generation, loaded.seq, loaded.rows), other),
            };
            if let Err(e) = feed.backfill(loaded.recent) {
                tracing::warn!(
                    target: "corten::feed",
                    instance = %instance,
                    feed = %log_key,
                    error = %e,
                    "no replay log from the outbox: clients needing that history resync"
                );
            }
            (feed, replaced)
        })
        .await;
        // A panic while building; `unfinished` puts the slot back as it was.
        let (feed, replaced) = match built {
            Ok(built) => built,
            Err(e) if e.is_panic() => return Err(format!("building feed {key} panicked").into()),
            Err(e) => return Err(e.into()),
        };
        let mut gap = false;
        let done = loop {
            let buffered = {
                let mut slots = self.slots();
                let Some(Slot::Loading { buffer, .. }) = slots.get_mut(&key) else {
                    unreachable!("only load() leaves the Loading state")
                };
                if buffer.is_empty() {
                    unfinished.key = None;
                    let Some(Slot::Loading { done, .. }) = slots.insert(key.clone(), Slot::Ready(feed.clone())) else {
                        unreachable!("only load() leaves the Loading state")
                    };
                    break done;
                }
                std::mem::take(buffer)
            };
            for message in buffered {
                gap |= !self.apply(&feed, &key, &message);
            }
        };
        let _ = done.send(true);
        if let Some(old) = replaced {
            // Its clients resync onto the new generation; its rows are freed off the workers.
            tokio::task::spawn_blocking(move || old.reset(0, []));
        }
        if gap {
            self.clone().reload_later(key);
        }
        Ok(Some(feed))
    }

    /// A patch from JetStream for feed `key`. It is applied outside the hub's lock (parsing and
    /// applying it take time in proportion to the patch); one consumer task delivers the messages
    /// one at a time, so they are still applied in order.
    fn on_message(self: &Arc<Self>, key: &str, message: Message) {
        let feed = match self.slots().get_mut(key) {
            None => return, // not loaded here; a later load reads it from Postgres
            Some(Slot::Loading { buffer, .. }) => return buffer.push(message),
            Some(Slot::Ready(feed)) => feed.clone(),
        };
        if self.apply(&feed, key, &message) {
            return;
        }
        // Only the feed the patch did not fit: meanwhile a reload (or an unload and a new load) may
        // have put another in the slot, which has its own rows.
        let mut slots = self.slots();
        if matches!(slots.get(key), Some(Slot::Ready(now)) if same(now, &feed)) {
            self.start_reload(&mut slots, key);
        }
    }

    /// Applies a patch or checks a reload marker. False means the feed needs a reload.
    fn apply(&self, feed: &Feed<S::Row>, key: &str, message: &Message) -> bool {
        if message.generation != feed.generation() {
            return false;
        }
        let json = match &message.update {
            Update::Patch(json) => json,
            Update::Reload(seq) => return feed.seq() >= *seq,
        };
        match feed.apply(json) {
            Ok(_) => true,
            Err(ApplyError::Gap { have, got }) => {
                tracing::warn!(
                    target: "corten::feed",
                    instance = %self.options.instance,
                    feed = %key,
                    have,
                    got,
                    "gap in the feed's patches: reloading it"
                );
                false
            }
            Err(ApplyError::RowIdMismatch) => {
                tracing::warn!(
                    target: "corten::feed",
                    instance = %self.options.instance,
                    feed = %key,
                    "feed upsert key does not match the row id: reloading it"
                );
                false
            }
            // Unless its number says the rows have it already, its write is in Postgres and not in
            // this feed, and a feed whose every patch is refused never sees a gap.
            Err(_) if patch_seq(json).is_some_and(|seq| seq <= feed.seq()) => true,
            Err(e) => {
                tracing::warn!(
                    target: "corten::feed",
                    instance = %self.options.instance,
                    feed = %key,
                    error = %e,
                    "patch cannot be read: reloading the feed"
                );
                false
            }
        }
    }

    /// Moves a ready feed to `Loading` and reloads it in the background.
    fn start_reload(self: &Arc<Self>, slots: &mut HashMap<String, Slot<S::Row>>, key: &str) {
        let Some(Slot::Ready(feed)) = slots.remove(key) else { return };
        let (done, _) = watch::channel(false);
        slots.insert(key.to_string(), Slot::Loading { buffer: Vec::new(), done, current: Some(feed) });
        let hub = self.clone();
        let key = key.to_string();
        tokio::spawn(async move {
            if let Err(e) = hub.load(key.clone()).await {
                let error: &(dyn std::error::Error + 'static) = &*e;
                tracing::warn!(
                    target: "corten::feed",
                    instance = %hub.options.instance,
                    feed = %key,
                    error,
                    "reloading the feed failed"
                );
            }
        });
    }

    fn reload_later(self: Arc<Self>, key: String) {
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let mut slots = self.slots();
            self.start_reload(&mut slots, &key);
        });
    }

    fn hints(&self) -> MutexGuard<'_, Hints> {
        self.hints.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn loaded(&self, key: &str) -> bool {
        self.slots().contains_key(key)
    }

    /// A message for `key` that is not known to be this database's. Its rows are not used. If it is
    /// this database's, its write was committed before it was sent, so comparing the feed with
    /// Postgres finds what the message would have brought. [`check_hints`](Self::check_hints) does
    /// that for all hinted feeds together.
    fn hint(self: &Arc<Self>, key: &str, hint: Hint) {
        match self.slots().get(key) {
            None => return, // a later load reads it from Postgres
            Some(Slot::Ready(feed)) if feed.generation() == hint.generation && hint.seq.is_some_and(|seq| seq <= feed.seq()) => {
                return
            }
            Some(_) => {}
        }
        let mut hints = self.hints();
        hints.feeds.insert(key.to_string(), hint);
        if !std::mem::replace(&mut hints.checking, true) {
            tokio::spawn(self.clone().check_hints());
        }
    }

    /// Compares the hinted feeds with Postgres until none is left: one query for all of them, then a
    /// quarter of the lease for patches on their way. A feed that still lacks what Postgres had
    /// by then reloads.
    async fn check_hints(self: Arc<Self>) {
        loop {
            let hinted = {
                let mut hints = self.hints();
                if hints.feeds.is_empty() {
                    hints.checking = false;
                    return;
                }
                std::mem::take(&mut hints.feeds)
            };
            let keys: Vec<String> = hinted.keys().cloned().collect();
            // A query that hangs must not hold up every later hint.
            let wait = self.pool.options().get_acquire_timeout();
            let here =
                tokio::time::timeout(wait, store::positions(&self.pool, &keys)).await.unwrap_or_else(|late| Err(late.into()));
            if let Ok(here) = &here {
                for (key, hint) in &hinted {
                    let committed = here.get(key).is_some_and(|(generation, seq)| {
                        *generation == hint.generation && hint.seq.is_none_or(|hinted| hinted <= *seq)
                    });
                    if !committed {
                        self.warn_foreign(&hint.term);
                    }
                }
            }
            tokio::time::sleep(self.options.lease / 4).await;
            let mut again = Vec::new();
            match here {
                Ok(here) => {
                    let mut slots = self.slots();
                    for (key, hint) in hinted {
                        let behind = match (slots.get(&key), here.get(&key)) {
                            (None, _) => false,
                            // Its load may have read Postgres before that write.
                            (Some(Slot::Loading { .. }), _) => {
                                again.push((key, hint));
                                continue;
                            }
                            (Some(Slot::Ready(feed)), Some((generation, seq))) => {
                                feed.generation() != generation || feed.seq() < *seq
                            }
                            (Some(Slot::Ready(_)), None) => true,
                        };
                        if behind {
                            tracing::info!(target: "corten::feed", instance = %self.options.instance, feed = %key,
                                "the feed is behind Postgres: reloading it");
                            self.start_reload(&mut slots, &key);
                        }
                    }
                }
                Err(e) => {
                    let error: &(dyn std::error::Error + 'static) = &*e;
                    tracing::warn!(target: "corten::feed", instance = %self.options.instance, error,
                        "comparing feeds with Postgres failed: trying again");
                    again.extend(hinted);
                }
            }
            let mut hints = self.hints();
            for (key, hint) in again {
                hints.feeds.entry(key).or_insert(hint);
            }
        }
    }

    /// Says once per term that its patches were never committed here.
    fn warn_foreign(&self, term: &Option<String>) {
        let mut hints = self.hints();
        if hints.warned.contains(term) {
            return;
        }
        term::remember(&mut hints.warned, term.clone());
        drop(hints);
        tracing::warn!(target: "corten::feed", instance = %self.options.instance, stream = %self.options.stream,
            subject_prefix = %self.options.subject_prefix, term = term.as_deref(),
            "another database's patches are on this stream: ignoring them; give each deployment its own \
             NATS account, or its own stream and subject_prefix");
    }

    /// Reloads every ready feed (after the consumer restarted and may have missed patches).
    fn reload_all(self: &Arc<Self>) {
        let mut slots = self.slots();
        let keys: Vec<String> = slots.iter().filter(|(_, s)| matches!(s, Slot::Ready(_))).map(|(k, _)| k.clone()).collect();
        for key in keys {
            self.start_reload(&mut slots, &key);
        }
    }

    /// Drops ready feeds that have had no subscribers and no reads for `after`. A feed is marked
    /// idle on the first sweep that finds it unused and dropped on a later one, so it goes between
    /// `after` and `after` plus one sweep period after its last use.
    pub fn unload_idle(&self, after: Duration) -> usize {
        let now = Instant::now();
        let mut slots = self.slots();
        let mut idle = self.idle.lock().unwrap_or_else(|e| e.into_inner());
        idle.retain(|key, _| matches!(slots.get(key), Some(Slot::Ready(_))));
        let mut unload = Vec::new();
        for (key, slot) in slots.iter() {
            let Slot::Ready(feed) = slot else { continue };
            if feed.subscribers() > 0 {
                idle.remove(key);
            } else if idle.get(key).is_some_and(|since| now.duration_since(*since) >= after) {
                unload.push(key.clone());
            } else {
                idle.entry(key.clone()).or_insert(now);
            }
        }
        let mut unloaded = Vec::with_capacity(unload.len());
        for key in &unload {
            unloaded.extend(slots.remove(key));
            idle.remove(key);
        }
        // Freeing a large feed's rows takes a while: not under the locks, nor on a worker.
        drop((idle, slots));
        if !unloaded.is_empty() {
            match tokio::runtime::Handle::try_current() {
                Ok(runtime) => drop(runtime.spawn_blocking(move || drop(unloaded))),
                Err(_) => drop(unloaded),
            }
        }
        unload.len()
    }

    /// Reloads `key` as a gap would; the receiver turns true when the reload is done.
    #[cfg(test)]
    pub fn reload(self: &Arc<Self>, key: &str) -> Option<watch::Receiver<bool>> {
        let mut slots = self.slots();
        self.start_reload(&mut slots, key);
        match slots.get(key) {
            Some(Slot::Loading { done, .. }) => Some(done.subscribe()),
            _ => None,
        }
    }

    /// Patches waiting for `key`'s load to finish.
    #[cfg(test)]
    pub fn buffered(&self, key: &str) -> usize {
        match self.slots().get(key) {
            Some(Slot::Loading { buffer, .. }) => buffer.len(),
            _ => 0,
        }
    }

    pub fn stats(&self) -> Vec<(String, u64, usize)> {
        let slots = self.slots();
        let mut out: Vec<_> = slots
            .iter()
            .filter_map(|(k, s)| match s {
                Slot::Ready(f) => Some((k.clone(), f.seq(), f.subscribers())),
                Slot::Loading { .. } => None,
            })
            .collect();
        out.sort();
        out
    }
}

/// The number of a patch whose changes cannot be read, when that much can.
fn patch_seq(json: &str) -> Option<u64> {
    #[derive(serde::Deserialize)]
    struct Numbered {
        seq: u64,
    }
    serde_json::from_str(json).ok().map(|patch: Numbered| patch.seq)
}

/// Whether two handles are one feed. A feed's generation is a string it owns, so while both
/// handles live, the same address means the same feed (a generation is never empty).
fn same<T: corten::feed::Row>(a: &Feed<T>, b: &Feed<T>) -> bool {
    std::ptr::eq(a.generation(), b.generation())
}

/// A load that has not finished: dropped (reading the rows failed, building the feed panicked, or
/// the runtime is shutting down), it takes the slot out of `Loading` so the feed is not stuck. A
/// reload whose rows could not be read (`retry`) goes back to the feed it was reloading and tries
/// again shortly. Otherwise the slot is removed, so the next request loads the feed again and,
/// when its build panics again, gets the error, as a first load's request does; a feed it was
/// reloading is reset, so its live clients resync rather than wait on a feed that no longer
/// follows its patches. Its waiters wake either way. `key` is `None` once the load has put its
/// own result in the slot.
struct Unfinished<S: Source> {
    hub: Arc<Hub<S>>,
    key: Option<String>,
    retry: bool,
}

impl<S: Source> Drop for Unfinished<S> {
    fn drop(&mut self) {
        let Some(key) = self.key.take() else { return };
        let mut slots = self.hub.slots();
        let Some(Slot::Loading { done, current, .. }) = slots.remove(&key) else { return };
        let runtime = tokio::runtime::Handle::try_current().ok();
        let old = match current {
            Some(feed) if self.retry && runtime.is_some() => {
                slots.insert(key.clone(), Slot::Ready(feed));
                drop(slots);
                self.hub.clone().reload_later(key);
                let _ = done.send(true);
                return;
            }
            other => other,
        };
        drop(slots);
        let _ = done.send(true);
        if let Some(old) = old {
            match runtime {
                Some(runtime) => drop(runtime.spawn_blocking(move || old.reset(0, []))),
                None => old.reset(0, []),
            }
        }
    }
}

/// Creates the stream if needed and starts this instance's consumer. Returns once the consumer
/// exists, so feeds loaded afterwards cannot miss a patch.
pub(crate) async fn start<S: Source>(hub: Arc<Hub<S>>, js: jetstream::Context) -> Result<(), Error> {
    let mut messages = subscribe(&js, &hub.options).await?;
    let mut terms = Terms::new(hub.pool.clone(), hub.options.clone());
    let prefix = format!("{}.", hub.options.subject_prefix);
    tokio::spawn(async move {
        loop {
            while let Some(next) = messages.next().await {
                match next {
                    Ok(msg) => {
                        let Some(key) = msg.subject.as_str().strip_prefix(prefix.as_str()) else { continue };
                        let generation = msg
                            .headers
                            .as_ref()
                            .and_then(|h| h.get("Feed-Generation"))
                            .map(|v| v.as_str().to_string())
                            .unwrap_or_default();
                        let update =
                            match msg.headers.as_ref().filter(|_| msg.payload.is_empty()).and_then(|h| h.get(RELOAD_HEADER)) {
                                Some(header) => {
                                    let Ok(seq) = header.as_str().parse() else { continue };
                                    Update::Reload(seq)
                                }
                                _ => {
                                    let Ok(json) = String::from_utf8(msg.payload.to_vec()) else { continue };
                                    Update::Patch(json)
                                }
                            };
                        let (seq, term) = term::of(msg.headers.as_ref(), key, &generation);
                        if !terms.known(term) {
                            if !hub.loaded(key) {
                                continue; // a later load reads it from Postgres
                            }
                            if !terms.prove(term).await {
                                hub.hint(key, Hint { generation, seq, term: term.map(Into::into) });
                                continue;
                            }
                        }
                        hub.on_message(key, Message { generation, update });
                    }
                    Err(e) => {
                        let error: &(dyn std::error::Error + 'static) = &e;
                        tracing::warn!(
                            target: "corten::feed",
                            instance = %hub.options.instance,
                            error,
                            "JetStream consumer failed: every loaded feed reloads"
                        );
                        break;
                    }
                }
            }
            // The ordered consumer gave up; start a new one and reload what it may have missed.
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                match subscribe(&js, &hub.options).await {
                    Ok(next) => {
                        messages = next;
                        hub.reload_all();
                        break;
                    }
                    Err(e) => {
                        let error: &(dyn std::error::Error + 'static) = &*e;
                        tracing::warn!(target: "corten::feed", instance = %hub.options.instance, error, "resubscribing to JetStream failed")
                    }
                }
            }
        }
    });
    Ok(())
}

async fn subscribe(js: &jetstream::Context, options: &Options) -> Result<jetstream::consumer::pull::Ordered, Error> {
    let subjects = format!("{}.>", options.subject_prefix);
    let stream = js
        .get_or_create_stream(stream::Config {
            name: options.stream.clone(),
            subjects: vec![subjects.clone()],
            max_age: options.max_age,
            duplicate_window: options.duplicate_window,
            ..Default::default()
        })
        .await?;
    let consumer = stream
        .create_consumer(OrderedConfig { filter_subject: subjects, deliver_policy: DeliverPolicy::New, ..Default::default() })
        .await?;
    Ok(consumer.messages().await?)
}

/// Unloads idle feeds every half `after`, for as long as the process runs.
pub(crate) async fn unload_idle<S: Source>(hub: Arc<Hub<S>>, after: Duration) {
    let mut tick = tokio::time::interval((after / 2).max(Duration::from_millis(10)));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        hub.unload_idle(after);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use corten::feed::{patch_json, Change, Feed, Row};
    use serde::{Deserialize, Serialize};
    use sqlx::{postgres::PgPoolOptions, PgConnection};

    use super::{Hub, Message, Slot, Update};
    use crate::{
        tests::{key, new_feed, pool, set, Capture, Items},
        Error, Options, Source,
    };

    #[derive(Clone, Debug, Serialize, Deserialize, Row)]
    struct Item {
        #[row(id)]
        id: String,
        n: i64,
    }

    /// No rows are read: the test applies patches to a feed it built.
    struct NoRows;

    impl Source for NoRows {
        type Row = Item;

        async fn rows(&self, _: &mut PgConnection, _: &str) -> Result<Vec<Item>, Error> {
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn a_gap_and_an_unreadable_patch_reload_with_a_warning_the_apps_subscriber_sees() {
        // Never connected: applying a patch reads nothing from Postgres, and the reload has not run yet.
        let pool = PgPoolOptions::new().connect_lazy("postgres://localhost/unused").unwrap();
        let hub = Hub::new(pool, NoRows, Arc::new(Options { instance: "a1".into(), ..Options::default() }));
        let feed = Feed::follow("g1", 10, vec![Item { id: "i".into(), n: 0 }]);
        let item = Item { id: "i".into(), n: 1 };
        let skips = Message {
            generation: "g1".into(),
            update: Update::Patch(patch_json(12, &[Change::Upsert { id: "i", value: &item }])),
        };
        // Older subscribers ignore the header of an empty reload marker and take this path.
        let broken = Message { generation: "g1".into(), update: Update::Patch(String::new()) };
        hub.slots().insert("k1".into(), Slot::Ready(feed.clone()));
        let seen = Capture::default();
        let gap = tracing::subscriber::with_default(seen.clone(), || {
            let gap = hub.apply(&feed, "k1", &skips);
            hub.on_message("k1", broken);
            gap
        });
        assert!(!gap, "a gap reloads the feed");
        assert!(
            matches!(hub.slots().get("k1"), Some(Slot::Loading { current: Some(current), .. }) if super::same(current, &feed)),
            "a patch that cannot be read reloads the feed, which is served meanwhile"
        );
        let seen = seen.0.lock().unwrap();
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(seen[0].starts_with("WARN corten::feed"), "{}", seen[0]);
        for field in ["instance=a1", "feed=k1", "have=10", "got=12"] {
            assert!(seen[0].contains(field), "{field} in {}", seen[0]);
        }
        assert!(seen[1].starts_with("WARN corten::feed"), "{}", seen[1]);
        assert!(seen[1].contains("feed=k1") && seen[1].contains("patch cannot be read"), "{}", seen[1]);
    }

    /// As one is that came while the feed was loading, and that the loaded rows include.
    #[tokio::test]
    async fn an_unreadable_patch_only_reloads_if_the_feed_does_not_have_its_update() {
        let pool = PgPoolOptions::new().connect_lazy("postgres://localhost/unused").unwrap();
        let hub = Hub::new(pool, NoRows, Arc::new(Options::default()));
        let feed = Feed::<Item>::follow("g1", 10, []);
        let unreadable = |seq| {
            let json = format!(r#"{{"seq":{seq},"changes":[{{"op":"upsert","id":"i","value":{{"id":"i"}}}}]}}"#);
            hub.apply(&feed, "k1", &Message { generation: "g1".into(), update: Update::Patch(json) })
        };
        assert_eq!([9, 10, 11, 12].map(unreadable), [true, true, false, false]);
    }

    #[tokio::test]
    async fn a_reload_marker_only_reloads_if_the_feed_does_not_have_its_update() {
        let pool = PgPoolOptions::new().connect_lazy("postgres://localhost/unused").unwrap();
        let hub = Hub::new(pool, NoRows, Arc::new(Options::default()));
        let feed = Feed::<Item>::follow("g1", 10, []);
        assert!(hub.apply(&feed, "k1", &Message { generation: "g1".into(), update: Update::Reload(10) }));
        assert!(!hub.apply(&feed, "k1", &Message { generation: "g1".into(), update: Update::Reload(11) }));
        assert!(!hub.apply(&feed, "k1", &Message { generation: "g2".into(), update: Update::Reload(1) }));
    }

    #[tokio::test]
    async fn a_single_split_id_update_starts_the_reload() {
        let pool = PgPoolOptions::new().connect_lazy("postgres://localhost/unused").unwrap();
        let hub = Hub::new(pool, NoRows, Arc::new(Options::default()));
        let feed = Feed::<Item>::follow("g1", 10, []);
        hub.slots().insert("k1".into(), Slot::Ready(feed.clone()));
        let item = Item { id: "new".into(), n: 1 };
        let split = patch_json(11, &[Change::Upsert { id: "old", value: &item }]);
        hub.on_message("k1", Message { generation: "g1".into(), update: Update::Patch(split) });
        // This single-threaded test makes no database connection: the reload task has not run yet.
        let slots = hub.slots();
        assert!(matches!(slots.get("k1"), Some(Slot::Loading { current: Some(current), buffer, .. })
            if super::same(current, &feed) && buffer.is_empty()));
        assert_eq!(feed.seq(), 10);
        assert!(feed.read(|rows| rows.is_empty()));
    }

    #[tokio::test]
    async fn a_rejected_split_id_tail_reloads_postgres_without_a_later_message() {
        async fn first_chunk<T>(response: corten::feed::FeedResponse<T>) -> String {
            let mut stream = corten::http::Body::new(response.into_body()).into_data_stream();
            let bytes = tokio::time::timeout(std::time::Duration::from_secs(5), futures_util::StreamExt::next(&mut stream))
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            std::str::from_utf8(&bytes).unwrap().to_owned()
        }

        let Ok(db) = std::env::var("CORTEN_TEST_DATABASE_URL") else {
            return eprintln!("skipped: set CORTEN_TEST_DATABASE_URL");
        };
        let pool = pool(&db).await;
        let key = key("splitidtail");
        new_feed(&pool, &key).await;
        let hub = Hub::new(pool.clone(), Items, Arc::new(Options::default()));
        let feed = hub.feed(&key).await.unwrap().unwrap();
        assert_eq!(feed.seq(), 0);

        let committed = set(&pool, &key, 7, None).await.seq.unwrap();
        let item = Item { id: "a".into(), n: 7 };
        let split = patch_json(committed, &[Change::Upsert { id: "old", value: &item }]);
        let changed = sqlx::query("UPDATE corten_outbox SET body = $1 WHERE feed = $2")
            .bind(&split)
            .bind(&key)
            .execute(&pool)
            .await
            .unwrap()
            .rows_affected();
        assert_eq!(changed, 1, "the retained fixture contains exactly one legacy split patch");

        hub.on_message(&key, Message { generation: feed.generation().into(), update: Update::Patch(split) });
        let mut done = match hub.slots().get(&key) {
            Some(Slot::Loading { done, .. }) => done.subscribe(),
            _ => panic!("rejection did not schedule a reload"),
        };
        tokio::time::timeout(std::time::Duration::from_secs(5), done.wait_for(|loaded| *loaded)).await.unwrap().unwrap();
        assert_eq!(feed.seq(), committed);
        assert!(feed.read(|rows| rows.len() == 1 && rows.get("a").is_some_and(|row| row.n == 7)));
        let before = corten::feed::Cursor::new(feed.generation(), 0);
        let text = first_chunk(feed.live(corten::feed::Since(Some(before)))).await;
        assert!(text.contains("event: sync") && !text.contains("event: patch"), "{text}");

        // A client already at the old patch's cursor is indistinguishable from one that
        // loaded a snapshot at that sequence. Reconnecting alone does not reload its rows.
        let cursor = corten::feed::Cursor::new(feed.generation(), committed);
        let text = first_chunk(feed.live(corten::feed::Since(Some(cursor.clone())))).await;
        assert_eq!(text, "retry: 1000\n\n");

        // Discarding the client copy and fetching a fresh snapshot yields only the trusted
        // Postgres rows, at the same cursor. That replacement can resume the corrected log.
        let snapshot: serde_json::Value = serde_json::from_str(&first_chunk(feed.snapshot()).await).unwrap();
        assert_eq!(snapshot, serde_json::json!({ "epoch": &cursor.epoch, "seq": cursor.seq, "rows": [{ "id": "a", "n": 7 }] }));
        let next = set(&pool, &key, 8, None).await.seq.unwrap();
        let patch: String = sqlx::query_scalar("SELECT body FROM corten_outbox WHERE feed = $1 AND seq = $2")
            .bind(&key)
            .bind(i64::try_from(next).unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
        hub.on_message(&key, Message { generation: cursor.epoch.clone(), update: Update::Patch(patch.clone()) });
        let text = first_chunk(feed.live(corten::feed::Since(Some(cursor)))).await;
        assert!(text.contains(&format!("event: patch\nid: {}-{next}\ndata: {patch}\n\n", feed.generation())), "{text}");
        assert!(!text.contains("event: sync") && !text.contains("\"id\":\"old\""), "{text}");
    }
}

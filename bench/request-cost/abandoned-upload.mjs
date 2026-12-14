// Send a fixed-length upload in three pieces. The interim answer shows that the app
// asked for the body; the read witness must then hold the tail behind the first byte.
import { socketEvents } from "./socket-events.mjs";
import { abandonedUpload, CONTINUE } from "./requests.mjs";
import { quietCalls, witnessedQuiet } from "./fin-reply.mjs";
import { instructions } from "./allocations.mjs";

const interim = Buffer.from(CONTINUE);
export const DISCARD_SEQUENCE = "parked-upload-task/v2";
const TASK_POLL = "tokio::runtime::task::raw::poll::";
// The quiet bound's timer and the connection's last write, as `quietCalls` names them.
const ATTRIBUTED = /^(?:corten::h1::timer|(?:<corten::h1::Conn<.+>>|corten::h1::Conn(?:<.+>)?)::write_last)(?:'\d+)?$/;

/** @param {any} sample @param {number} connections */
export function witnessedTask(sample, connections) {
  return witnessedQuiet(sample, connections, true) && sample.polls === 6 * connections &&
    Number.isSafeInteger(sample.serving) && Number.isSafeInteger(sample.instructions) &&
    sample.instructions >= sample.polls && sample.instructions < sample.serving;
}

/** Every caller and callee edge in a callgrind profile, merged by function name, with each
 * function's own cost. A malformed edge refuses the profile.
 * @param {string[]} lines */
function callGraph(lines) {
  /** @type {Map<string, Map<string, { calls: number, cost: number }>>} */
  const out = new Map();
  /** @type {Map<string, Set<string>>} */
  const callers = new Map();
  /** @type {Map<string, number>} */
  const into = new Map();
  /** @type {Map<string, number>} */
  const own = new Map();
  /** @type {string | undefined} */
  let caller;
  for (let at = 0; at < lines.length; at++) {
    const line = /** @type {string} */ (lines[at]);
    if (line.startsWith("fn=")) {
      caller = line.slice(3);
      if (!out.has(caller)) out.set(caller, new Map());
    } else if (line.startsWith("cfn=")) {
      const callee = line.slice(4);
      const calls = /^calls=(\d+) \d+ *$/.exec(lines[at + 1] ?? "")?.[1];
      const cost = /^\d+ (\d+)$/.exec(lines[at + 2] ?? "")?.[1];
      if (caller === undefined || calls === undefined || cost === undefined) throw new Error("upload discard: a malformed call edge");
      const edges = /** @type {Map<string, { calls: number, cost: number }>} */ (out.get(caller));
      const edge = edges.get(callee) ?? { calls: 0, cost: 0 };
      edges.set(callee, { calls: edge.calls + Number(calls), cost: edge.cost + Number(cost) });
      callers.set(callee, (callers.get(callee) ?? new Set()).add(caller));
      into.set(callee, (into.get(callee) ?? 0) + Number(cost));
      at += 2;
    } else if (caller !== undefined) {
      const cost = /^(?:[+-]?\d+|\*) (\d+)$/.exec(line)?.[1];
      if (cost !== undefined) own.set(caller, (own.get(caller) ?? 0) + Number(cost));
    }
  }
  return { out, callers, into, own };
}

/** The functions every call of which this profile places inside `root`'s calls: `root`, then
 * each function whose callers are all in the set already (a call to itself aside). A function
 * also called from elsewhere, or only through a cycle, is not in it.
 * @param {ReturnType<typeof callGraph>} graph @param {string} root */
function within(graph, root) {
  const inside = new Set([root]);
  for (let grew = true; grew;) {
    grew = false;
    for (const name of inside) {
      for (const callee of graph.out.get(name)?.keys() ?? []) {
        if (inside.has(callee)) continue;
        const from = /** @type {Set<string>} */ (graph.callers.get(callee));
        if ([...from].every(caller => caller === callee || inside.has(caller))) {
          inside.add(callee);
          grew = true;
        }
      }
    }
  }
  return inside;
}

// The task's inclusive cost includes its timer and the final 503, not the scheduler
// parking between polls. Require one unambiguous edge, not a sum of matching frames, and
// every timer arm and last write to be made inside that task's polls, by functions whose
// inclusive cost adds up to what they call and do: work moved out of the task refuses.
/** @param {string} profile @param {number} connections */
export function discardTask(profile, connections) {
  const lines = profile.split(/\r?\n/);
  const edges = lines.filter(line => line.startsWith(`cfn=${TASK_POLL}`));
  const [edge] = edges;
  if (!lines.includes("events: Ir") || !lines.includes("thread: 1") || edges.length !== 1 ||
      !edge?.includes("corten::app::OwnConnection>::serve<")) {
    throw new Error("upload discard needs one serving connection task edge");
  }
  const at = lines.indexOf(edge);
  const polls = Number(/^calls=(\d+) \d+ *$/.exec(lines[at + 1] ?? "")?.[1]);
  const cost = Number(/^\d+ (\d+)$/.exec(lines[at + 2] ?? "")?.[1]);
  const graph = callGraph(lines);
  const task = edge.slice(4);
  const inside = within(graph, task);
  for (const [caller, callees] of graph.out) {
    for (const callee of callees.keys()) {
      if (ATTRIBUTED.test(callee) && !inside.has(caller)) {
        throw new Error("upload discard: a timer arm or last write outside the connection task's polls, or shared with other work");
      }
    }
  }
  for (const name of inside) {
    const spent = (graph.own.get(name) ?? 0) + [...(graph.out.get(name)?.values() ?? [])].reduce((sum, { cost }) => sum + cost, 0);
    if (graph.into.get(name) !== spent) throw new Error("upload discard: the connection task's inclusive costs do not add up");
  }
  const sample = { polls, instructions: cost, serving: instructions(profile), ...quietCalls(profile) };
  if (!witnessedTask(sample, connections)) {
    throw new Error(`upload discard: ${polls} task polls, ${sample.armed} timers and ${sample.fired} final writes for ${connections} connections, or invalid inclusive cost`);
  }
  return sample;
}

/** @param {number} port */
export function discardPlan(port) {
  const { head, first, tail } = abandonedUpload(port, true);
  return { head: head.length, first: first.length, tail: tail.length };
}

/** Accept one exact interim answer before sending any upload bytes. Keep the same iterator
 * for the final answer. On a failing boundary, do not send any more of the request.
 * @param {AsyncIterator<Buffer>} stream */
export async function expectContinue(stream) {
  let seen = 0;
  while (seen < interim.length) {
    const { value: bytes, done } = await stream.next();
    if (done || !interim.subarray(seen, seen + bytes.length).equals(bytes)) throw new Error("not one exact 100 Continue before the upload");
    seen += bytes.length;
  }
  return Buffer.from(interim);
}

/** One interim answer after the head, then an isolated app byte, then bounded discard
 * reads up to the cap. Peer EOF must not have been what armed the quiet bound.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {ReturnType<typeof discardPlan> & { connections: number }} plan
 * @param {boolean} [staged] The instruction window holds the head until would-block, and each
 * reply must go in one send that is attempted once: a split or retried send is other work. */
export async function checkDiscardReads(lines, { head, first, tail, connections }, staged = false) {
  const firstEnd = head + first, end = firstEnd + tail;
  /** @type {Map<number, { number: number, received: number, written: number, waited: boolean, sends: number }>} */
  const open = new Map();
  let accepted = 0;
  const fail = (/** @type {string} */ why, /** @type {number} */ number) => new Error(`upload discard trace ${why} on connection ${number}`);
  const finish = (/** @type {NonNullable<ReturnType<typeof open.get>>} */ socket) => {
    if (socket.received !== end || socket.written <= interim.length) throw fail("lacks a complete discard and later reply", socket.number);
  };
  for await (const { event, fd, size, limit } of socketEvents(lines, { overlapping: true })) {
    if (event === "accept") {
      if (++accepted > connections) throw fail("has an extra accept", accepted);
      if (open.has(fd)) throw fail("reused an open socket", accepted);
      open.set(fd, { number: accepted, received: 0, written: 0, waited: false, sends: 0 });
      continue;
    }
    const socket = open.get(fd);
    if (!socket) throw new Error("upload discard trace used a socket it had not accepted");
    const { number, received, written } = socket;
    if (event === "writeAttempt") {
      const at = written < interim.length ? head : end;
      if (received !== at) throw fail(written < interim.length ? "attempted the interim reply before the head" : "attempted the final reply before the cap", number);
      // The first send is the interim reply's, the second the final reply's.
      if (staged && ++socket.sends !== (written < interim.length ? 1 : 2)) {
        throw fail(written < interim.length ? "sent the interim reply in more than one attempt" : "sent the final reply in more than one attempt", number);
      }
    } else if (event === "write") {
      if (staged && written < interim.length && size !== interim.length) throw fail("sent the interim reply in more than one attempt", number);
      socket.written += size;
      if (received === head && socket.written > interim.length) throw fail("wrote more than the interim reply before reading the body", number);
    } else if (event === "receive" || event === "receiveError") {
      if (event === "receiveError" && size !== 11) throw fail("read a fatal socket error during the discard", number);
      if (staged) {
        if (!socket.waited) {
          if (event !== "receiveError") throw fail("did not wait for the head", number);
          socket.waited = true;
          continue;
        }
        const expected = received === 0 ? head : received === head ? first : Math.min(4096, end - received);
        if (event !== "receive" || size !== expected) throw fail("has an unexpected staged read", number);
      }
      // Once discarding, even a would-block read must fit the remaining allowance.
      if (received > head && Number(limit) > Math.min(4096, end - received)) throw fail("read outside the bounded discard", number);
      if (event === "receiveError") continue;
      if (size === 0) {
        if (written <= interim.length) throw fail("saw EOF before the final reply", number);
      } else if (received < head) {
        if ((socket.received += size) > head) throw fail("read across the head cut", number);
      } else if (received === head) {
        if (written !== interim.length || size !== first) throw fail("lacks the separate app-byte read after the interim reply", number);
        socket.received += size;
      } else {
        if (size > Number(limit)) throw fail("read outside the bounded discard", number);
        socket.received += size;
      }
    } else if (event === "close") {
      finish(socket);
      open.delete(fd);
    }
  }
  if (accepted !== connections) throw new Error(`upload discard trace accepted ${accepted} of ${connections} connections`);
  for (const socket of open.values()) {
    finish(socket);
    throw fail("lacks a completed socket close", socket.number);
  }
  return { head, first, tail, connections };
}

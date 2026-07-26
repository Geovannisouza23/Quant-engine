# 0009 — Redis-backed extension of the Inbox Pattern for the two real NATS consumers

## Status

Accepted.

## Context

[0006-consumer-scope.md](0006-consumer-scope.md) documents the `Inbox`
Pattern dedup used by `decision_outcome_received`/`model_approved`: a
`moka::sync::Cache`, bounded and TTL'd, but explicitly per-process — "not
shared between the four binaries" that all run these same two consumers
(`quant-realtime` plus three workers), and it does not survive a
restart. 0006 also flagged both subjects as "proposed contracts... no
publisher for either is confirmed to exist yet on the trading-core
side". trading-core has since built a real publisher for both (see its
own ADR 0011), which makes the moka-only gap a live concern rather than
a theoretical one: with a real cross-service publisher, JetStream will
genuinely fan a single logical event out across all four binaries
pulling from the shared durable consumer, and only per-process dedup to
catch redeliveries.

## Decision

`infrastructure::cache::redis::RedisDedupStore` wraps a
`redis::aio::ConnectionManager` behind one operation,
`try_claim(idempotency_key, ttl) -> bool`, implemented as an atomic
`SET key 1 NX EX ttl`. `Inbox` gains an optional `redis: Option<RedisDedupStore>`
field (`Inbox::with_redis`); `record_if_new` still checks the local
`moka` cache first — no Redis round-trip on the common case of a single
consumer instance with no redelivery — and only consults Redis when
`moka` says "new," to catch the case another of the four binaries (or
this same process after a restart) already claimed it.

Deliberately **not** the same Redis key trading-core's publish-side
`nats-publish:{idempotency_key}` guard claims
(`output.IdempotencyRepository`, scoped `"nats-publish"`): that key is
claimed by trading-core the moment it publishes, before any consumer
ever sees the message — reusing it here would make every single inbound
message read as an immediate duplicate. This crate's `Inbox` uses its
own namespace, `quant-engine:inbox:{idempotency_key}`, checked by the
consumer side only.

Configuration (`config::redis::RedisConfig`, `QUANT_ENGINE__REDIS__URL`/
`QUANT_ENGINE__REDIS__REQUIRED`) follows the exact same
optional-by-default contract as `NatsConfig`/`DatabaseConfig`:
`required = false` by default, an unreachable Redis at startup logs a
warning and runs with `Inbox` falling back to moka-only dedup (today's
pre-existing behavior, unchanged), `required = true` makes it a hard
startup dependency instead — see `app::providers::build_redis_dedup_store`,
which mirrors `build_event_bus`'s same pattern.

## Consequences

- Closes 0006's documented gap specifically for these two consumers:
  dedup now survives a process restart and is shared across all four
  binaries, as long as Redis is reachable.
- A Redis outage after startup degrades exactly one property
  (cross-process/cross-restart dedup) — message processing itself is
  never blocked; `moka` alone still covers the single-process
  redelivery-window case it always has.
- Scoped narrowly to these two consumers, matching 0006's own scope
  discipline — this is not a general-purpose cache or a second event
  bus.

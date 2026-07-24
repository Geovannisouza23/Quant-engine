# 0001 — The `quant.v1` proto redesigns, not extends, trading-core's placeholder

## Status

Accepted.

## Context

trading-core (Go) already ships a placeholder gRPC contract
(`internal/contracts/grpc/quant/quant_engine.proto`) with 2 RPCs and a
3-state `MarketRegime` enum, plus an ADR (trading-core's 0008) granting
this side authority to evolve the contract freely — trading-core treats
it as a stub, not a committed API.

The actual scope this service needs to expose — 15 RPCs across signal
evaluation, feature calculation, regime analysis, model inference,
backtesting, optimization, dataset export, and model metadata — bears
little resemblance to a 2-RPC placeholder.

## Decision

`proto/quant/v1/quant_engine.proto` is a ground-up redesign: 15 RPCs, a
10-state `MarketRegime`, and message shapes that don't attempt
byte-compatibility with the placeholder. This is documented directly in
the `.proto` file's header comment. `trading-core/` is a separate,
already-delivered repository and is never modified by this project —
migrating its client to the new contract is out of scope here.

## Consequences

- trading-core's eventual migration is: copy the new `.proto`, regenerate,
  update the client call sites. No use-case, risk, or execution logic on
  the Go side needs to change — this contract carries no field that
  could be mistaken for a position size, leverage, or execution command
  (enforced by `tests/architecture`).
- Until that migration happens, trading-core's placeholder client (a
  fake/stub, per its own ADR 0008) is what's actually wired into its
  call sites — this repo's contract is not yet load-bearing for
  trading-core in production.

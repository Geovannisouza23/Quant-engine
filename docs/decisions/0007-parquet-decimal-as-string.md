# 0007 — Parquet money columns are `Utf8` strings, not a native Arrow decimal type

## Status

Accepted (diverges from the original plan, which called for
`Decimal128(38,18)`/`Decimal128(38,10)`).

## Context

The plan's stated rationale for using a native Arrow decimal type in
Parquet (rather than the string convention used everywhere else — JSON,
protobuf) was that a Python training pipeline consuming the dataset
would want to do numeric operations directly, and Parquet (unlike JSON/
protobuf) has a native decimal type available.

During implementation, `infrastructure::dataset::parquet_sink::schema()`
was built with `Utf8` columns for every monetary/decimal field instead.

## Decision

Keep `Utf8` columns. Reasons this ended up being the pragmatic choice:
Arrow's `Decimal128` requires a fixed, upfront `(precision, scale)` per
column, chosen once for the whole schema — the values flowing through
`TrainingRecord` span everything from sub-cent funding rates to
five-figure position values, making one global `(precision, scale)`
either lossy for small values or wastefully wide for large ones.
`rust_decimal::Decimal` itself is arbitrary-precision within its 96-bit
mantissa; forcing it into a fixed Arrow decimal shape would have been a
new, dataset-specific precision-loss risk that the string convention
doesn't have.

## Consequences

- A consuming Python pipeline reads these columns as strings and parses
  them (`Decimal(value)` in Python, or `pandas`'s own decimal handling)
  rather than getting native `pyarrow` decimal columns for free — a real
  ergonomic cost relative to the original plan, traded for precision
  safety.
- If a future revision of the dataset schema wants native decimal
  columns, it would need one of: a per-domain fixed `(precision, scale)`
  chosen deliberately per column (not one blanket choice), or accepting
  Arrow's decimal type only for the columns where a safe fixed scale is
  known (e.g. `quality_score`, always `[0,1]`).

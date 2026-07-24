# 0003 — Local filesystem Model Registry MVP

## Status

Accepted.

## Context

`ModelInference` needs a `ModelRegistry` to find and read approved model
artifacts. A real, centralized Model Registry service doesn't exist yet
for this system.

## Decision

`infrastructure::model::registry::LocalFilesystemModelRegistry` is a
real (not fake) adapter over a directory layout:
`{root}/{model_name}/{version}/metadata.json` + the artifact file it
references. `ModelRegistry` (`application::ports::output::model_registry`)
is a proper port specifically so this MVP is swappable for a remote
registry service later without touching `ModelLoader` or any
`ModelInference` provider — only `LocalFilesystemModelRegistry` would be
replaced.

Hash verification, size limits, feature-schema compatibility, and
warm-up all live in `ModelLoader`, not the registry — deliberately, so
the same verification logic applies regardless of where the registry
adapter sources its metadata/artifacts from.

## Consequences

- Deploying this service means placing `metadata.json` + artifact files
  on disk (or a mounted volume) by hand or via an external promotion
  pipeline — there's no API in this crate to write registry state, by
  design (the hard boundary: this crate never promotes a model).
- `docker-compose.yml` mounts a `model-registry` volume shared across
  `quant-realtime` and the three worker services for this reason.

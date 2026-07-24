# Model Inference

This crate never trains or promotes a model. It only *reads* models
that are already `APPROVED`/`CANARY`/`PRODUCTION` in a registry —
`ModelRegistry` (`application::ports::output::model_registry`) has no
write method. Promotion is entirely external.

## Providers (`config::inference::InferenceProvider`)

| Provider | Adapter | Behavior |
|---|---|---|
| `disabled` (default) | `DisabledModel` | Every call fails with `ModelInferenceError::Disabled` — never panics, never fabricates a prediction. |
| `mock` | `InMemoryTestModel` | Deterministic canned output derived from the input `FeatureSet`'s own hash — for local iteration without ONNX Runtime in the loop. |
| `onnx` | `OnnxModel` via `ModelLoader` | Real ONNX Runtime inference (`ort` crate, always compiled in). |
| `remote_grpc` | `RemoteGrpcModel` | Calls an external model-serving system over `ModelInferenceService` (`proto/quant/v1/model_inference.proto` — a separate contract from `QuantEngineService`). |

Every provider implements the same synchronous `ModelInference::predict`
method and is *always* called through `TaskExecutor::run_blocking` by
the caller (`EvaluateModelUseCase`) — never directly on a reactor
thread. This is what makes `RemoteGrpcModel`'s internal
`Handle::current().block_on(...)` safe: it only ever runs on a
`spawn_blocking` thread.

## `ModelLoader`'s 10-step load algorithm (`onnx` provider)

`infrastructure::model::loader::ModelLoader::load(model_name, stage)`:

1. `registry.find_active(model_name, stage)` — state-filtered lookup.
2. Reject if `metadata.retired`.
3. Reject if `metadata.feature_schema_version` isn't in the configured
   `FeatureSchemaRegistry`.
4. `registry.read_artifact(&metadata)`.
5. Reject if the artifact exceeds `inference.model_max_artifact_size_bytes`.
6. Compute SHA-256 and reject on mismatch against `metadata.artifact_sha256`.
7. `OnnxModel::from_bytes` — construct the ONNX Runtime session.
8. `model.warm_up(inference.warmup_iterations)`.
9. On any failure in steps 1–8, nothing changes — the previously-serving
   model (if any) keeps serving.
10. On full success, atomically swap the new model into the serving path
    via `arc_swap::ArcSwap` — zero downtime, no in-flight `predict` call
    ever sees a half-swapped state.

Every rejection path above is covered by `tests/model` against a real
filesystem-backed `LocalFilesystemModelRegistry` (using deliberately
invalid/oversized/hash-mismatched fixtures — no real `.onnx` file is
needed to prove these paths fail cleanly). A *successful* load (through
step 7's real `ort::Session::builder()...commit_from_memory`) needs a
real, valid `.onnx` file, which no test in this repo currently provides
— see `docs/architecture.md`'s known gaps.

## Registry MVP (`LocalFilesystemModelRegistry`)

`{root}/{model_name}/{version}/metadata.json` (+ the artifact file it
references, typically `model.onnx`). `ModelRegistry` is a port
specifically so this local-filesystem MVP can be swapped for a real
remote Model Registry service later without touching `ModelLoader` or
any `ModelInference` provider — see
`docs/decisions/0003-model-registry-mvp.md`.

## `ReloadApprovedModel` vs. the actual hot-swap

The RPC validates the requested stage against the registry (state, hash,
retirement) and reports success/failure — it does not itself call
`ModelLoader::load`. The actual atomic swap into the serving path is
`ModelLoader`'s job, constructed once at startup by
`app::providers::build_model_inference`. Wiring `ReloadApprovedModel` to
trigger a real hot-swap (rather than just validating) is a known,
tracked gap.

## Failure policy

`config::inference::InferenceFailurePolicy` (`fail_open_to_deterministic`
by default) documents the intended behavior when inference is
unavailable — `app::providers::build_model_inference` follows it by
falling back to `DisabledModel` (logging a warning) rather than failing
the whole process to start, for every provider except a successfully-
validated `onnx`/`remote_grpc` configuration.

# 0004 — `ort` (ONNX Runtime bindings) as an always-compiled dependency

## Status

Accepted, with a documented risk.

## Context

The spec called for ONNX Runtime inference to be "always active," not
feature-gated. The `ort` crate is, as of writing, still on its `2.0.0-rc.*`
pre-release line — it has never shipped a `2.0.0` stable release. Pinning
to a release candidate is a real supply-chain risk (breaking changes in
a future rc, or the crate stalling).

`ort`'s `download-binaries` feature fetches prebuilt ONNX Runtime
binaries from pyke's CDN during `cargo build`/`cargo check`, which
avoids requiring a system-installed `onnxruntime` — this was the
deciding factor that made "always active" and "compiles out of the box"
not conflict.

## Decision

Depend on `ort = "=2.0.0-rc.12"` (exact-pinned, not a caret range) with
`default-features = false, features = ["std", "ndarray", "tracing",
"download-binaries", "tls-rustls", "copy-dylibs", "api-24"]`.
`tls-rustls` specifically to avoid pulling in system OpenSSL via
`ureq`/`native-tls` (confirmed via `cargo tree -i openssl-sys` during
development — the default `tls-native` feature chain required OpenSSL
headers this build environment didn't have).

## Consequences

- Every `cargo build`/`cargo check` needs outbound HTTPS access (to
  pyke's CDN) the first time, cached afterward at
  `~/.cache/ort.pyke.io/...` — CI must not block egress to that host.
  `.github/workflows/ci.yml` caches this directory across runs for that
  reason.
- The exact pin means dependency updates for `ort` are a manual,
  deliberate action, not something `cargo update` does implicitly —
  intentional, given the rc-only status.
- The runtime container must be glibc (Debian, not Alpine/musl) because
  the prebuilt binaries `download-binaries` fetches don't cover musl
  targets — see the `Dockerfile`.

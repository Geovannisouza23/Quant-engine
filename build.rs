//! Compiles the `proto/` tree into Rust via tonic-prost-build.
//!
//! `protoc` is not assumed to be installed on the build host (it wasn't on
//! the machine this project was built on) — `protoc-bin-vendored` supplies
//! a pinned protoc binary so `cargo build`/`cargo check` work out of the box.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let protoc_path = protoc_bin_vendored::protoc_bin_path()?;
    // SAFETY: build scripts are single-threaded at this point in the build
    // graph; no other code observes the process environment concurrently.
    unsafe {
        std::env::set_var("PROTOC", protoc_path);
    }

    let proto_files = [
        "proto/quant/v1/quant_engine.proto",
        "proto/quant/v1/model_inference.proto",
    ];
    for proto_file in &proto_files {
        println!("cargo:rerun-if-changed={proto_file}");
    }

    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR")?);
    tonic_prost_build::configure()
        .build_server(true)
        .build_client(true)
        // Consumed by `interfaces::grpc::server` to serve gRPC
        // reflection (`grpcurl -plaintext` without a local `.proto`
        // copy) — see docs/grpc-contract.md.
        .file_descriptor_set_path(out_dir.join("quant_v1_descriptor.bin"))
        .compile_protos(&proto_files, &["proto"])?;

    Ok(())
}

//! The only module in this crate allowed to reference generated
//! prost/tonic types by their raw names. Everything downstream
//! (`interfaces::grpc`) converts through `application::mapper` — the
//! domain never sees these types at all.

tonic::include_proto!("quant.v1");

pub mod client;
pub mod consumer;
pub mod jetstream;
pub mod mapper;
pub mod publisher;

pub use client::{NatsClientError, connect};
pub use consumer::{Inbox, run_consumer};
pub use jetstream::{JetStreamError, get_or_create_consumer, get_or_create_stream};
pub use mapper::{AggregateVersionTracker, VersionCheck};
pub use publisher::NatsEventBus;

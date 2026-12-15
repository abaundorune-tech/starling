//! Isolated NetherNet experiment, not a Minecraft Bedrock client.
//!
//! There is deliberately no public dial function yet: server identity trust,
//! account-bound client identity, packet batching, and app lifecycle policy must
//! be integrated first. The loopback test exercises the transport on localhost.

//! The versioned application envelope for current Chronicle snapshots.
use anyhow::{ensure, Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const FORMAT: &str = "symbiote-ecosystem";
const VERSION: u32 = 2;

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize)]
struct EnvelopeRef<'a, T> {
    format: &'static str,
    version: u32,
    state: &'a T,
}

#[derive(Deserialize)]
struct StateEnvelope<T> {
    state: T,
}

pub fn encode<T: Serialize>(state: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(&EnvelopeRef {
        format: FORMAT,
        version: VERSION,
        state,
    })
    .context("encode Chronicle ecosystem")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    // The first pass skips the state; unknown versions never instantiate today's state type.
    let header: Header = serde_json::from_slice(bytes).context("read Chronicle envelope")?;
    ensure!(header.format == FORMAT, "not a Symbiote ecosystem archive");
    ensure!(
        header.version == VERSION,
        "unsupported Chronicle schema {}",
        header.version
    );
    let snapshot: StateEnvelope<T> =
        serde_json::from_slice(bytes).context("decode Chronicle state")?;
    Ok(snapshot.state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_current_payload_and_rejects_undocumented_versions() {
        assert_eq!(decode::<u64>(&encode(&42u64).unwrap()).unwrap(), 42);
        for invalid in [
            &br#"{"format":"symbiote-ecosystem","version":3,"state":42}"#[..],
            &br#"{"format":"other","version":2,"state":42}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":2}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":2,"state":"not a seed"}"#[..],
        ] {
            assert!(decode::<u64>(invalid).is_err());
        }
    }
}

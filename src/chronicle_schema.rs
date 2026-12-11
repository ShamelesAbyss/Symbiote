//! The versioned application envelope for current Chronicle snapshots.
use anyhow::{ensure, Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const FORMAT: &str = "symbiote-ecosystem";
const BASE_VERSION: u32 = 2;
const MORPHOLOGY_VERSION: u32 = 3;
const SYMBIOSIS_VERSION: u32 = 4;
const CATHEDRAL_VERSION: u32 = 5;
const GAIA_VERSION: u32 = 6;

pub(crate) trait ArchiveState {
    fn has_morphology(&self) -> bool;
    fn has_gaia(&self) -> bool {
        false
    }
    fn has_cathedral(&self) -> bool {
        false
    }
    fn has_symbiosis(&self) -> bool {
        false
    }
}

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

pub(crate) fn encode<T: Serialize + ArchiveState>(state: &T) -> Result<Vec<u8>> {
    serde_json::to_vec(&EnvelopeRef {
        format: FORMAT,
        version: if state.has_gaia() {
            GAIA_VERSION
        } else if state.has_cathedral() {
            CATHEDRAL_VERSION
        } else if state.has_symbiosis() {
            SYMBIOSIS_VERSION
        } else if state.has_morphology() {
            MORPHOLOGY_VERSION
        } else {
            BASE_VERSION
        },
        state,
    })
    .context("encode Chronicle ecosystem")
}

pub(crate) fn decode<T: DeserializeOwned + ArchiveState>(bytes: &[u8]) -> Result<T> {
    // The first pass skips the state; unknown versions never instantiate today's state type.
    let header: Header = serde_json::from_slice(bytes).context("read Chronicle envelope")?;
    ensure!(header.format == FORMAT, "not a Symbiote ecosystem archive");
    ensure!(
        matches!(
            header.version,
            BASE_VERSION
                | MORPHOLOGY_VERSION
                | SYMBIOSIS_VERSION
                | CATHEDRAL_VERSION
                | GAIA_VERSION
        ),
        "unsupported Chronicle schema {}",
        header.version
    );
    let snapshot: StateEnvelope<T> =
        serde_json::from_slice(bytes).context("decode Chronicle state")?;
    ensure!(
        snapshot.state.has_gaia() == (header.version == GAIA_VERSION),
        "Chronicle Gaia payload does not match its schema version"
    );
    ensure!(
        match header.version {
            BASE_VERSION =>
                !snapshot.state.has_morphology()
                    && !snapshot.state.has_symbiosis()
                    && !snapshot.state.has_cathedral(),
            MORPHOLOGY_VERSION =>
                snapshot.state.has_morphology()
                    && !snapshot.state.has_symbiosis()
                    && !snapshot.state.has_cathedral(),
            SYMBIOSIS_VERSION => snapshot.state.has_symbiosis() && !snapshot.state.has_cathedral(),
            CATHEDRAL_VERSION => snapshot.state.has_cathedral() && snapshot.state.has_morphology(),
            GAIA_VERSION => !snapshot.state.has_cathedral() || snapshot.state.has_morphology(),
            _ => false,
        },
        "Chronicle experimental payload does not match its schema version"
    );
    Ok(snapshot.state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Fixture {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        morphology: Option<u64>,
    }

    impl ArchiveState for Fixture {
        fn has_morphology(&self) -> bool {
            self.morphology.is_some()
        }
    }

    #[test]
    fn accepts_only_documented_version_payload_pairs() {
        for fixture in [
            Fixture { morphology: None },
            Fixture {
                morphology: Some(42),
            },
        ] {
            assert_eq!(
                decode::<Fixture>(&encode(&fixture).unwrap()).unwrap(),
                fixture
            );
        }
        for invalid in [
            &br#"{"format":"symbiote-ecosystem","version":7,"state":{}}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":6,"state":{}}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":5,"state":{}}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":4,"state":{}}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":3,"state":{}}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":3,"state":{"morphology":null}}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":2,"state":{"morphology":42}}"#[..],
            &br#"{"format":"other","version":2,"state":{}}"#[..],
            &br#"{"format":"symbiote-ecosystem","version":2}"#[..],
        ] {
            assert!(decode::<Fixture>(invalid).is_err());
        }
    }
}

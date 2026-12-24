//! Where the weights of a network come from: inside the program, or a folder of the user when it was built without them.

use super::Network;
use crate::{Code, Error, Result};
use std::{env, fs, path::PathBuf, sync::OnceLock};

include!("hash.rs");

/// How to get the networks after installing a build without them.
pub const INSTALL_NETWORKS: &str = "run install.sh --networks, or extract charify-networks.tar.gz of the same release in that folder";

pub struct Stored {
    pub name: &'static str,
    /// Channels of the input.
    pub inputs: usize,
    /// Written by `build.rs`.
    pub hash: &'static str,
    pub inside: Option<&'static [u8]>,
    pub ready: OnceLock<Network>,
}

macro_rules! stored {
    ($name:literal, $inputs:literal) => {
        crate::networks::stored::Stored {
            name: $name,
            inputs: $inputs,
            hash: env!(concat!("CHARIFY_NETWORK_", $name)),
            #[cfg(feature = "networks")]
            inside: Some(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/assets/networks/",
                $name,
                ".net"
            ))),
            #[cfg(not(feature = "networks"))]
            inside: None,
            ready: std::sync::OnceLock::new(),
        }
    };
}
pub(super) use stored;

impl Stored {
    /// Returns the network, read on the first use. A failure is not kept, so a file that arrives later is found.
    pub fn get(&self) -> Result<&Network> {
        if let Some(network) = self.ready.get() {
            return Ok(network);
        }
        let network = match self.inside {
            Some(file) => Network::read(file, self.inputs),
            None => Network::read(&self.installed()?, self.inputs),
        };
        Ok(self.ready.get_or_init(|| network))
    }

    fn installed(&self) -> Result<Vec<u8>> {
        let missing = |why: String| {
            let message = format!(
                "this build comes without the neural networks, and {why}; {INSTALL_NETWORKS}"
            );
            Error::new(Code::NetworkMissing, message)
        };
        let dir = networks_dir()
            .ok_or_else(|| missing("no folder is known; set CHARIFY_NETWORKS_DIR".into()))?;
        let path = dir.join(format!("{}.net", self.name));
        let file = fs::read(&path)
            .map_err(|e| missing(format!("{} could not be read: {e}", path.display())))?;
        // only the exact file that this version knows is ever read as steps and weights
        if hash(&file).to_string() != self.hash {
            let path = path.display();
            return Err(missing(format!(
                "{path} is damaged or from another version"
            )));
        }
        Ok(file)
    }
}

/// Returns the folder where a build without the neural networks looks for them.
///
/// It is `CHARIFY_NETWORKS_DIR`, or `charify/networks` in the data folder of the user.
pub fn networks_dir() -> Option<PathBuf> {
    let var = |name| {
        env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    var("CHARIFY_NETWORKS_DIR").or_else(|| {
        let data = match cfg!(windows) {
            true => var("LOCALAPPDATA"),
            false => var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share"))),
        };
        Some(data?.join("charify").join("networks"))
    })
}

/// Returns the names of the neural networks that cannot be used, for lack of a good file.
pub fn missing_networks() -> Vec<&'static str> {
    let all = [
        &super::u2net::NETWORK,
        &super::teed::NETWORK,
        &super::deepaa::NETWORK,
    ];
    let missing = all.into_iter().filter(|n| n.get().is_err());
    missing.map(|n| n.name).collect()
}

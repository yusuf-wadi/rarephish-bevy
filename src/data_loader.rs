//! Loads data-driven tables (`assets/data/*.ron`) into typed resources at startup.
//!
//! The file on disk wins so balance can be tweaked without recompiling. If it
//! can't be found or doesn't parse, we warn and fall back to the copy embedded
//! at build time, so the game always starts.

use std::path::PathBuf;
use bevy::prelude::*;
use serde::Deserialize;
use crate::components::FishPart;

const FISH_PARTS_PATH: &str = "data/fish_parts.ron";
const EMBEDDED_FISH_PARTS: &str = include_str!("../assets/data/fish_parts.ron");

/// Every option for every fish slot.
#[derive(Resource, Deserialize, Debug, Clone)]
pub struct PartCatalog {
    pub auras: Vec<FishPart>,
    pub tech_mods: Vec<FishPart>,
    pub species: Vec<FishPart>,
    pub tails: Vec<FishPart>,
}

impl PartCatalog {
    pub fn parse(text: &str) -> Result<Self, String> {
        let catalog: PartCatalog = ron::from_str(text).map_err(|e| e.to_string())?;
        catalog.validate()?;
        Ok(catalog)
    }

    fn validate(&self) -> Result<(), String> {
        for (slot, parts) in self.slots() {
            if parts.is_empty() {
                return Err(format!("slot `{slot}` has no parts"));
            }
            if parts.iter().all(|p| p.weight == 0) {
                return Err(format!("slot `{slot}` has only zero-weight parts"));
            }
            let mut seen = std::collections::HashSet::new();
            for p in parts {
                if !seen.insert(&p.id) {
                    return Err(format!("slot `{slot}` has duplicate id `{}`", p.id));
                }
            }
        }
        Ok(())
    }

    pub fn slots(&self) -> [(&'static str, &Vec<FishPart>); 4] {
        [
            ("auras", &self.auras),
            ("tech_mods", &self.tech_mods),
            ("species", &self.species),
            ("tails", &self.tails),
        ]
    }

    /// How many distinct fish this catalog can produce.
    pub fn combination_count(&self) -> usize {
        self.slots().iter().map(|(_, p)| p.len()).product()
    }

    pub fn embedded() -> Self {
        Self::parse(EMBEDDED_FISH_PARTS).expect("embedded fish_parts.ron must be valid")
    }
}

/// Same lookup order Bevy uses for its asset folder.
fn asset_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for var in ["BEVY_ASSET_ROOT", "CARGO_MANIFEST_DIR"] {
        if let Ok(dir) = std::env::var(var) {
            roots.push(PathBuf::from(dir).join("assets"));
        }
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        roots.push(dir.join("assets"));
    }
    roots.push(PathBuf::from("assets"));
    roots
}

fn load_part_catalog() -> PartCatalog {
    for root in asset_roots() {
        let path = root.join(FISH_PARTS_PATH);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        match PartCatalog::parse(&text) {
            Ok(catalog) => {
                info!("Loaded fish parts from {}", path.display());
                return catalog;
            }
            Err(err) => {
                warn!("{} is invalid ({err}); using built-in fish parts", path.display());
                return PartCatalog::embedded();
            }
        }
    }
    warn!("{FISH_PARTS_PATH} not found; using built-in fish parts");
    PartCatalog::embedded()
}

pub struct DataLoaderPlugin;

impl Plugin for DataLoaderPlugin {
    fn build(&self, app: &mut App) {
        // Inserted at build time (not in a Startup system) so every system can rely on it.
        app.insert_resource(load_part_catalog());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_catalog_parses_with_at_least_four_parts_per_slot() {
        let c = PartCatalog::embedded();
        for (slot, parts) in c.slots() {
            assert!(parts.len() >= 4, "{slot} has {} parts", parts.len());
        }
        assert!(c.combination_count() >= 256);
    }

    #[test]
    fn rejects_empty_slot() {
        let bad = "(auras: [], tech_mods: [], species: [], tails: [])";
        assert!(PartCatalog::parse(bad).is_err());
    }
}

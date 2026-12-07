//! Camadas do doctor, da análise e da pauta: cada uma depende só de `base` e fala com as outras pela função pública do `mod.rs`.
pub(crate) mod analysis;
pub(crate) mod contract;
pub(crate) mod devsync;
pub(crate) mod doctor;
pub(crate) mod flow;
pub(crate) mod install;
pub(crate) mod newproject;
pub(crate) mod plugin;
pub(crate) mod private;
pub(crate) mod radar;
pub(crate) mod registry;
pub(crate) mod scan;
pub(crate) mod setup;

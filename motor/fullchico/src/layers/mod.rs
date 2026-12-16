//! Camadas: cada uma depende só de `base` e fala com as outras pela função pública do `mod.rs`.
pub(crate) mod analysis;
pub(crate) mod devsync;
pub(crate) mod doctor;
pub(crate) mod private;
pub(crate) mod registry;

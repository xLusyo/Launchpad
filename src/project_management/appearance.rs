use super::Kind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Deserialize, Serialize, sqlx::FromRow)]
pub struct SpaceAppearance {
    #[sqlx(rename = "space_icon")]
    pub(super) icon: Option<SpaceIcon>,
    #[sqlx(rename = "space_color")]
    pub(super) color: Option<SpaceColor>,
}

impl SpaceAppearance {
    pub(super) fn validate(&self, kind: Kind) -> Result<(), String> {
        if kind != Kind::Space && (self.icon.is_some() || self.color.is_some()) {
            return Err("Only spaces can have a custom icon or color.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub(super) enum SpaceIcon {
    Box,
    Layers,
    Orbit,
    Hexagon,
    Component,
    Shapes,
    Briefcase,
    House,
    Code,
    Palette,
    Rocket,
    Globe,
    Book,
    Graduation,
    Heart,
    Music,
    Coffee,
    Target,
}

#[derive(Debug, Deserialize, PartialEq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub(super) enum SpaceColor {
    Green,
    Blue,
    Purple,
    Orange,
    Indigo,
    Pink,
    Red,
    Cyan,
    Lime,
    Slate,
}

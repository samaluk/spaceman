//! `[settings.gaps]` and the `[[displays]]` entries that override it on one display
//! (`[labs] per_display_gaps`, #359).

use serde::Deserialize;

use crate::{
    DisplaySelector,
    spacing::{Spacing, SpacingKey, check_outer},
};

/// A gaps table, read wide so out-of-range values get a clear message.
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawGaps {
    inner: Option<i64>,
    outer: Option<i64>,
    top: Option<i64>,
    bottom: Option<i64>,
    left: Option<i64>,
    right: Option<i64>,
}

impl RawGaps {
    /// `base` with this table's keys on top. Its `outer` covers every edge the table leaves out;
    /// without one, those edges keep `base`'s padding.
    pub(super) fn over(&self, base: Spacing) -> Result<Spacing, String> {
        let mut spacing = match self.outer {
            Some(outer) => base.with_edges(check_outer(outer)?),
            None => base,
        };
        for (key, value) in [
            (SpacingKey::Inner, self.inner),
            (SpacingKey::Top, self.top),
            (SpacingKey::Bottom, self.bottom),
            (SpacingKey::Left, self.left),
            (SpacingKey::Right, self.right),
        ] {
            if let Some(value) = value {
                key.set(&mut spacing, key.check(value)?);
            }
        }
        Ok(spacing)
    }
}

/// One `[[displays]]` entry: a display, picked as `[[workspaces]] monitor` picks one, and the
/// gaps it has of its own.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawDisplay {
    monitor: String,
    #[serde(default)]
    gaps: RawGaps,
}

/// The spacing of every display: one default, and the displays with gaps of their own.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DisplaySpacing {
    default: Spacing,
    /// Each entry's spacing with the default already filled in for the keys it leaves out.
    displays: Vec<(DisplaySelector, Spacing)>,
}

impl DisplaySpacing {
    /// Checks every entry whether or not the Lab is on, so a bad value is reported when it is
    /// written, and keeps them only while it is.
    pub(super) fn parse(
        default: Spacing,
        raw: &[RawDisplay],
        enabled: bool,
    ) -> Result<Self, String> {
        let mut displays: Vec<(DisplaySelector, Spacing)> = Vec::with_capacity(raw.len());
        for RawDisplay { monitor, gaps } in raw {
            if monitor.trim().is_empty() {
                return Err("displays monitor cannot be empty".into());
            }
            let selector = DisplaySelector::parse(monitor);
            if displays.iter().any(|(existing, _)| *existing == selector) {
                return Err(format!("display {monitor:?} is configured more than once"));
            }
            let spacing = gaps.over(default).map_err(|error| {
                let error = error.strip_prefix("settings.").unwrap_or(&error);
                format!("display {monitor:?}: {error}")
            })?;
            displays.push((selector, spacing));
        }
        if !enabled {
            displays.clear();
        }
        Ok(Self { default, displays })
    }

    /// The spacing of a display without gaps of its own.
    #[must_use]
    pub const fn default_spacing(&self) -> Spacing {
        self.default
    }

    /// Whether no display has any spacing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.default.is_none() && self.displays.iter().all(|(_, spacing)| spacing.is_none())
    }

    /// Whether some display has gaps of its own, so its spacing depends on what is connected.
    #[must_use]
    pub const fn varies(&self) -> bool {
        !self.displays.is_empty()
    }

    /// The spacing of the connected display whose usable frame is `output`. When several entries
    /// name that display, its ID beats its name, which beats `main` or `secondary`; the winning
    /// entry alone applies, over the default.
    #[cfg(target_os = "macos")]
    #[must_use]
    pub fn on(&self, outputs: &crate::macos::DisplayOutputs, output: crate::Rect) -> Spacing {
        self.displays
            .iter()
            .filter_map(|(selector, spacing)| {
                let display = outputs.resolve_exact(selector)?;
                let specificity = match selector {
                    DisplaySelector::Main | DisplaySelector::Secondary => 0,
                    DisplaySelector::Preferred(value) if *value != display.id => 1,
                    DisplaySelector::Preferred(_) => 2,
                };
                (display.frame == output).then_some((specificity, *spacing))
            })
            .max_by_key(|(specificity, _)| *specificity)
            .map_or(self.default, |(_, spacing)| spacing)
    }
}

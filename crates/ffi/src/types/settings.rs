#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct SettingsItem {
    pub auto_refresh_hours: i64,
}

impl SettingsItem {
    pub fn from_auto_refresh_hours(hours: u32) -> Self {
        Self {
            auto_refresh_hours: i64::from(hours),
        }
    }
}

impl From<u32> for SettingsItem {
    fn from(hours: u32) -> Self {
        Self::from_auto_refresh_hours(hours)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_auto_refresh_hours() {
        assert_eq!(
            SettingsItem::from(24_u32),
            SettingsItem {
                auto_refresh_hours: 24
            }
        );
    }
}

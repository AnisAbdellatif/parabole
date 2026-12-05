#[derive(uniffi::Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    AndroidTv,
    FireTv,
    AppleTv,
    AndroidPhone,
    Ios,
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct CoreConfig {
    pub data_dir: String,
    pub cache_dir: String,
    pub platform: Platform,
    pub app_version: String,
}

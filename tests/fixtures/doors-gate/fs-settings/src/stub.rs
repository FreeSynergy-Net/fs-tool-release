//! Stub of the real module, same paths.
//!
//! Pattern: none (test fixture).

pub mod ports {
    pub trait SettingsStore {
        fn write(&self);
        fn clear(&self);
        fn update_index(&self);
    }
    pub trait InstanceStore: SettingsStore {
        fn write_instance(&self);
        fn write_lock(&self);
    }
    pub trait ProfileRecords {
        fn put(&self);
        fn remove(&self);
        fn set_lock(&self);
    }
}
pub mod doors {
    pub struct Settings;
    impl Settings {
        pub fn save(&self) {}
        pub fn create_profile(&self) {}
        pub fn switch_profile(&self) {}
        pub fn rename_profile(&self) {}
        pub fn delete_profile(&self) {}
    }
    pub struct Admin;
    impl Admin {
        pub fn set_default(&self) {}
        pub fn lock(&self) {}
        pub fn unlock(&self) {}
    }
    pub struct Surface;
    impl Surface {
        pub fn own() -> Self {
            Self
        }
        pub fn of(_who: &fs_interfaces::module::Context) -> Self {
            Self
        }
        pub fn save(&self) {}
    }
}

//! Pattern: Value object (the rowed tags and commits of the REAL `data/expected-additions.toml`: the constants and the table `WANTED` the test file
//! `real_additions.rs` compares the file with; split out because a test file stays under 300 lines).

pub const REGISTRY: &str = "FreeSynergy-Net/fs-core-registry";
pub const OBJECT: &str = "FreeSynergy-Net/fs-core-objects";
pub const REGISTRY_SHA: &str = "edc37e207f784be15730e4f4228a4448ed04272d";
pub const REGISTRY_SHA_3: &str = "307b57b0a4090f218ca22a9abd70c81dca482e3b";
pub const REGISTRY_SHA_4: &str = "d17fbc62628d60e324f668cc704035f4ab375ca7";
pub const REGISTRY_SHA_5: &str = "c63f3e3b4cedf1109c5e34bdfa645d318db02b76";
pub const REGISTRY_SHA_6: &str = "ade44def1f3b5620f163f2151e55998912a65f2a";
pub const V6: &str = "v0.6.0";
pub const OBJECT_SHA: &str = "fc7c33b9db9a38c87f7929a5646581e46def2c17";
/// The 0.10.0 release of fs-object and fs-objects: the same repo as 0.9.0 (the plural name), tag commit 057f1307.
pub const OBJECT10: &str = "FreeSynergy-Net/fs-core-objects";
pub const OBJECT10_SHA: &str = "057f1307a04087828d250832e2c181ed870f76ea";
pub const CONNECTION_ROOT: &str = "FreeSynergy-Net/fs-core-connections";
pub const CONNECTION_ROOT_SHA: &str = "8a504ead0468584eb19ec513e2be5acdb3d15e13";
pub const RASTER: &str = "FreeSynergy-Net/fs-object-raster";
pub const RASTER_SHA: &str = "2f92ca2d74e3fdd9d71827547db44b84939dd159";
pub const STYLESHEET: &str = "FreeSynergy-Net/fs-object-stylesheet";
pub const GIT: &str = "FreeSynergy-Net/fs-module-git";
pub const TUF: &str = "FreeSynergy-Net/fs-format-tuf";
pub const TUF_SHA: &str = "cc58828948a8bdbc256b9b5cbf641f4d1709e4ab";
pub const PATH: &str = "FreeSynergy-Net/fs-object-path";
pub const PATH_SHA: &str = "185770b9370ca611efc140e01757e964cc5d68f4";
pub const GIT_SHA: &str = "d27f24dd0c3e7cdc88ecc84121c1e401978a5f02";
pub const GIT_SHA_4: &str = "52597f9057687787358407f4d044e2d7a534d2d7";
pub const STYLESHEET_SHA: &str = "a1a66297af719d0b29043d283aaddb740ad48274";

mod refs;
mod wanted;
pub use wanted::WANTED;

//! Pattern: Value object (the rowed tags and commits of the REAL `data/expected-additions.toml`: the constants and the table `WANTED` the test file
//! `real_additions.rs` compares the file with; split out because a test file stays under 300 lines).

pub const REGISTRY: &str = "FreeSynergy-Net/fs-core-registry";
pub const OBJECT: &str = "FreeSynergy-Net/fs-core-objects";
pub const REGISTRY_SHA: &str = "edc37e207f784be15730e4f4228a4448ed04272d";
pub const REGISTRY_SHA_3: &str = "307b57b0a4090f218ca22a9abd70c81dca482e3b";
pub const REGISTRY_SHA_4: &str = "d17fbc62628d60e324f668cc704035f4ab375ca7";
pub const OBJECT_SHA: &str = "fc7c33b9db9a38c87f7929a5646581e46def2c17";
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

/// The attested entries that must be in the file: crate, version, repo, tag, commit.
pub const WANTED: [(&str, &str, &str, &str, &str); 56] = [
    ("fs-core-code", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-command", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    (
        "fs-core-registry",
        "0.2.0",
        REGISTRY,
        "v0.2.0",
        REGISTRY_SHA,
    ),
    ("fs-core-time", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-value", "0.2.0", REGISTRY, "v0.2.0", REGISTRY_SHA),
    ("fs-core-code", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    (
        "fs-core-command",
        "0.3.0",
        REGISTRY,
        "v0.3.0",
        REGISTRY_SHA_3,
    ),
    (
        "fs-core-registry",
        "0.3.0",
        REGISTRY,
        "v0.3.0",
        REGISTRY_SHA_3,
    ),
    ("fs-core-time", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    ("fs-core-value", "0.3.0", REGISTRY, "v0.3.0", REGISTRY_SHA_3),
    ("fs-core-code", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    (
        "fs-core-command",
        "0.4.0",
        REGISTRY,
        "v0.4.0",
        REGISTRY_SHA_4,
    ),
    (
        "fs-core-registry",
        "0.4.0",
        REGISTRY,
        "v0.4.0",
        REGISTRY_SHA_4,
    ),
    ("fs-core-time", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    ("fs-core-value", "0.4.0", REGISTRY, "v0.4.0", REGISTRY_SHA_4),
    ("fs-core-object-text", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    (
        "fs-core-object-text-icu",
        "0.9.0",
        OBJECT,
        "v0.9.0",
        OBJECT_SHA,
    ),
    ("fs-object", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    ("fs-objects", "0.9.0", OBJECT, "v0.9.0", OBJECT_SHA),
    (
        "fs-connection-contract",
        "0.1.0",
        CONNECTION_ROOT,
        "v0.1.0",
        CONNECTION_ROOT_SHA,
    ),
    ("fs-object-raster", "0.1.0", RASTER, "v0.1.0", RASTER_SHA),
    (
        "fs-object-stylesheet",
        "0.1.0",
        STYLESHEET,
        "v0.1.0",
        STYLESHEET_SHA,
    ),
    ("fs-module-git", "0.2.0", GIT, "v0.2.0", GIT_SHA),
    ("fs-git-service", "0.2.0", GIT, "v0.2.0", GIT_SHA),
    ("fs-module-git", "0.4.0", GIT, "v0.4.0", GIT_SHA_4),
    ("fs-git-service", "0.4.0", GIT, "v0.4.0", GIT_SHA_4),
    (
        "fs-git-credential-helper",
        "0.4.0",
        GIT,
        "v0.4.0",
        GIT_SHA_4,
    ),
    ("fs-format-tuf", "0.1.1", TUF, "v0.1.1", TUF_SHA),
    ("fs-object-path", "0.1.0", PATH, "v0.1.0", PATH_SHA),
    (
        "fs-object-shortcut",
        "0.1.0",
        "FreeSynergy-Net/fs-object-shortcut",
        "v0.1.0",
        "ba33caf3d168e0e00a60d12bba0ccd3564dae12f",
    ),
    (
        "fs-format-toml",
        "0.1.0",
        "FreeSynergy-Net/fs-format-toml",
        "v0.1.0",
        "e72dd54886bf0a5a437342bc2796592b9cf95661",
    ),
    (
        "fs-format-css",
        "0.1.1",
        "FreeSynergy-Net/fs-format-css",
        "v0.1.1",
        "d21054f817115745c7cd4bd77d654d7ee781ac29",
    ),
    (
        "fs-core-format",
        "0.1.0",
        "FreeSynergy-Net/fs-core-format",
        "v0.1.0",
        "6f52961fd1187a9b544e5880efe5cf0957b9d8b5",
    ),
    (
        "fs-core-characters",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-code",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-command",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-registry",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-time",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-core-value",
        "0.5.0",
        "FreeSynergy-Net/fs-core-registry",
        "v0.5.0",
        "c63f3e3b4cedf1109c5e34bdfa645d318db02b76",
    ),
    (
        "fs-format-targz",
        "0.0.4",
        "FreeSynergy-Net/fs-format-targz",
        "v0.0.4",
        "19662e05e9186ef926d122973841d89d198dda6c",
    ),
    (
        "fs-core-connections",
        "0.2.0",
        "FreeSynergy-Net/fs-core-connections",
        "v0.2.0",
        "080436a5da544b37438ef8200f839c874829b43b",
    ),
    (
        "fs-core-connections",
        "0.3.0",
        "FreeSynergy-Net/fs-core-connections",
        "v0.3.0",
        "53e3f1968bba96cf1edf2d14d43fcbea38a052d6",
    ),
    (
        "fs-core-operators",
        "0.1.0",
        "FreeSynergy-Net/fs-core-operators",
        "v0.1.0",
        "aa1dc9dd01664371f2e1244bff85748dd6cd2fde",
    ),
    (
        "fs-core-os",
        "0.1.1",
        "FreeSynergy-Net/fs-core-os",
        "v0.1.1",
        "5b3e8bef44be94efbee33d71913afd8b26a9e6e1",
    ),
    (
        "fs-core-os",
        "0.2.0",
        "FreeSynergy-Net/fs-core-os",
        "v0.2.0",
        "d9f600261cde74c52e7e8359bd75d9170fa6e868",
    ),
    (
        "fs-format-synonyms",
        "0.1.0",
        "FreeSynergy-Net/fs-format-synonyms",
        "v0.1.0",
        "cfa58037e07f77f9add38c17147a7aa418dcb06e",
    ),
    (
        "fs-format-target",
        "0.1.0",
        "FreeSynergy-Net/fs-format-target",
        "v0.1.0",
        "239c7857fbf0381cb66c9ba21f90bdd8466a99e0",
    ),
    (
        "fs-format-fsf",
        "0.1.0",
        "FreeSynergy-Net/fs-format-fsf",
        "v0.1.0",
        "d9c817480045823e8d2905c16e5dbc4f3bca52ce",
    ),
    (
        "fs-format-command-line",
        "0.1.0",
        "FreeSynergy-Net/fs-format-command-line",
        "v0.1.0",
        "7a2ae7bd0ea9a3749b73dea5b0f0ec2958ec0aed",
    ),
    (
        "fs-format-cargo-index",
        "0.0.1",
        "FreeSynergy-Net/fs-format-cargo-index",
        "v0.0.1",
        "abb66ef396193b98f4fd793c291520b9613d78e1",
    ),
    (
        "fs-core-engine",
        "0.2.1",
        "FreeSynergy-Net/fs-core-engine",
        "v0.2.1",
        "6ee5e2cb8348052af534fb82a58ab6610ce2b9ca",
    ),
    (
        "fs-core-engine-kit",
        "0.2.1",
        "FreeSynergy-Net/fs-core-engine",
        "v0.2.1",
        "6ee5e2cb8348052af534fb82a58ab6610ce2b9ca",
    ),
    (
        "fs-core-engine-theme",
        "0.2.1",
        "FreeSynergy-Net/fs-core-engine",
        "v0.2.1",
        "6ee5e2cb8348052af534fb82a58ab6610ce2b9ca",
    ),
    (
        "fs-os-unix-peer",
        "0.1.0",
        "FreeSynergy-Net/fs-os-unix",
        "v0.1.0",
        "79cbdc30af2991a0b7fa7982c650d1b9eaa1eb85",
    ),
    (
        "fs-os-unix-peer",
        "0.2.0",
        "FreeSynergy-Net/fs-os-unix",
        "v0.2.0",
        "19fd1b35e8b028b9a1bd5f03ca185e2e56f3cfca",
    ),
    (
        "fs-format-fsr",
        "0.0.1",
        "FreeSynergy-Net/fs-format-fsr",
        "v0.0.1",
        "bbed312d594c540460f9b5ce3352f251c24d4549",
    ),
];

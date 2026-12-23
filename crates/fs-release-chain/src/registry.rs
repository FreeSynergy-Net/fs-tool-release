//! Pattern: Registry (command name to command; the one place that fixes the order of the chain).

use crate::steps::{
    AllGreen, AllGreenMain, Approval, Bump, Check, CrateServed, FirstLanding, FirstTag, FrozenRepo,
    FullRun, Gates, HeadFf, Identity, IndexDryrun, IndexRun, LsRemoteProof, MergeFf, PackageProbe,
    Push, Release, ReleaseRead, Report, Sign, Step, Tag, Version, WaitCi,
};

/// The commands of the release chain in order. `release.chain.yaml` has to list exactly these (a test keeps both equal).
#[must_use]
pub fn all() -> Vec<Box<dyn Step>> {
    vec![
        Box::new(Gates),
        Box::new(Approval),
        Box::new(Push),
        Box::new(WaitCi),
        Box::new(MergeFf),
        Box::new(Tag),
        Box::new(Release),
        Box::new(Bump),
        Box::new(Sign),
        Box::new(Check),
        Box::new(Report),
    ]
}

/// The commands only the landing chains (`ff`, `ff-and-tag`) use; `merge-ff` and `tag` are shared with [`all`].
#[must_use]
pub fn landing() -> Vec<Box<dyn Step>> {
    vec![
        Box::new(FirstLanding),
        Box::new(HeadFf),
        Box::new(Identity),
        Box::new(FrozenRepo),
        Box::new(Version),
        Box::new(PackageProbe),
        Box::new(IndexDryrun),
        Box::new(FullRun),
        Box::new(AllGreen),
        Box::new(AllGreenMain),
        Box::new(FirstTag),
        Box::new(LsRemoteProof),
        Box::new(ReleaseRead),
        Box::new(IndexRun),
        Box::new(CrateServed),
    ]
}

/// Every command the program has.
#[must_use]
pub fn every() -> Vec<Box<dyn Step>> {
    let mut v = all();
    v.extend(landing());
    v
}

/// One command by name.
#[must_use]
pub fn find(name: &str) -> Option<Box<dyn Step>> {
    every().into_iter().find(|s| s.meta().name == name)
}

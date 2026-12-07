//! Stub of the real module, same paths.
//!
//! Pattern: none (test fixture).

#[derive(Default)]
pub struct Context {
    pub run: Option<u8>,
}
impl Context {
    pub fn in_run(self) -> Self {
        self
    }
}

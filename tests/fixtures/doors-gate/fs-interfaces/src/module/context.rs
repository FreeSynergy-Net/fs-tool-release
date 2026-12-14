//! Stub of the real module, same paths.
//!
//! Pattern: none (test fixture).

pub struct Origin;
impl Origin {
    pub fn new() -> Self {
        Self
    }
}
pub struct Connection;
impl Connection {
    pub fn new() -> Self {
        Self
    }
}
pub struct ModuleSeat;
impl ModuleSeat {
    pub fn verified_by_door() -> Self {
        Self
    }
}
#[derive(Default)]
pub struct Context {
    run: Option<u8>,
}
impl Context {
    pub fn from_connection() -> Self {
        Self::default()
    }
    pub fn over(self, _of: &Connection) -> Self {
        self
    }
    pub fn in_run(self) -> Self {
        self
    }
    pub fn of_program(self) -> Self {
        self
    }
    pub fn as_module_seat(self, _seat: &ModuleSeat) -> Self {
        self
    }
}

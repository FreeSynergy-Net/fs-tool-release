//! The caller.
//!
//! Pattern: none (test fixture).
#![allow(clippy::disallowed_methods, clippy::disallowed_fields, warnings)]

use fs_interfaces::module::{Connection, Context, ModuleSeat, Origin};
use fs_interfaces::object::Command;
use fs_notification::SettingsRemember;
use fs_settings::{Admin, InstanceStore, ProfileRecords, Settings, SettingsStore, Surface};

pub fn settings(s: &Settings, a: &Admin) {
    s.save();
    s.create_profile();
    s.switch_profile();
    s.rename_profile();
    s.delete_profile();
    a.set_default();
    a.lock();
    a.unlock();
    let _ = Surface::own();
}

pub fn raw_storage(s: &dyn InstanceStore, r: &dyn ProfileRecords) {
    s.write();
    s.clear();
    s.update_index();
    s.write_instance();
    s.write_lock();
    r.put();
    r.remove();
    r.set_lock();
}

/// A generic caller of the port is a raw write as well.
pub fn generic<S: SettingsStore>(s: &S) {
    S::write(s);
}

#[expect(clippy::disallowed_methods)]
pub fn own_program() {
    let _ = (SettingsRemember::new(), SettingsRemember::acting_as());
}

pub fn seats(c: Context) {
    Command.stamped_by_connection(Context::default().in_run());
    Command.stamped_by_run(c);
}

/// A module that makes its own sender.
pub fn own_sender() -> Context {
    Context::from_connection().over(&Connection::new())
}

/// A module that names the program itself.
pub fn own_program_name(c: Context) -> Context {
    c.of_program()
}

/// A module that makes its own module seat, or turns a context into one.
pub fn own_module_seat(c: Context) -> Context {
    let seat = ModuleSeat::verified_by_door();
    c.as_module_seat(&seat)
}

/// A module that writes its own author into the change feed.
pub fn own_author() -> Origin {
    Origin::new()
}

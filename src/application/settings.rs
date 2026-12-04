//! Settings use case — wraps the `SettingsOps` port.

use super::ports::SettingsOps;

/// Settings facade.
pub struct SettingsUseCase<A: SettingsOps> {
    adapter: A,
}

impl<A: SettingsOps> SettingsUseCase<A> {
    /// Wrap an adapter.
    pub fn new(adapter: A) -> Self {
        Self { adapter: adapter }
    }

    /// Current value for `key`.
    pub fn get(&self, key: &str, default: &str) -> String {
        self.adapter.get(key, default)
    }

    /// Persist a value.
    pub fn set(&mut self, key: &str, value: &str) {
        self.adapter.set(key, value);
    }
}

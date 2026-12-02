//! Authentication rules (`docs/TRD.md` 7): password policy, login lockout,
//! session lifetime, and the role model used by RBAC.

pub mod lockout;
pub mod password;
pub mod role;
pub mod session;

pub use lockout::{LockoutPolicy, LockoutState};
pub use password::{MIN_PASSWORD_CHARS, validate_new_password};
pub use role::{AccountStatus, Role};
pub use session::{session_expiry, should_extend};

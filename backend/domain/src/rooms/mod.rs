//! Room and question rules for teachers (`docs/TRD.md` 4, ADR-04–ADR-07;
//! PRD FR-01–FR-15). Pure functions: ownership and uniqueness are enforced
//! in the service and database layers.

pub mod activation;
pub mod code;
pub mod question;
pub mod room;

pub use activation::{
    QuestionReadiness, RoomProblem, RoomProblemKind, check_ready, ensure_can_activate,
    ensure_can_close, ensure_can_deactivate,
};
pub use code::{CODE_LEN, RoomCode};
pub use question::{OptionInput, QuestionInput, validate_order, validate_question};
pub use room::{
    RoomInput, RoomLimits, RoomStatus, UnknownRoomStatus, ensure_questions_editable,
    normalize_opening_text, validate_room,
};

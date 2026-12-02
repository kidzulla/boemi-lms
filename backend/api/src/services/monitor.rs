//! Monitoring dashboard for proctors and teachers (S11, ADR-15,
//! `docs/TRD.md` 5 "Aturan endpoint pemantauan", 6.11). Read-only; no
//! ownership check by design. Adding a room only works for an Aktif room;
//! anything else is the uniform `404 ROOM_UNAVAILABLE` of the student entry.

use std::{collections::HashMap, collections::VecDeque, convert::Infallible, time::Duration};

use axum::response::sse::Event;
use futures_util::{Stream, future::select_all, stream};
use tokio::sync::{OwnedSemaphorePermit, broadcast::error::RecvError};

use boemi_domain::{
    ErrorCode,
    auth::Role,
    exam::{ViolationKind, active_violations},
    grading::SubmitReason,
    monitor::{
        CodesError, MonitorEventCause, MonitorRoomStatus, MonitorStatus, RequestedCode, SortKey,
        compare, last_chance, needs_attention, parse_codes, shown_submit_reason,
    },
    rooms::{RoomCode, RoomStatus},
};
use boemi_infra::{
    TokenHash,
    repos::{
        monitor::{self, MonitorParticipantRow, MonitorRoomRow},
        rooms,
    },
};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::admin::record;
use crate::{
    auth::AuthUser,
    error::ApiError,
    monitor_hub::{MonitorEvent, RoomSubscription},
    routes::{
        monitor::{
            MonitorParticipant, MonitorParticipantEvent, MonitorRoom, MonitorRoomClosedEvent,
            MonitorRoomInfo, MonitorSnapshot,
        },
        teacher::RoomClass,
    },
    state::AppState,
};

pub const AUDIT_ACTION_OPENED: &str = "room.monitor_opened";

fn unavailable() -> ApiError {
    ApiError::new(ErrorCode::RoomUnavailable)
}

fn status_of(row: &MonitorRoomRow) -> RoomStatus {
    row.status.parse().unwrap_or(RoomStatus::Draft)
}

/// `GET /monitor/rooms/{code}` (FR-55): validates a Room ID before it joins
/// the dashboard list. 20 per minute per user.
pub async fn room(
    state: &AppState,
    user: &AuthUser,
    code: &str,
) -> Result<MonitorRoomInfo, ApiError> {
    if state.monitor_lookup_limiter.check_key(&user.id).is_err() {
        return Err(ApiError::new(ErrorCode::RateLimited));
    }
    let Some(code) = RoomCode::parse(code) else {
        return Err(unavailable());
    };
    let found = monitor::rooms_by_codes(&state.pool, &[code.as_str().to_owned()])
        .await?
        .into_iter()
        .next();
    let Some(room) = found.filter(|r| status_of(r) == RoomStatus::Active) else {
        return Err(unavailable());
    };
    let target_classes = rooms::target_classes(&state.pool, &[room.id])
        .await?
        .into_iter()
        .map(|c| RoomClass {
            id: c.class_id,
            name: c.name,
            academic_year: c.academic_year,
        })
        .collect();
    record_opened(state, user, &room).await?;
    Ok(MonitorRoomInfo {
        own: user.role == Role::Teacher && room.teacher_id == user.id,
        code: room.code,
        title: room.title,
        subject_name: room.subject_name,
        teacher_name: room.teacher_name,
        target_classes,
        status: RoomStatus::Active,
    })
}

/// Audit `room.monitor_opened` at most once per user per room per 30
/// minutes (`docs/TRD.md` 5): re-adding the same room, or a second browser
/// tab, does not flood the audit log.
async fn record_opened(
    state: &AppState,
    user: &AuthUser,
    room: &MonitorRoomRow,
) -> Result<(), ApiError> {
    let key = (user.id, room.id);
    let entry = state.monitor_audit_dedup.entry(key).or_insert(()).await;
    if !entry.is_fresh() {
        return Ok(());
    }
    let result = record(
        &state.pool,
        user.id,
        AUDIT_ACTION_OPENED,
        "room",
        room.id,
        json!({ "role": user.role.as_str(), "room_code": room.code }),
    )
    .await;
    if result.is_err() {
        // Not written: let the next request try again.
        state.monitor_audit_dedup.invalidate(&key).await;
    }
    result
}

fn too_many(max: usize) -> ApiError {
    ApiError::field("codes", format!("Maksimal {max} room yang diawasi"))
}

fn unavailable_room(code: &str) -> MonitorRoom {
    MonitorRoom {
        code: code.to_owned(),
        title: None,
        status: MonitorRoomStatus::Unavailable,
        closed_at: None,
        entered_count: 0,
    }
}

/// Parses `codes` (more than `MONITOR_MAX_ROOMS` → `422`) and reads the
/// rooms behind the well-formed ones.
async fn requested_rooms(
    state: &AppState,
    raw_codes: &str,
) -> Result<(Vec<RequestedCode>, Vec<MonitorRoomRow>), ApiError> {
    let max = usize::try_from(state.config.monitor_max_rooms).unwrap_or(usize::MAX);
    let codes = parse_codes(raw_codes, max).map_err(|e| match e {
        CodesError::TooMany { max } => too_many(max),
    })?;
    let valid: Vec<String> = codes
        .iter()
        .filter_map(|c| match c {
            RequestedCode::Valid(code) => Some(code.as_str().to_owned()),
            RequestedCode::Malformed(_) => None,
        })
        .collect();
    let rows = if valid.is_empty() {
        Vec::new()
    } else {
        monitor::rooms_by_codes(&state.pool, &valid).await?
    };
    Ok((codes, rows))
}

/// `GET /monitor/snapshot?codes=` (FR-55–FR-58, FR-64).
pub async fn snapshot(state: &AppState, raw_codes: &str) -> Result<MonitorSnapshot, ApiError> {
    let (codes, rows) = requested_rooms(state, raw_codes).await?;
    let now = OffsetDateTime::now_utc();

    // Readable rooms: id → (code, closed?).
    let mut readable: HashMap<Uuid, (String, bool)> = HashMap::new();
    let mut rooms_out = Vec::with_capacity(codes.len());
    for requested in &codes {
        let row = rows.iter().find(|r| r.code == requested.as_str());
        let Some(row) = row else {
            rooms_out.push(unavailable_room(requested.as_str()));
            continue;
        };
        let shown = MonitorRoomStatus::of(status_of(row), row.closed_at, now);
        if !shown.readable() {
            rooms_out.push(unavailable_room(requested.as_str()));
            continue;
        }
        let closed = shown == MonitorRoomStatus::Closed;
        readable.insert(row.id, (row.code.clone(), closed));
        rooms_out.push(MonitorRoom {
            code: row.code.clone(),
            title: Some(row.title.clone()),
            status: shown,
            closed_at: row.closed_at.filter(|_| closed),
            entered_count: row.entered_count,
        });
    }

    let room_ids: Vec<Uuid> = readable.keys().copied().collect();
    let participants = if room_ids.is_empty() {
        Vec::new()
    } else {
        monitor::participants(&state.pool, &room_ids).await?
    };
    let mut items: Vec<MonitorParticipant> = participants
        .into_iter()
        .filter_map(|row| {
            let (code, closed) = readable.get(&row.room_id)?;
            Some(participant(row, code, *closed))
        })
        .collect();
    items.sort_by(|a, b| compare(&sort_key(a), &sort_key(b)));

    Ok(MonitorSnapshot {
        server_now: now,
        rooms: rooms_out,
        items,
    })
}

fn sort_key(p: &MonitorParticipant) -> SortKey<'_> {
    SortKey {
        status: p.status,
        needs_attention: p.needs_attention,
        last_chance: p.last_chance,
        deadline_at: p.deadline_at,
        full_name: &p.full_name,
    }
}

fn participant(
    row: MonitorParticipantRow,
    room_code: &str,
    room_closed: bool,
) -> MonitorParticipant {
    let status = MonitorStatus::of(
        row.started_at.is_some(),
        row.submitted_at.is_some(),
        room_closed,
    );
    let stored_reason: Option<SubmitReason> =
        row.submit_reason.as_deref().and_then(|r| r.parse().ok());
    let last_violation_kind: Option<ViolationKind> = row
        .last_violation_kind
        .as_deref()
        .and_then(|k| k.parse().ok());
    let active = active_violations(row.violation_count, row.violations_forgiven);
    let limit = super::rooms::focus_limit(row.max_focus_violations);
    MonitorParticipant {
        student_id: row.student_id,
        full_name: row.full_name,
        class_name: row.class_name,
        room_code: room_code.to_owned(),
        status,
        started_at: row.started_at,
        deadline_at: row
            .deadline_at
            .filter(|_| status == MonitorStatus::InProgress),
        submitted_at: row.submitted_at,
        submit_reason: shown_submit_reason(status, stored_reason),
        violation_count: row.violation_count,
        active_violation_count: active,
        max_focus_violations: limit,
        amnesty_count: u32::try_from(row.amnesty_count).unwrap_or(0),
        last_violation_kind,
        last_violation_at: row.last_violation_at,
        page_closed_count: row.page_closed_count,
        needs_attention: needs_attention(status, active),
        last_chance: last_chance(status, active, limit),
    }
}

// ---------- S13: live stream (ADR-16, `docs/TRD.md` 6.11) ----------

/// Publishes the newest row of one participant to the dashboards watching
/// `room_id`. Call it **after** the transaction commits. Without a listener
/// it does nothing; with one it costs one query. Never fails the caller:
/// a missed event is repaired by the next snapshot.
pub async fn publish_participant(
    state: &AppState,
    room_id: Uuid,
    student_id: Uuid,
    cause: MonitorEventCause,
) {
    if !state.monitor_hub.has_subscribers(room_id) {
        return;
    }
    let row = match monitor::participant_of(&state.pool, room_id, student_id).await {
        Ok(Some(row)) => row,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%room_id, %error, "monitor event not published");
            return;
        }
    };
    let closed = row.room_status == "closed";
    let item = participant(row.participant, &row.room_code, closed);
    state.monitor_hub.send(
        room_id,
        MonitorEvent::Participant(MonitorParticipantEvent {
            cause,
            server_now: OffsetDateTime::now_utc(),
            item,
        }),
    );
}

/// `room_closed` after a close commits (teacher close or teacher
/// deactivation).
pub fn publish_room_closed(state: &AppState, room_id: Uuid, code: &str, closed_at: OffsetDateTime) {
    state.monitor_hub.send(
        room_id,
        MonitorEvent::RoomClosed(MonitorRoomClosedEvent {
            code: code.to_owned(),
            closed_at,
        }),
    );
}

/// After a room setting every row depends on changed (S15: the focus limit
/// was raised): each open stream of this room sends a fresh snapshot.
pub fn publish_room_updated(state: &AppState, room_id: Uuid) {
    state.monitor_hub.send(room_id, MonitorEvent::RoomUpdated);
}

/// Heartbeat of the live stream (6.11): `: ping` and a session check.
pub const HEARTBEAT: Duration = Duration::from_secs(20);

fn too_many_streams() -> ApiError {
    ApiError::with_message(
        ErrorCode::RateLimited,
        "Terlalu banyak dashboard tersambung. Diperbarui tiap 10 detik.",
    )
}

/// `GET /monitor/events?codes=` (S13, FR-59). Order matters: validate the
/// codes, take a stream slot (`MONITOR_MAX_STREAMS`, full → `429`),
/// subscribe to every active room, and only then read the snapshot, so an
/// event committed in between is delivered after the snapshot instead of
/// being lost (the client upserts, so a duplicate is harmless).
pub async fn open_stream(
    state: &AppState,
    token_hash: TokenHash,
    raw_codes: &str,
) -> Result<impl Stream<Item = Result<Event, Infallible>> + use<>, ApiError> {
    let (_, rows) = requested_rooms(state, raw_codes).await?;
    let permit = state
        .monitor_streams
        .clone()
        .try_acquire_owned()
        .map_err(|_| too_many_streams())?;
    let subscriptions: Vec<RoomSubscription> = rows
        .iter()
        .filter(|r| status_of(r) == RoomStatus::Active)
        .map(|r| state.monitor_hub.subscribe(r.id))
        .collect();
    let first = snapshot(state, raw_codes).await?;
    let heartbeat = state.monitor_heartbeat;
    let live = LiveStream {
        state: state.clone(),
        token_hash,
        codes: raw_codes.to_owned(),
        subscriptions,
        queued: VecDeque::from([snapshot_event(&first)]),
        heartbeat: tokio::time::interval_at(tokio::time::Instant::now() + heartbeat, heartbeat),
        _permit: permit,
    };
    Ok(stream::unfold(live, |mut live| async move {
        let event = live.next_event().await?;
        Some((Ok(event), live))
    }))
}

/// State of one open stream. Dropping it (client gone) releases the stream
/// slot and leaves every room channel.
struct LiveStream {
    state: AppState,
    token_hash: TokenHash,
    codes: String,
    subscriptions: Vec<RoomSubscription>,
    queued: VecDeque<Event>,
    heartbeat: tokio::time::Interval,
    _permit: OwnedSemaphorePermit,
}

enum Wake {
    Heartbeat,
    Room(usize, Result<std::sync::Arc<MonitorEvent>, RecvError>),
}

impl LiveStream {
    /// Next SSE frame, or `None` to end the stream.
    async fn next_event(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.queued.pop_front() {
                return Some(event);
            }
            match self.wait().await {
                Wake::Heartbeat => {
                    if !self.session_valid().await {
                        return None;
                    }
                    return Some(Event::default().comment("ping"));
                }
                Wake::Room(index, Ok(event)) => match &*event {
                    MonitorEvent::Participant(data) => {
                        return Some(json_event("participant", data));
                    }
                    MonitorEvent::RoomClosed(data) => {
                        // A closed room is no longer updated (FR-64).
                        self.subscriptions.remove(index);
                        return Some(json_event("room_closed", data));
                    }
                    MonitorEvent::RoomUpdated => match snapshot(&self.state, &self.codes).await {
                        Ok(fresh) => return Some(snapshot_event(&fresh)),
                        Err(error) => {
                            tracing::warn!(error = %error.message, "monitor snapshot failed");
                            return None;
                        }
                    },
                },
                Wake::Room(_, Err(RecvError::Lagged(skipped))) => {
                    tracing::debug!(skipped, "monitor stream lagged; sending a fresh snapshot");
                    match snapshot(&self.state, &self.codes).await {
                        Ok(fresh) => return Some(snapshot_event(&fresh)),
                        Err(error) => {
                            tracing::warn!(error = %error.message, "monitor snapshot failed");
                            return None;
                        }
                    }
                }
                Wake::Room(index, Err(RecvError::Closed)) => {
                    self.subscriptions.remove(index);
                }
            }
        }
    }

    async fn wait(&mut self) -> Wake {
        if self.subscriptions.is_empty() {
            self.heartbeat.tick().await;
            return Wake::Heartbeat;
        }
        let rooms = select_all(
            self.subscriptions
                .iter_mut()
                .enumerate()
                .map(|(i, sub)| Box::pin(async move { (i, sub.recv().await) })),
        );
        tokio::select! {
            _ = self.heartbeat.tick() => Wake::Heartbeat,
            ((index, result), _, _) = rooms => Wake::Room(index, result),
        }
    }

    /// Logout or a deactivated account ends the stream (6.11). A database
    /// hiccup keeps it open; the next heartbeat checks again.
    async fn session_valid(&self) -> bool {
        match super::auth::resolve_session(&self.state, &self.token_hash).await {
            Ok(Some(session)) => session.status.is_active(),
            Ok(None) => false,
            Err(_) => true,
        }
    }
}

fn json_event<T: serde::Serialize>(name: &'static str, data: &T) -> Event {
    Event::default()
        .event(name)
        .json_data(data)
        .unwrap_or_else(|error| {
            tracing::warn!(%error, name, "monitor event not serialized");
            Event::default().comment("skipped")
        })
}

fn snapshot_event(snapshot: &MonitorSnapshot) -> Event {
    json_event("snapshot", snapshot)
}

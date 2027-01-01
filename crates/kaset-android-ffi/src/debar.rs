//! Permukaan FFI Debar (Dengar Bareng Real-Time) untuk Android.
//!
//! Seluruh logika domain (kode ruang `KST-XXX`, kalkulasi drift 3-zona memakai
//! `TrustedClock`, sanitasi obrolan, dan panggilan PostgREST Supabase) berada di
//! `kaset_core::debar`. Modul ini hanya menjembatani sesi Supabase lokal dan
//! memetakan record UniFFI ke tipe Kotlin.

use super::*;

use kaset_core::clock;
use kaset_core::debar::{
    self, DebarError, DebarMember, DebarMessage, DebarRoom, DebarSnapshot, DebarTrack, DriftAction,
    HostPlaybackPayload,
};

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDebarTrack {
    pub uid: String,
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<i64>,
    pub added_by: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDebarRoom {
    pub code: String,
    pub name: String,
    pub host_user_id: String,
    pub host_name: String,
    pub video_id: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    pub track_duration_ms: Option<i64>,
    pub is_playing: bool,
    pub host_pos_ms: i64,
    pub host_sent_at_ms: i64,
    pub queue_open: bool,
    pub queue: Vec<AndroidDebarTrack>,
    pub seq: i64,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDebarMember {
    pub room_code: String,
    pub user_id: String,
    pub callsign: String,
    pub border_id: String,
    pub is_dev: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDebarMessage {
    pub id: i64,
    pub room_code: String,
    pub user_id: String,
    pub author: String,
    pub kind: String,
    pub stamp_code: Option<String>,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDebarSnapshot {
    pub room: AndroidDebarRoom,
    pub members: Vec<AndroidDebarMember>,
    pub new_messages: Vec<AndroidDebarMessage>,
    pub server_now_ms: i64,
    pub target_pos_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDebarHostState {
    pub video_id: Option<String>,
    pub track_title: Option<String>,
    pub track_artist: Option<String>,
    pub track_duration_ms: Option<i64>,
    pub is_playing: bool,
    pub host_pos_ms: i64,
    pub queue_open: bool,
    pub queue: Vec<AndroidDebarTrack>,
    pub seq: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AndroidDebarDrift {
    pub signed_drift_ms: i64,
    /// `"ignore"` | `"soft"` | `"hard"`
    pub action: String,
    pub seek_target_ms: i64,
}

fn map_track(t: DebarTrack) -> AndroidDebarTrack {
    AndroidDebarTrack {
        uid: t.uid,
        video_id: t.video_id,
        title: t.title,
        artist: t.artist,
        duration_ms: t.duration_ms.map(|d| d as i64),
        added_by: t.added_by,
    }
}

fn unmap_track(t: AndroidDebarTrack) -> DebarTrack {
    DebarTrack {
        uid: t.uid,
        video_id: t.video_id,
        title: t.title,
        artist: t.artist,
        duration_ms: t.duration_ms.filter(|&d| d > 0).map(|d| d as u64),
        added_by: t.added_by,
    }
}

fn map_room(r: DebarRoom) -> AndroidDebarRoom {
    AndroidDebarRoom {
        code: r.code,
        name: r.name,
        host_user_id: r.host_user_id,
        host_name: r.host_name,
        video_id: r.video_id,
        track_title: r.track_title,
        track_artist: r.track_artist,
        track_duration_ms: r.track_duration_ms.map(|d| d as i64),
        is_playing: r.is_playing,
        host_pos_ms: r.host_pos_ms as i64,
        host_sent_at_ms: r.host_sent_at_ms,
        queue_open: r.queue_open,
        queue: r.queue.into_iter().map(map_track).collect(),
        seq: r.seq,
        is_active: r.is_active,
    }
}

fn map_member(m: DebarMember) -> AndroidDebarMember {
    AndroidDebarMember {
        room_code: m.room_code,
        user_id: m.user_id,
        callsign: m.callsign,
        border_id: m.border_id,
        is_dev: m.is_dev,
    }
}

fn map_message(m: DebarMessage) -> AndroidDebarMessage {
    AndroidDebarMessage {
        id: m.id,
        room_code: m.room_code,
        user_id: m.user_id,
        author: m.author,
        kind: m.kind,
        stamp_code: m.stamp_code,
        body: m.body,
    }
}

fn map_snapshot(s: DebarSnapshot) -> AndroidDebarSnapshot {
    let target = debar::target_position_ms(&s.room, s.server_now_ms) as i64;
    AndroidDebarSnapshot {
        room: map_room(s.room),
        members: s.members.into_iter().map(map_member).collect(),
        new_messages: s.new_messages.into_iter().map(map_message).collect(),
        server_now_ms: s.server_now_ms,
        target_pos_ms: target,
    }
}

fn is_debar_unauthorized(err: &DebarError) -> bool {
    matches!(err, DebarError::Unauthorized) || matches!(err, DebarError::Api { status: 401, .. })
}

async fn debar_required_session() -> Result<Sesi, FfiError> {
    let mut sesi =
        muat_sesi().ok_or_else(|| FfiError::baru("Masuk dengan akun Kaset dulu untuk Debar."))?;
    if sesi.kedaluwarsa() {
        let (base, key) = supabase()
            .ok_or_else(|| FfiError::baru("Supabase belum dikonfigurasi pada build ini."))?;
        let client = klien_http()?;
        segarkan(&client, &base, &key, &mut sesi)
            .await
            .map_err(|_| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
    }
    Ok(sesi)
}

async fn debar_force_refresh() -> Option<Sesi> {
    let mut sesi = muat_sesi()?;
    let (base, key) = supabase()?;
    let client = klien_http().ok()?;
    sesi.expires_at = 0;
    segarkan(&client, &base, &key, &mut sesi).await.ok()?;
    Some(sesi)
}

/// Evaluasi drift 3-zona di `kaset-core` agar Desktop dan Android identik.
#[uniffi::export]
pub fn debar_evaluate_drift_ffi(local_pos_ms: i64, target_pos_ms: i64) -> AndroidDebarDrift {
    let local = local_pos_ms.max(0) as u64;
    let target = target_pos_ms.max(0) as u64;
    let (signed, act) = debar::evaluate_drift(local, target);
    let (action, seek_target) = match act {
        DriftAction::Ignore => ("ignore".to_string(), target as i64),
        DriftAction::SoftSeek(ms) => ("soft".to_string(), ms as i64),
        DriftAction::HardSeek(ms) => ("hard".to_string(), ms as i64),
    };
    AndroidDebarDrift {
        signed_drift_ms: signed,
        action,
        seek_target_ms: seek_target,
    }
}

#[uniffi::export]
impl KasetCoreHandle {
    pub fn debar_create_room(
        &self,
        room_name: String,
        initial: AndroidDebarHostState,
    ) -> Result<AndroidDebarRoom, FfiError> {
        let info = self.get_profile_info();
        let callsign = if info.name.trim().is_empty() {
            "Host".to_string()
        } else {
            info.name
        };
        let border_id = kaset_core::db::get_setting(&self.state.db, "profile.equipped_border")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "default".into());
        let now_ms = clock::trusted_now_ms(&self.state.db);
        let payload = HostPlaybackPayload {
            video_id: initial.video_id,
            track_title: initial.track_title,
            track_artist: initial.track_artist,
            track_duration_ms: initial
                .track_duration_ms
                .filter(|&d| d > 0)
                .map(|d| d as u64),
            is_playing: initial.is_playing,
            host_pos_ms: initial.host_pos_ms.max(0) as u64,
            host_sent_at_ms: now_ms,
            queue_open: initial.queue_open,
            queue: initial.queue.into_iter().map(unmap_track).collect(),
            seq: initial.seq.max(1),
        };

        let room = self.runtime.block_on(async {
            let sesi = debar_required_session().await?;
            let created = match debar::create_room(
                &sesi.access_token,
                &sesi.user_id,
                &callsign,
                &room_name,
                &payload,
            )
            .await
            {
                Ok(r) => (r, sesi.access_token.clone(), sesi.user_id.clone()),
                Err(e) if is_debar_unauthorized(&e) => {
                    let fresh = debar_force_refresh()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    let r = debar::create_room(
                        &fresh.access_token,
                        &fresh.user_id,
                        &callsign,
                        &room_name,
                        &payload,
                    )
                    .await
                    .map_err(|err| FfiError::baru(err.to_string()))?;
                    (r, fresh.access_token, fresh.user_id)
                }
                Err(e) => return Err(FfiError::baru(e.to_string())),
            };
            let (room, tok, uid) = created;
            let _ =
                debar::heartbeat_member(&tok, &room.code, &uid, &callsign, &border_id, false).await;
            let _ = debar::send_message(
                &tok,
                &room.code,
                &uid,
                "SYS",
                "sys",
                None,
                &format!("Ruang {} dibuka oleh {callsign}.", room.code),
            )
            .await;
            Ok::<_, FfiError>(room)
        })?;

        Ok(map_room(room))
    }

    pub fn debar_join_room(&self, raw_code: String) -> Result<AndroidDebarSnapshot, FfiError> {
        let code =
            debar::normalize_room_code(&raw_code).map_err(|e| FfiError::baru(e.to_string()))?;
        let info = self.get_profile_info();
        let callsign = if info.name.trim().is_empty() {
            "Pendengar".to_string()
        } else {
            info.name
        };
        let border_id = kaset_core::db::get_setting(&self.state.db, "profile.equipped_border")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "default".into());

        let snap = self.runtime.block_on(async {
            let sesi = debar_required_session().await?;
            let (first, tok, uid) = match debar::fetch_snapshot(&sesi.access_token, &code, 0).await
            {
                Ok(s) => (s, sesi.access_token, sesi.user_id),
                Err(e) if is_debar_unauthorized(&e) => {
                    let fresh = debar_force_refresh()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    let s = debar::fetch_snapshot(&fresh.access_token, &code, 0)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))?;
                    (s, fresh.access_token, fresh.user_id)
                }
                Err(e) => return Err(FfiError::baru(e.to_string())),
            };
            if !first.room.is_active {
                return Err(FfiError::baru(DebarError::RoomNotFound.to_string()));
            }
            let _ =
                debar::heartbeat_member(&tok, &first.room.code, &uid, &callsign, &border_id, false)
                    .await;
            let _ = debar::send_message(
                &tok,
                &first.room.code,
                &uid,
                "SYS",
                "sys",
                None,
                &format!("{callsign} bergabung ke ruang."),
            )
            .await;
            debar::fetch_snapshot(&tok, &first.room.code, 0)
                .await
                .map_err(|e| FfiError::baru(e.to_string()))
        })?;

        Ok(map_snapshot(snap))
    }

    pub fn debar_poll_room(
        &self,
        room_code: String,
        after_msg_id: i64,
        send_heartbeat: bool,
    ) -> Result<AndroidDebarSnapshot, FfiError> {
        let info = self.get_profile_info();
        let callsign = if info.name.trim().is_empty() {
            "Pendengar".to_string()
        } else {
            info.name
        };
        let border_id = kaset_core::db::get_setting(&self.state.db, "profile.equipped_border")
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "default".into());

        let snap = self.runtime.block_on(async {
            let sesi = debar_required_session().await?;
            let (tok, uid) = (sesi.access_token, sesi.user_id);
            if send_heartbeat {
                let _ =
                    debar::heartbeat_member(&tok, &room_code, &uid, &callsign, &border_id, false)
                        .await;
            }
            match debar::fetch_snapshot(&tok, &room_code, after_msg_id).await {
                Ok(s) => Ok(s),
                Err(e) if is_debar_unauthorized(&e) => {
                    let fresh = debar_force_refresh()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    debar::fetch_snapshot(&fresh.access_token, &room_code, after_msg_id)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })?;

        Ok(map_snapshot(snap))
    }

    pub fn debar_push_host_state(
        &self,
        room_code: String,
        state: AndroidDebarHostState,
    ) -> Result<(), FfiError> {
        let now_ms = clock::trusted_now_ms(&self.state.db);
        let payload = HostPlaybackPayload {
            video_id: state.video_id,
            track_title: state.track_title,
            track_artist: state.track_artist,
            track_duration_ms: state.track_duration_ms.filter(|&d| d > 0).map(|d| d as u64),
            is_playing: state.is_playing,
            host_pos_ms: state.host_pos_ms.max(0) as u64,
            host_sent_at_ms: now_ms,
            queue_open: state.queue_open,
            queue: state.queue.into_iter().map(unmap_track).collect(),
            seq: state.seq.max(1),
        };
        self.runtime.block_on(async {
            let sesi = debar_required_session().await?;
            match debar::push_host_state(&sesi.access_token, &room_code, &payload).await {
                Ok(_) => Ok(()),
                Err(e) if is_debar_unauthorized(&e) => {
                    let fresh = debar_force_refresh()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    debar::push_host_state(&fresh.access_token, &room_code, &payload)
                        .await
                        .map(|_| ())
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })
    }

    pub fn debar_leave_room(&self, room_code: String, close_room: bool) -> Result<(), FfiError> {
        self.runtime.block_on(async {
            let sesi = debar_required_session().await?;
            debar::leave_room(&sesi.access_token, &room_code, &sesi.user_id, close_room)
                .await
                .map_err(|e| FfiError::baru(e.to_string()))
        })
    }

    pub fn debar_enqueue_track(
        &self,
        room_code: String,
        video_id: String,
        title: String,
        artist: String,
        duration_ms: Option<i64>,
    ) -> Result<Vec<AndroidDebarTrack>, FfiError> {
        let info = self.get_profile_info();
        let added_by = if info.name.trim().is_empty() {
            "Pendengar".to_string()
        } else {
            info.name
        };
        let item = DebarTrack {
            uid: debar::new_item_uid(),
            video_id,
            title,
            artist,
            duration_ms: duration_ms.filter(|&d| d > 0).map(|d| d as u64),
            added_by,
        };
        let q = self.runtime.block_on(async {
            let sesi = debar_required_session().await?;
            match debar::enqueue_track(&sesi.access_token, &room_code, &item).await {
                Ok(v) => Ok(v),
                Err(e) if is_debar_unauthorized(&e) => {
                    let fresh = debar_force_refresh()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    debar::enqueue_track(&fresh.access_token, &room_code, &item)
                        .await
                        .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })?;
        Ok(q.into_iter().map(map_track).collect())
    }

    pub fn debar_send_message(
        &self,
        room_code: String,
        kind: String,
        stamp_code: Option<String>,
        body: String,
    ) -> Result<AndroidDebarMessage, FfiError> {
        let info = self.get_profile_info();
        let author = if info.name.trim().is_empty() {
            "Pendengar".to_string()
        } else {
            info.name
        };
        let msg = self.runtime.block_on(async {
            let sesi = debar_required_session().await?;
            match debar::send_message(
                &sesi.access_token,
                &room_code,
                &sesi.user_id,
                &author,
                &kind,
                stamp_code.as_deref(),
                &body,
            )
            .await
            {
                Ok(m) => Ok(m),
                Err(e) if is_debar_unauthorized(&e) => {
                    let fresh = debar_force_refresh()
                        .await
                        .ok_or_else(|| FfiError::baru("Sesi berakhir, silakan masuk kembali."))?;
                    debar::send_message(
                        &fresh.access_token,
                        &room_code,
                        &fresh.user_id,
                        &author,
                        &kind,
                        stamp_code.as_deref(),
                        &body,
                    )
                    .await
                    .map_err(|err| FfiError::baru(err.to_string()))
                }
                Err(e) => Err(FfiError::baru(e.to_string())),
            }
        })?;
        Ok(map_message(msg))
    }
}

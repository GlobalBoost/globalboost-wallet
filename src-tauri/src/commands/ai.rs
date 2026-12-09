//! Private AI Studio panel. All model traffic stays on this computer (or the user's
//! own network when they allow it); see the bsty-ai crate for the guard rules.

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use bsty_ai::{AiRelay, ChatMessage, ChatParams, ChatResult, Endpoint, SearchHit};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

fn relay(state: &AppState) -> AiRelay {
    AiRelay::new(state.settings().ai.scope)
}

#[tauri::command]
pub async fn ai_discover(state: State<'_, AppState>) -> AppResult<Vec<Endpoint>> {
    Ok(relay(&state).discover().await)
}

#[tauri::command]
pub async fn ai_models(state: State<'_, AppState>, base_url: String) -> AppResult<Vec<String>> {
    Ok(relay(&state).list_models(&base_url).await?)
}

#[derive(Clone, Serialize)]
struct Delta {
    job_id: String,
    delta: String,
}

/// Stream a reply. Pieces arrive as `ai-delta` events tagged with `job_id`;
/// the full text is returned at the end. `ai_cancel(job_id)` stops it.
#[tauri::command]
pub async fn ai_chat(
    app: AppHandle,
    state: State<'_, AppState>,
    job_id: String,
    base_url: String,
    model: String,
    messages: Vec<ChatMessage>,
    params: Option<ChatParams>,
) -> AppResult<ChatResult> {
    if messages.is_empty() || model.trim().is_empty() {
        return Err(AppError::new("ai", "Pick a model and write a message."));
    }
    let cancel = Arc::new(AtomicBool::new(false));
    state.ai_jobs.lock().unwrap().insert(job_id.clone(), cancel.clone());
    let r = relay(&state);
    let id = job_id.clone();
    let result = r
        .chat(&base_url, &model, &messages, &params.unwrap_or_default(), cancel, |d| {
            let _ = app.emit("ai-delta", Delta { job_id: id.clone(), delta: d.to_string() });
        })
        .await;
    state.ai_jobs.lock().unwrap().remove(&job_id);
    Ok(result?)
}

#[tauri::command]
pub fn ai_cancel(state: State<'_, AppState>, job_id: String) {
    if let Some(flag) = state.ai_jobs.lock().unwrap().get(&job_id) {
        flag.store(true, Ordering::Relaxed);
    }
}

/// Web search for the AI panel. Refused unless the user turned it on in Settings.
#[tauri::command]
pub async fn ai_web_search(state: State<'_, AppState>, query: String) -> AppResult<Vec<SearchHit>> {
    let s = state.settings();
    let proxy = state.proxy()?;
    Ok(relay(&state).search_searxng(s.ai.web_search, &s.ai.searxng_url, &query, proxy.as_deref()).await?)
}

//! Boostr video rooms. A room is https://boostr.live/join/<room>, opened in the system
//! browser so camera and microphone permissions stay with the browser, not the wallet.
//!
//! The UI turns what people type into a clean room name (src/lib/boostr.ts). This side
//! accepts only names that are already clean and builds the link itself, so this command
//! can never open anything other than a boostr.live room.

use crate::error::{AppError, AppResult};
use crate::state::AppState;
use tauri::State;

pub const JOIN_BASE: &str = "https://boostr.live/join/";
pub const MAX_ROOM_LEN: usize = 80;

/// The room link for a clean room name: 1 to 80 of A-Z, a-z, 0-9, `-` and `_`.
/// Every BSTY address already fits.
pub fn room_url(room: &str) -> AppResult<String> {
    let clean = !room.is_empty()
        && room.len() <= MAX_ROOM_LEN
        && room.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !clean {
        return Err(AppError::new(
            "bad_room",
            "Room names can use letters A to Z, numbers, dashes and underscores, up to 80 characters.",
        ));
    }
    Ok(format!("{JOIN_BASE}{room}"))
}

/// Open a Boostr room in the default browser. Works with the wallet locked or closed:
/// only the room name leaves the app, and it goes to the browser, not to the node.
#[tauri::command]
pub fn open_boostr_room(state: State<'_, AppState>, room: String) -> AppResult<String> {
    if !state.settings().boostr.enabled {
        return Err(AppError::new("boostr_off", "Boostr rooms are turned off. Turn them on in Settings > Boostr."));
    }
    let url = room_url(&room)?;
    open::that_detached(&url).map_err(|e| {
        AppError::new("open_failed", format!("Could not open your web browser ({e}). Copy the room link instead."))
    })?;
    // The room name is not logged: it can be an address.
    tracing::info!("opened a Boostr room in the browser");
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Vectors {
        vectors: Vec<Vector>,
    }
    #[derive(serde::Deserialize)]
    struct Vector {
        input: String,
        room: Option<String>,
    }

    /// The same vectors the UI tests use: whatever the UI produces, the backend accepts,
    /// and raw input with characters that are not URL-safe is refused. (The UI also
    /// trims leading and trailing dashes; such names are still safe, so both accept them.)
    #[test]
    fn accepts_what_the_ui_produces_and_nothing_raw() {
        let v: Vectors = serde_json::from_str(include_str!("../../../src/lib/boostr-vectors.json")).unwrap();
        assert!(v.vectors.len() > 20);
        let safe = |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        for t in v.vectors {
            if let Some(room) = &t.room {
                assert_eq!(room_url(room).unwrap(), format!("https://boostr.live/join/{room}"), "{room}");
                if !safe(&t.input) {
                    assert!(room_url(&t.input).is_err(), "raw input should be refused: {:?}", t.input);
                }
            } else {
                assert!(room_url(&t.input).is_err(), "{:?}", t.input);
            }
        }
    }

    #[test]
    fn address_rooms_keep_the_address_exactly() {
        for a in [
            "YEttXw73ax47DKexuaa5CB4vSoPWYAcHZB",
            "gb1qw508d6qejxtdg4y5r3zarvary0c5xw7k2j3wsu",
            "gb1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqjyrlsq",
        ] {
            assert_eq!(room_url(a).unwrap(), format!("https://boostr.live/join/{a}"));
        }
    }

    #[test]
    fn refuses_anything_that_could_change_the_link() {
        for bad in [
            "",
            "a/b",
            "a.b",
            "..",
            "a?b=c",
            "a#b",
            "a%2Fb",
            "a b",
            "a\nb",
            "é",
            "@evil.example",
            "a\\b",
            &"a".repeat(81),
        ] {
            assert!(room_url(bad).is_err(), "{bad:?}");
        }
        assert!(room_url(&"a".repeat(80)).is_ok());
    }
}

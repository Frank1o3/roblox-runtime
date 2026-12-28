//! Route Roblox WebView server joins into the already running client.

const MESSAGE_BUS: &str = "com/roblox/universalapp/messagebus/MessageBus";
const GAME_LAUNCH: &str = "Game.launch";
const MAX_JOIN_URL_BYTES: usize = 2048;

/// Forward a Roblox custom-scheme game URL through the engine's Game.launch
/// message. This avoids asking the desktop environment to start a second
/// Roblox process. Join options are copied only from known launch fields and
/// validated before they reach the engine.
#[allow(unsafe_code)]
pub fn join_from_webview(engine: &crate::LoadedEngine, url: &str) -> Result<(), String> {
    let launch = parse_game_url(url)?;
    let payload = launch.message_payload(&new_join_attempt_id()?)?;
    let publish = engine
        .symbol("Java_com_roblox_universalapp_messagebus_MessageBus_publishRaw")
        .ok_or_else(|| "Roblox MessageBus.publishRaw is unavailable".to_owned())?;
    let names = launch.message_field_names();
    eprintln!(
        "[deeplink] publishing Game.launch for place {} (payload keys: {})",
        launch.place_id,
        names.join(", ")
    );
    // SAFETY: publishRaw is the engine's static `(String, String) -> void`
    // JNI export. serde_json encoded every launch field in the payload.
    unsafe {
        crate::jni::game_activity::call_static_strings(
            publish,
            MESSAGE_BUS,
            &[GAME_LAUNCH, &payload],
        )
    }
    .map_err(|error| format!("publish Roblox Game.launch: {error}"))?;
    eprintln!(
        "[deeplink] Game.launch publish returned for place {}",
        launch.place_id
    );
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
struct GameLaunch {
    place_id: String,
    fields: Vec<(&'static str, String)>,
}

impl GameLaunch {
    fn message_field_names(&self) -> Vec<&'static str> {
        let mut names = vec!["placeId"];
        for (name, _) in &self.fields {
            if !names.contains(name) {
                names.push(name);
            }
        }
        if !names.contains(&"joinAttemptId") {
            names.push("joinAttemptId");
        }
        if !names.contains(&"referralPage") {
            names.push("referralPage");
        }
        names
    }

    fn add(&mut self, name: &'static str, value: String) -> Result<(), String> {
        if name == "placeId" {
            if self.place_id.is_empty() {
                validate_place_id(&value)?;
                self.place_id = value;
                return Ok(());
            }
            return Err("Roblox join URL repeats placeId".into());
        }
        if self.fields.iter().any(|(existing, _)| *existing == name) {
            return Err(format!("Roblox join URL repeats {name}"));
        }
        validate_field(name, &value)?;
        self.fields.push((name, value));
        Ok(())
    }

    fn message_payload(&self, generated_join_attempt_id: &str) -> Result<String, String> {
        if self.place_id.is_empty() {
            return Err("Roblox join URL has no placeId".into());
        }
        let place_id = self
            .place_id
            .parse::<u64>()
            .map_err(|_| "invalid placeId in Roblox join URL".to_owned())?;
        let mut payload = serde_json::Map::new();
        payload.insert("placeId".into(), serde_json::Value::from(place_id));
        let mut join_attempt_id = generated_join_attempt_id;
        let mut referral_page = "DeepLink";
        for (name, value) in &self.fields {
            match *name {
                "joinAttemptId" => join_attempt_id = value,
                "referralPage" => referral_page = value,
                _ => {
                    payload.insert((*name).into(), serde_json::Value::String(value.clone()));
                }
            }
        }
        payload.insert(
            "referralPage".into(),
            serde_json::Value::String(referral_page.to_owned()),
        );
        payload.insert(
            "joinAttemptId".into(),
            serde_json::Value::String(join_attempt_id.to_owned()),
        );
        serde_json::to_string(&payload)
            .map_err(|error| format!("serialize Roblox Game.launch payload: {error}"))
    }
}

fn new_join_attempt_id() -> Result<String, String> {
    use std::io::Read;

    let mut bytes = [0_u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .map_err(|error| format!("create Roblox join attempt id: {error}"))?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

fn parse_game_url(url: &str) -> Result<GameLaunch, String> {
    if url.len() > MAX_JOIN_URL_BYTES || !url.is_ascii() {
        return Err("Roblox join URL is too long or contains non-ASCII data".into());
    }
    let (scheme, payload) = url
        .split_once(':')
        .ok_or_else(|| "unsupported Roblox join URL".to_owned())?;
    if scheme.eq_ignore_ascii_case("roblox") || scheme.eq_ignore_ascii_case("robloxmobile") {
        return parse_mobile_url(payload);
    }
    if scheme.eq_ignore_ascii_case("roblox-player") {
        return parse_desktop_launch(payload);
    }
    Err("unsupported Roblox join URL".into())
}

fn parse_mobile_url(payload: &str) -> Result<GameLaunch, String> {
    let payload = payload.trim_start_matches('/');
    let query = match payload.split_once('?') {
        Some((path, query)) if path.eq_ignore_ascii_case("experiences/start") => query,
        Some(_) => return Err("unsupported Roblox experience URL path".into()),
        None if payload.contains('=') => payload,
        None => return Err("Roblox join URL has no query".into()),
    };
    let mut launch = empty_launch();
    for pair in query.split('&') {
        let (raw_name, raw_value) = pair
            .split_once('=')
            .ok_or_else(|| "malformed Roblox join URL query".to_owned())?;
        let name = decode_query_component(raw_name)?;
        let value = decode_query_component(raw_value)?;
        let Some(canonical) = canonical_field(&name) else {
            return Err("Roblox join URL contains an unsupported parameter".into());
        };
        launch.add(canonical, value)?;
    }
    require_place_id(launch)
}

fn parse_desktop_launch(payload: &str) -> Result<GameLaunch, String> {
    let mut launch_mode = None;
    let mut launcher_url = None;
    for field in payload.trim_start_matches('/').split('+') {
        let Some((key, value)) = field.split_once(':') else {
            continue;
        };
        match key.to_ascii_lowercase().as_str() {
            "launchmode" => launch_mode = Some(value),
            "placelauncherurl" => launcher_url = Some(value),
            // gameinfo is a one-time browser credential. The Android client
            // uses its own authenticated session and must not receive it.
            _ => {}
        }
    }
    if launch_mode.is_some_and(|mode| !mode.eq_ignore_ascii_case("play")) {
        return Err("Roblox desktop link is not a play launch".into());
    }
    let launcher_url =
        launcher_url.ok_or_else(|| "Roblox desktop link has no PlaceLauncher URL".to_owned())?;
    let launcher_url = percent_decode(launcher_url)?;
    let (origin_path, query) = launcher_url
        .split_once('?')
        .ok_or_else(|| "Roblox PlaceLauncher URL has no query".to_owned())?;
    if !is_place_launcher_endpoint(origin_path) {
        return Err("unsupported Roblox PlaceLauncher endpoint".into());
    }

    let mut launch = empty_launch();
    for pair in query.split('&') {
        let (raw_name, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        let name = decode_query_component(raw_name)?;
        if name.eq_ignore_ascii_case("request") {
            continue;
        }
        let Some(canonical) = canonical_field(&name) else {
            // PlaceLauncher adds request and attribution fields that are not
            // part of Game.launch. Unknown fields do not alter the selected
            // server; all known server-selecting fields are preserved below.
            continue;
        };
        let value = decode_query_component(raw_value)?;
        launch.add(canonical, value)?;
    }
    require_place_id(launch)
}

fn empty_launch() -> GameLaunch {
    GameLaunch {
        place_id: String::new(),
        fields: Vec::new(),
    }
}

fn require_place_id(launch: GameLaunch) -> Result<GameLaunch, String> {
    if launch.place_id.is_empty() {
        Err("Roblox join URL has no valid placeId".into())
    } else {
        Ok(launch)
    }
}

fn canonical_field(name: &str) -> Option<&'static str> {
    Some(match name.to_ascii_lowercase().as_str() {
        "placeid" | "id" => "placeId",
        "gameinstanceid" | "gameid" | "gamejobid" | "jobid" => "gameInstanceId",
        "accesscode" => "accessCode",
        "linkcode" | "privateserverlinkcode" => "linkCode",
        "reservedserveraccesscode" => "reservedServerAccessCode",
        "launchdata" => "launchData",
        "joinattemptid" => "joinAttemptId",
        "joinattemptorigin" => "joinAttemptOrigin",
        "referralpage" => "referralPage",
        _ => return None,
    })
}

fn validate_place_id(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 20
        || !value.bytes().all(|byte| byte.is_ascii_digit())
        || !value.parse::<u64>().is_ok_and(|place_id| place_id > 0)
    {
        return Err("invalid placeId in Roblox join URL".into());
    }
    Ok(())
}

fn validate_field(name: &str, value: &str) -> Result<(), String> {
    let valid = match name {
        "gameInstanceId" => {
            (1..=64).contains(&value.len())
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
        }
        "accessCode" | "linkCode" | "reservedServerAccessCode" => {
            (1..=128).contains(&value.len())
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        }
        "launchData" => (1..=1024).contains(&value.len()),
        "joinAttemptId" | "joinAttemptOrigin" | "referralPage" => (1..=256).contains(&value.len()),
        _ => false,
    } && !value.chars().any(char::is_control);
    if valid {
        Ok(())
    } else {
        Err(format!("invalid {name} in Roblox join URL"))
    }
}

fn is_place_launcher_endpoint(origin_path: &str) -> bool {
    let Some((scheme, authority_and_path)) = origin_path.split_once("://") else {
        return false;
    };
    let Some((host, path)) = authority_and_path.split_once('/') else {
        return false;
    };
    scheme.eq_ignore_ascii_case("https")
        && (host.eq_ignore_ascii_case("assetgame.roblox.com")
            || host.eq_ignore_ascii_case("www.roblox.com"))
        && path.eq_ignore_ascii_case("game/PlaceLauncher.ashx")
}

fn decode_query_component(value: &str) -> Result<String, String> {
    percent_decode(&value.replace('+', " "))
}

fn percent_decode(value: &str) -> Result<String, String> {
    let mut decoded = Vec::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let digits = bytes
                .get(index + 1..index + 3)
                .ok_or_else(|| "malformed escape in Roblox PlaceLauncher URL".to_owned())?;
            let high = hex_value(digits[0])
                .ok_or_else(|| "malformed escape in Roblox PlaceLauncher URL".to_owned())?;
            let low = hex_value(digits[1])
                .ok_or_else(|| "malformed escape in Roblox PlaceLauncher URL".to_owned())?;
            decoded.push(high * 16 + low);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| "Roblox join URL is not UTF-8".into())
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_desktop_launch, parse_game_url};

    #[test]
    fn accepts_current_www_place_launcher_case_and_game_job_id() {
        let payload = "1+launchmode:play+placelauncherurl:https%3A%2F%2Fwww.roblox.com%2FGame%2FPlaceLauncher.ashx%3Frequest%3DRequestGameJob%26placeId%3D12345%26gameJobId%3D01234567-89ab-cdef-0123-456789abcdef";
        let message = parse_desktop_launch(payload)
            .unwrap()
            .message_payload("11111111-1111-4111-8111-111111111111")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&message).unwrap(),
            serde_json::json!({
                "placeId": 12345,
                "gameInstanceId": "01234567-89ab-cdef-0123-456789abcdef",
                "referralPage": "DeepLink",
                "joinAttemptId": "11111111-1111-4111-8111-111111111111"
            })
        );
    }

    #[test]
    fn keeps_private_server_and_launch_data_fields_from_place_launcher() {
        let payload = "1+launchmode:play+gameinfo:opaque-ticket+placelauncherurl:https%3A%2F%2Fassetgame.roblox.com%2Fgame%2FPlaceLauncher.ashx%3Frequest%3DRequestPrivateGame%26placeId%3D987%26accessCode%3Dabc-123%26linkCode%3D0042%26launchData%3Dhello%2520world";
        let message = parse_desktop_launch(payload)
            .unwrap()
            .message_payload("11111111-1111-4111-8111-111111111111")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&message).unwrap(),
            serde_json::json!({
                "placeId": 987,
                "accessCode": "abc-123",
                "linkCode": "0042",
                "launchData": "hello world",
                "referralPage": "DeepLink",
                "joinAttemptId": "11111111-1111-4111-8111-111111111111"
            })
        );
    }

    #[test]
    fn supports_mobile_launch_fields_and_case_insensitive_schemes() {
        let message = parse_game_url(
            "ROBLOXMOBILE://placeId=42&gameId=01234567-89ab-cdef-0123-456789abcdef&launchData=%7B%22map%22%3A2%7D&joinAttemptId=attempt-1",
        )
        .unwrap()
        .message_payload("11111111-1111-4111-8111-111111111111")
        .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&message).unwrap(),
            serde_json::json!({
                "placeId": 42,
                "gameInstanceId": "01234567-89ab-cdef-0123-456789abcdef",
                "launchData": "{\"map\":2}",
                "referralPage": "DeepLink",
                "joinAttemptId": "attempt-1"
            })
        );
    }

    #[test]
    fn preserves_client_accepted_game_instance_and_join_metadata_keys() {
        let launch = parse_game_url(
            "roblox://experiences/start?placeId=42&gameInstanceId=01234567-89ab-cdef-0123-456789abcdef&joinAttemptId=11111111-1111-4111-8111-111111111111&joinAttemptOrigin=GameDetails",
        )
        .unwrap();
        let message = launch
            .message_payload("22222222-2222-4222-8222-222222222222")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&message).unwrap(),
            serde_json::json!({
                "placeId": 42,
                "gameInstanceId": "01234567-89ab-cdef-0123-456789abcdef",
                "referralPage": "DeepLink",
                "joinAttemptId": "11111111-1111-4111-8111-111111111111",
                "joinAttemptOrigin": "GameDetails"
            })
        );
        assert_eq!(
            launch.message_field_names(),
            [
                "placeId",
                "gameInstanceId",
                "joinAttemptId",
                "joinAttemptOrigin",
                "referralPage"
            ]
        );
    }

    #[test]
    fn accepts_current_mobile_experience_path_and_url_encodes_values() {
        let message = parse_game_url(
            "roblox://experiences/start?placeId=42&launchData=hello+there&linkCode=0042",
        )
        .unwrap()
        .message_payload("11111111-1111-4111-8111-111111111111")
        .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&message).unwrap(),
            serde_json::json!({
                "placeId": 42,
                "linkCode": "0042",
                "launchData": "hello there",
                "referralPage": "DeepLink",
                "joinAttemptId": "11111111-1111-4111-8111-111111111111"
            })
        );
    }

    #[test]
    fn maps_private_server_link_code_to_the_engine_link_code_field() {
        let message = parse_game_url("roblox://placeId=42&privateServerLinkCode=0042")
            .unwrap()
            .message_payload("11111111-1111-4111-8111-111111111111")
            .unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&message).unwrap(),
            serde_json::json!({
                "placeId": 42,
                "linkCode": "0042",
                "referralPage": "DeepLink",
                "joinAttemptId": "11111111-1111-4111-8111-111111111111"
            })
        );
    }

    #[test]
    fn rejects_duplicate_or_malformed_server_selection_instead_of_falling_back() {
        for url in [
            "roblox://experiences/start?placeId=1&placeId=2",
            "roblox://experiences/start?placeId=1&gameInstanceId=not-a-job-id!",
            "roblox://experiences/start?placeId=0",
            "roblox://experiences/start?placeId=1&unknownServerCode=x",
        ] {
            assert!(parse_game_url(url).is_err(), "{url}");
        }

        let bad_job = "1+launchmode:play+placelauncherurl:https%3A%2F%2Fwww.roblox.com%2FGame%2FPlaceLauncher.ashx%3FplaceId%3D1%26gameId%3Dbad%21";
        assert!(parse_desktop_launch(bad_job).is_err());
    }

    #[test]
    fn rejects_untrusted_place_launcher_authorities_and_paths() {
        for endpoint in [
            "https%3A%2F%2Froblox.com%2FGame%2FPlaceLauncher.ashx%3FplaceId%3D1",
            "https%3A%2F%2Fwww.roblox.com.attacker.test%2FGame%2FPlaceLauncher.ashx%3FplaceId%3D1",
            "https%3A%2F%2Fwww.roblox.com%3A8443%2FGame%2FPlaceLauncher.ashx%3FplaceId%3D1",
            "https%3A%2F%2Fwww.roblox.com%2FGame%2FOther.ashx%3FplaceId%3D1",
        ] {
            let payload = format!("1+launchmode:play+placelauncherurl:{endpoint}");
            assert!(parse_desktop_launch(&payload).is_err(), "{endpoint}");
        }
    }

    #[test]
    fn desktop_ticket_is_not_forwarded_to_the_authenticated_android_client() {
        let url = "roblox-player:1+launchmode:play+gameinfo:opaque+placelauncherurl:https%3A%2F%2Fwww.roblox.com%2FGame%2FPlaceLauncher.ashx%3FplaceId%3D42";
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(
                &parse_game_url(url)
                    .unwrap()
                    .message_payload("11111111-1111-4111-8111-111111111111")
                    .unwrap()
            )
            .unwrap(),
            serde_json::json!({
                "placeId": 42,
                "referralPage": "DeepLink",
                "joinAttemptId": "11111111-1111-4111-8111-111111111111"
            })
        );
    }

    #[test]
    fn generated_join_attempt_id_is_a_version_four_uuid() {
        let id = super::new_join_attempt_id().unwrap();
        assert_eq!(id.len(), 36);
        assert_eq!(id.as_bytes()[14], b'4');
        assert!(matches!(id.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
        assert!(
            id.bytes()
                .enumerate()
                .all(|(index, byte)| matches!(index, 8 | 13 | 18 | 23) == (byte == b'-'))
        );
    }
}

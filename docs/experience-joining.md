# Experience joining: investigation and implementation

## Finding

Rusty BLOX does not construct Roblox's server HTTP or WebSocket handshake. The
Android client in `libroblox.so` owns that network work. Rusty BLOX starts the
app bridge, restores the selected Roblox session before starting the Lua
application, then forwards WebView-originated joins through the in-process
`MessageBus.publishRaw` API.

The primary defect was the message route used after the app shell was already
running. Rusty BLOX published `Linking.detectURL` for a user click inside the
WebView. Cordial's current investigation reports that this message is dropped
on a healthy signed-in shell, while a `Game.launch` message published after
sign-in joined in all four measured attempts. Rusty BLOX now publishes
`Game.launch` directly with a numeric place id, a generated UUID-v4 join
attempt id, the `DeepLink` referral page, and supported server / launch fields.

The previous URL parser also accepted only `placeId` and `gameInstanceId`, and
could lose server or launch fields. It silently ignored some malformed server
ids, which could turn a selected-server request into a general place request.
The WebView shim rebuilt a link from only `placeId` and `instanceId`. Those
input-preservation defects are addressed separately by parsing, validating,
and translating recognized fields into the measured `Game.launch` shape.

This route is the strongest cause found for late WebView joins. It does not
establish the cause of a generic experience load hanging after the client
begins its network handshake. No current Roblox session logs or credentials
were available in this workspace, so the broader failure was not reproduced.

## Lifecycle traced in Rusty BLOX

1. Roblox's website calls `Roblox.Hybrid.Game.launchGame` in the embedded
   WebView. The injected shim builds a `roblox://experiences/start` link while
   retaining recognized launch fields.
2. The WebKit navigation policy accepts that custom scheme only when the
   current page is a Roblox host. It queues the URL as a `WebViewEvent::Join`.
3. The desktop event loop takes the event and validates the URL. The desktop
   `gameinfo` ticket is deliberately dropped; the running Android client uses
   its restored `.ROBLOSECURITY` session.
4. Rust translates `gameInstanceId` to the engine's `gameId` field and builds a
   JSON `Game.launch` payload. It supplies a UUID-v4 `joinAttemptId` and
   `referralPage: "DeepLink"` when those fields are absent.
5. The runtime calls Roblox's `MessageBus.publishRaw` JNI export with message
   id `Game.launch`. A successful JNI return proves the publish call returned;
   it does not prove the app shell accepted the launch.
6. Roblox's app shell handles the launch and starts the experience. The
   compatibility layer records `gameActivity_onExperienceStart`.
7. Roblox reports completion through `NativeHelper.onGameLoaded` or
   `NativeGLJavaInterface.gameLoadedCallback`. The runtime records either
   callback as a game-loaded event.

The Android client performs Roblox authentication and server traffic. The
host's APK updater and saved-cookie identity lookup are separate HTTPS flows;
neither is the place-join handshake.

## Changes made

- Translate supported `roblox`, `robloxmobile`, and `roblox-player` URLs into
  the measured `Game.launch` message shape.
- Preserve place, game instance, access code, link code, reserved server access
  code, launch data, and join-attempt fields.
- Reject malformed and duplicate server-selecting fields rather than joining a
  different server without telling the user.
- Keep the browser `gameinfo` ticket out of the already-authenticated Android
  client and out of logs.
- Keep logs to place ids and field names. The host records experience-start
  and game-loaded callback phases. If a start has no load callback, it emits a
  reminder every 30 seconds with the Roblox client log channels to inspect.
  This watchdog observes callbacks; it does not retry or change Roblox
  networking behavior.

## Reference comparison

Reference checkouts were clean on `main` before synchronization and are now at
these fetched default-branch commits:

| Repository | Previous commit | Updated commit |
|---|---|---|
| Cordial | `46f906376535400f8c610d73d78a35d519649cb9` | `895ca781c7bfd5ea0f2d57c99bed4eea6101d83a` |
| Eclipse | `4857816ccab029b5aaf587cccef69c3cf1d75592` | `0cbb357e652a16e5b3623ab01dc92da0a0470616` |
| Mocktail | `8423a4c43c4cfdce14510408c77b5239ebc49417` | unchanged |

| Area | Rusty BLOX | Cordial | Eclipse | Mocktail |
|---|---|---|---|---|
| Initialization | Host imports APKs, maps `libroblox.so`, initializes JNI / GameActivity and App Bridge. | Rust launcher and runtime initialize an Android client; join links are validated before runtime dispatch. | Rust launcher provisions signed APKs and starts the Android client with its compatibility runtime. | Native C++ Android compatibility runtime loads the Android client and bridges platform services. |
| Experience joining | WebView join URLs are validated and translated to `Game.launch` in the current process. | Validates desktop links and translates supported launch fields; current investigation found `Linking.detectURL` dropped on a signed-in shell and measured `Game.launch` succeeding after sign-in. | Parses supported public/private links and forwards the original validated launch request into its runtime. | Subscribes to Roblox's ExperienceProtocol `Game.launch` message and passes a typed launch request to its sink. |
| Networking | Roblox's `libroblox.so` performs the server handshake; Rusty BLOX has no join HTTP/WebSocket client. | Roblox's Android client performs the join. Cordial also has browser-account / ticket flows, which are sign-in integration. | Roblox's Android client performs the join; the launcher observes Roblox client logs for join lifecycle events. | Roblox's Android client performs the join; the bridge carries app launch requests and WebView cookie changes. |
| Authentication | Named local profiles restore Roblox cookies before `nativeAppBridgeStartLuaAppDM`; WebKit receives its own session cookie for Roblox pages. | Browser sign-in and profile/session management; the optional one-time game ticket is not carried by default. | Roblox sign-in runs through the client WebView; official APK files are signature-checked. | WebView cookie bridge synchronizes Roblox cookies into the Android client. |
| Runtime communication | In-process JNI and MessageBus call; no second Roblox process. | Launcher/runtime process boundary with a validated join-url argument; runtime calls engine JNI. | Desktop URL handler forwards a link to Eclipse and avoids losing it on single-instance restart. | JNI MessageBus subscription and callback objects deliver launch requests into native runtime state. |
| Process management | One host process owns the window, engine, JNI VM state, and event pump. | Shell manages its runtime process and browser-account flow. | Launcher owns startup/update and URL-handler re-entry. | C++ application/runtime owns engine and callback lifetimes. |
| Error handling | URL validation errors are returned; JNI publish and later experience callbacks are logged. The watchdog distinguishes start from load completion. | Refuses unsafe or unpreservable server links and has structured client-log parsing. | Validates link kinds and reports startup failures; parses join, joined-server, and load-time records. | Typed JSON validation rejects invalid launch payloads before dispatch. |

Adopted behavior: translate validated WebView links to the measured in-process
`Game.launch` payload, preserve server selection and launch parameters, reject
malformed selected-server data, and log lifecycle phases without logging
credentials. The browser `gameinfo` ticket remains out of the already
authenticated Android client. Eclipse's separate launcher/process management
does not match Rusty BLOX's in-process architecture.

## Verification limits

The runtime README records earlier manual release runs that reached and ran an
experience, including a later saved-session run after asset-manager fixes.
Those are historical observations, not a live test of this change. There are
no Roblox logs in the current local data directory, and this session did not
have a live authenticated Roblox launch to reproduce the reported wait.

URL translation and watchdog state transitions have unit coverage. Cordial
reports four of four successful `Game.launch` attempts after sign-in, while
`Linking.detectURL` did not launch in that setup. A live Rusty BLOX join is
still needed to verify this implementation and each preserved field. When a
join stalls after `experience start`, inspect Roblox's `FLog::Network`,
`FLog::GameJoinLoadTime`, and `FLog::Output` entries alongside the new host
phase logs. A `Game.launch publish returned` log only confirms that the JNI
call returned; it does not prove that the experience or server connection
succeeded.

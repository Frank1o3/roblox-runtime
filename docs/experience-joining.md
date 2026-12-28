# Experience joining: investigation and implementation

## Finding

Rusty BLOX does not construct Roblox's server HTTP or WebSocket handshake. The
Android client in `libroblox.so` owns that network work. Rusty BLOX starts the
app bridge, restores the selected Roblox session before starting the Lua
application, then forwards WebView-originated joins through the in-process
`MessageBus.publishRaw` API.

The first defect was the message route used after the app shell was already
running. Rusty BLOX published `Linking.detectURL` for a user click inside the
WebView. Cordial's separate investigation reports that this message is dropped
on a healthy signed-in shell, while its `Game.launch` message joined in four
measured attempts. That result did not verify Rusty BLOX's payload schema. The
latest Rusty BLOX WebView attempt reaches `MessageBus.publishRaw`, then Roblox
logs `Unexpected key in JSON for NotificationType::LAUNCH_GAME`. Rusty BLOX's
payload renamed `gameInstanceId` to `gameId`. Zword's analysis of the installed
client shows that this notification accepts `gameInstanceId` and `referralPage`,
but not `gameId`. The bridge now preserves the accepted `gameInstanceId` key;
the corrected payload still needs a live retest.

The previous URL parser also accepted only `placeId` and `gameInstanceId`, and
could lose server or launch fields. It silently ignored some malformed server
ids, which could turn a selected-server request into a general place request.
The WebView shim rebuilt a link from only `placeId` and `instanceId`. Those
input-preservation defects are addressed separately by parsing, validating,
and preserving the client's recognized `Game.launch` field names.

This explains why the reported WebView attempt never became a client-side
DeepLink join. It does not establish the cause of the separate Home-originated
experience load hanging after the client begins its network handshake. The
Home logs below narrow that stall to after the replicator is created, but do
not establish its cause.

## Roblox log supplied on 2026-12-28

The later user-supplied client and host logs describe a different path from the
WebView fix above. The client reports `referral_page:Home`; the host log has no
`[deeplink]` publish. This was a join initiated from Roblox Home, so changing
`Linking.detectURL` to `Game.launch` cannot fix this particular run.

The client log records `NetworkClient:Create`, a completed RbxTransport
handshake, an accepted connection, a created player replicator, and an assigned
peer id. It then has no nonzero game-loaded callback before the user stopped
the run. The return to Home and the later network close occur during that
manual stop; they are not evidence of a Roblox server disconnect. The log
therefore narrows the stall to after transport acceptance and replicator
creation, before a loaded experience is reported. It does not distinguish a
missing server snapshot from a later client/runtime initialization problem.

The host log also exposed a diagnostic false positive: Roblox reports
`onGameLoaded` / `gameLoadedCallback` with place id 0 for app-shell transitions.
The watchdog previously treated those callbacks as completed joins. It now
counts only callbacks with a nonzero place id. The early HTTP 401/403 entries
precede the logged-in event; a separate 60-second request to a private 10.x
address times out shortly before the join, but this log does not identify it as
the game-server connection. The `Unsafe call with no engine context` entry
occurs during the user's return-to-Home teardown.

## Two new attempts and the WebView publish

The two newest client logs each show a Home-originated join for the same place:
`referral_page:Home`, then `NetworkClient:Create`, a completed RbxTransport
handshake, an accepted connection, and a created replicator. The second
session was manually returned to Home after about 123 seconds. Neither log
records a DeepLink-originated start.

The accompanying host log later shows the WebView server selection being
forwarded at 17:54:24 local time. The host logs `Game.launch publish returned`,
but the client log at 17:54:47 reports
`Unexpected key in JSON for NotificationType::LAUNCH_GAME` and has no later
join start. That is an asynchronous client-side payload rejection, not proof
that the launch worked. Zword's analysis of the client parser shows that
`gameInstanceId` and `referralPage` are accepted keys, but `gameId` is not.
Rusty BLOX's serializer had renamed the selected instance field to `gameId`; it
now preserves `gameInstanceId`. The client log omits the rejected key text, so
a fresh run is still needed to confirm the correction end to end.

## Lifecycle traced in Rusty BLOX

1. Roblox's website calls `Roblox.Hybrid.Game.launchGame` in the embedded
   WebView. The injected shim builds a `roblox://experiences/start` link while
   retaining recognized launch fields.
2. The WebKit navigation policy accepts that custom scheme only when the
   current page is a Roblox host. It queues the URL as a `WebViewEvent::Join`.
3. The desktop event loop takes the event and validates the URL. The desktop
   `gameinfo` ticket is deliberately dropped; the running Android client uses
   its restored `.ROBLOSECURITY` session.
4. Rust builds a JSON `Game.launch` payload with the recognized server / launch
   fields, keeping `gameInstanceId` under that exact key. It supplies a UUID-v4
   `joinAttemptId` and defaults `referralPage` to `"DeepLink"` when absent.
5. The runtime calls Roblox's `MessageBus.publishRaw` JNI export with message
   id `Game.launch`. A successful JNI return proves the publish call returned;
   it does not prove the app shell accepted the launch.
6. Roblox's app shell handles the launch and starts the experience. The
   compatibility layer records `gameActivity_onExperienceStart`.
7. Roblox reports completion through `NativeHelper.onGameLoaded` or
   `NativeGLJavaInterface.gameLoadedCallback`. The runtime records a callback
   as a game-loaded event only when its place id is nonzero; place zero is also
   used for app-shell transitions.

The Android client performs Roblox authentication and server traffic. The
host's APK updater and saved-cookie identity lookup are separate HTTPS flows;
neither is the place-join handshake.

## Changes made

- Translate supported `roblox`, `robloxmobile`, and `roblox-player` URLs into
  the `Game.launch` message and keep the client's recognized field names.
- Preserve place, game instance, access code, link code, reserved server access
  code, launch data, and join-attempt fields.
- Preserve `gameInstanceId` rather than renaming it to `gameId`, which the
  client's `LAUNCH_GAME` parser rejects. The corrected shape has not yet had a
  live retest.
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
| Experience joining | WebView join URLs are validated and translated to `Game.launch` in the current process. | A separate runtime investigation found `Linking.detectURL` dropped on a signed-in shell and measured `Game.launch` succeeding after sign-in; that result does not validate Rusty BLOX's payload schema. | Parses supported public/private links and forwards the original validated launch request into its runtime. | Subscribes to Roblox's ExperienceProtocol `Game.launch` message and passes a typed launch request to its sink. |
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
Those are historical observations, not a live test of the WebView change. The
2026-12-28 log is a live Home-originated join, but the user stopped it before
the client reported a loaded place. It therefore does not verify the WebView
path or identify why the Home-originated join waited after server connection.

URL translation and watchdog state transitions have unit coverage. Zword's
analysis of the installed client identifies `gameId` as an unsupported
`LAUNCH_GAME` key and `gameInstanceId` as the accepted field; Rusty BLOX now
preserves that name. A live WebView join with the corrected payload is still
needed. For the Home-originated stall, the next useful capture needs higher-
detail network logging around the interval after `Connection accepted` and
before the user stops the run. A `Game.launch publish returned` log only
confirms that the JNI call returned; it does not prove that the app shell
accepted the launch.

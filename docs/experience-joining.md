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

## Earlier Home attempts and the WebView publish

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
now preserves `gameInstanceId`. The later WebView run below shows the corrected
payload was accepted and the client began joining the requested place. It still
does not establish that the selected server id itself was honored or that the
experience finished loading.

## Latest WebView-selected server attempt on 2026-12-28

The host capture records the WebView page loading, then
`forwarding Roblox WebView server join to the running client` and publishing
`Game.launch` for place `299659045` with `gameInstanceId` in the payload. The
Player log,
`2.749.0.1427_20261228T230639Z_Player_64926_last.log`, records
`referral_page:DeepLink` for that same place and no `Unexpected key in JSON`
rejection. The client calls `launchUGCGame`, enters the `UGCGame` stage, and
reports that the experience scripts are loaded. It then creates
`NetworkClient`, completes the RbxTransport handshake, accepts the server
connection, creates a player replicator, initializes its schema, and assigns
peer id 638. The WebView launch payload is therefore accepted through server
connection, though the logs do not prove Roblox honored the specific selected
server id or loaded the experience.

The user returned to the app about 23 seconds after that connection. The log
records `returnToLuaApp`, `Client:Disconnect`, then the app-shell callback
`onGameLoaded: placeId:0`. It contains no callback for place `299659045` and no
server timeout or disconnect before the manual return. `Join snapshot timer` is
a metric in the network log, not a game-loaded confirmation. The later
`Sent play session success` belongs to the return-to-app transition.

The older 22:46 Home attempt is the one that actually reached Roblox's timeout:
at 308 seconds the client logged `Lost connection to server due to timeout` and
entered `IASPE`. The separate 60-second HTTP/WebSocket timeout to
`10.110.101.222:5052` happened much earlier while the RbxTransport connection
remained open for over four more minutes, so this log does not identify that
private-address request as the game-server connection or the direct cause of
the timeout. The 23:03 Home attempt was manually stopped after 138 seconds.

The local reference projects do not establish the missing cause. Cordial's
handover says it implemented five experience lifecycle callbacks and the
callback set did not change its separate 60-second disconnect. Mocktail's
network readiness gate treats the target-place callback as a later milestone
after the accepted connection, replicator, and schema events; that is a useful
diagnostic boundary, not evidence that a callback is the cause. Cordial now
defaults to its `roblox-app` device profile, but its platform notes say that
profile did not explain its earlier disconnect and do not establish an
in-experience loading effect. Rusty BLOX still defaults to `pc-windows-11`, as
shown by this run's `ROBLOX Windows App` user agent. That difference is a
possible controlled comparison, not a demonstrated fix.

## `roblox-app` profile run

The next host capture, from a launch with
`RBX_RUNTIME_DEVICE_PROFILE=roblox-app`, confirms that the override took
effect: InitParams reports `platform=Android` and a `RobloxApp` user agent.
The host again reports no target-place callback at 30 seconds. After that
reminder, the engine tries `android/os/Debug.isDebuggerConnected()` and reads
`android/os/Build` fields `BOARD`, `BOOTLOADER`, `BRAND`, `DEVICE`,
`FINGERPRINT`, `HARDWARE`, `MODEL`, `PRODUCT`, `TAGS`, and `USER`. At that
point Rusty BLOX answered only `Build.MANUFACTURER` and `Build.VERSION.SDK_INT`;
the remaining observed lookups returned JNI defaults. Cordial's reference
implements these fields and answers `isDebuggerConnected()` with false. Rusty
BLOX now implements the same observed surface, sourcing model/device/product
from the configured profile and using `roblox-runtime` for build labels that
do not describe actual host Android hardware. This closes a confirmed JNI gap,
but the first host-only capture did not prove that it caused the loading stall.
The next run produced a matching Player log, recorded below.

## Follow-up `roblox-app` run with Player log

The 2026-12-29 UTC run used `RBX_RUNTIME_DEVICE_PROFILE=roblox-app` and joined
place `299659045` from Home. The host output no longer reports unresolved
`android/os/Debug.isDebuggerConnected()` or Android `Build` field lookups, so
the compatibility implementation is active. It still reports no target-place
game-loaded callback at every watchdog interval through 301 seconds after
experience start.

The matching Player log records `NetworkClient:Create`, selects
`RbxTransport`, completes its handshake with UDMUX address `128.116.48.33`
port `62119`, accepts the connection, creates a replicator, assigns peer id
`106`, and logs `Join snapshot timer: 1.231261`. It never records a nonzero
`onGameLoaded` callback. At Player-log elapsed time `345.294` seconds, about
`300.6` seconds after the join at elapsed time `44.695`, Roblox disconnects
with `Lost connection to server due to timeout`. The host's leave callback
follows about ten seconds later. This confirms launch dispatch and an accepted
server connection, but the experience still does not finish loading.

There is also a 60-second HTTP/WebSocket timeout to
`http://10.110.101.222:5052`. That private-address request is distinct from the
logged RbxTransport UDMUX endpoint; the log does not identify it as the game
connection or establish that it caused the timeout. A Wayland
`wl_shm.create_pool` bad-file-descriptor error occurs during process shutdown,
after the leave and return callbacks, so it does not explain the earlier
network timeout.

## Two attempts in one run on 2026-12-29

The Player log `2.749.0.1427_20261229T002017Z_Player_5686e_last.log` contains
two joins to place `299659045`. The first has an empty `referral_page`, starts
at elapsed time `16.911`, is accepted at `17.074`, assigns peer id `146`, and
logs `Join snapshot timer: 0.454402`. The client returns to the app at
`83.696` and disconnects at `83.709`, about 66.8 seconds after the join. There
is no server-timeout entry before that manual return.

The second is a WebView `DeepLink` join. The host records `Game.launch`, and
the Player log records the launch request, then joins the same place and the
same job id (`0da489e1-21f5-45e4-8e6e-6fff9a34cd0f`) through the same UDMUX
endpoint. It is accepted at elapsed time `101.984`, assigns peer id `151`, and
logs `Join snapshot timer: 0.796071`. The client disconnects at `123.488`,
about 21.7 seconds later. Again, there is no nonzero game-loaded callback or
server-timeout entry before the manual return. Both paths reach the same
post-acceptance stall; the second was stopped too early to confirm whether it
would later hit Roblox's timeout.

During the first attempt, the same private-address HTTP/WebSocket request to
`10.110.101.222:5052` times out at elapsed time `60.99`, while the game-server
RbxTransport remains connected until the user's return at `83.7`. This makes
the request a separate symptom in this capture; its role is still unknown.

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
  client's `LAUNCH_GAME` parser rejects. The latest DeepLink attempt proceeds
  into `UGCGame` and connects to the target server, verifying dispatch through
  server acceptance; it does not verify a loaded experience.
- Answer the observed Android `Build` fields and `Debug.isDebuggerConnected`
  queries in both JNI compatibility paths with profile-consistent values.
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
Those are historical observations, not evidence that the current join works.
The latest Home-originated and WebView `DeepLink` attempts both reached server
acceptance but were manually stopped before a nonzero game-loaded callback.
The earlier `roblox-app` run did reach Roblox's timeout about 300 seconds after
server acceptance. The Build/debugger compatibility responses are active in
these later attempts, so they did not by themselves resolve the stall. The
cause remains unconfirmed.

Reference evidence does not show the same failure in the other projects.
Cordial's notes describe a separate 60-second disconnect that its lifecycle
callbacks did not change, as well as a distinct launch-message issue that
`Game.launch` fixed in its measured attempts. Eclipse's notes cover launch
forwarding and log parsing but do not record this post-acceptance timeout.
Mocktail's readiness gate is a design reference, not a verified end-to-end
Roblox join. These comparisons cannot establish a shared cause.

URL translation and watchdog state transitions have unit coverage. Zword's
analysis of the installed client identifies `gameId` as an unsupported
`LAUNCH_GAME` key and `gameInstanceId` as the accepted field; the latest
WebView-selected server attempt confirms the payload is accepted and reaches
server connection. This verifies dispatch through server acceptance, not the
selected instance or experience load. For the remaining stall, the next useful
capture needs higher-detail network and DataModel progress around the interval
after `Connection accepted` and before return or timeout. A `Game.launch publish
returned` log only confirms that the JNI call returned; it does not prove that
the app shell accepted the launch.

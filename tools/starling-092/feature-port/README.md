# 0.9.2 feature restoration — work in progress

This directory is **not used by the shipping Preview build**. It is not a
finished port and must not be represented as restoring either feature.

`apply-foundation.sh` applies work in progress to a disposable tree prepared by
`../prepare.sh`. It adds account-store operations for renewing a permitted saved
account without selecting it, and saving a helper name without changing the active
profile. The original 0.9.2 online-only and allowed-provider restrictions remain. A
nonblocking single-worker helper identity preparation module and account-specific
skin upload are prepared, along with resource-generation and leader-lease guards;
no additional gameplay session is started by them.

The verification port currently includes bounded packet queue, packet field/NBT
editing modules, dialog constructors, an opt-in connection hook, and codec field
tracing. A fail-closed experimental login path and local-only dialog dispatch are
prepared, but normal sessions never enable them and no control is exposed in the game. The port is **not yet wired
into the actual 0.9.2 network path**, is incomplete, and must not be treated as a
security gate. The upstream 0.9.2 tree has no legacy protocol adapter, so the old
adapter-specific queue handling requires an explicit port if such support returns.
The new field tracing does not yet propagate into every upstream subreader path.

Remaining: finish packet decoding/tracing adaptation, connect the actual network
writer and early login path, handle generation/teardown/cancellation and preframed
writes, then port verification UI/settings and localizations. For multiaccount,
port UI, session orchestration, independent gameplay lifecycles, skin scoping and
controls into the reorganized 0.9.2 architecture. Do not remove existing license,
ownership or account-provider restrictions.

A future APK must retain resource export, use versionCode above 17, match the
existing Preview signing key and retain its package ID. Do not release a partially
ported APK. The dedicated workflow compiles only and does not run tests or upload an
APK. No functional tests are run as part of this work, per the user's request.

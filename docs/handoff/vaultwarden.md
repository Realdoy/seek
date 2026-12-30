# Your own Vaultwarden in Seek

Owner, 2026-12-27: "let me connect my bitwarden vaultwarden with seek". Released in 2.3.0.

## What it does
- Settings > Passwords > "Your own password server": address, email, master password, then a code if the account has a second
  step (authenticator app, email, YubiKey). Passkey or Duo as the only second step: not possible here, Seek says so.
- The vault's logins fill in like Seek's own, are in the key menu ("name · Vaultwarden") and in the list (shown and copied after
  Windows Hello, changed only on the server's page). Same host and name in both: the vault's counts.
- "Save password?": a changed password goes where the login already is; a new login goes into the vault ("Save new passwords there").
  If the vault can't be reached, a new login can go into Seek's own list instead ("Save in Seek" on the card, 2026-12-30).
- The vault's own rules: "Host" and "Exact" match only there, "Never" and patterns not at all, bin and archive left out,
  "master password re-prompt" asks Windows Hello each time and is never filled in by itself (no Hello or PIN: refused).
  Shared logins (organisations) work; one shared with a hidden password fills in but isn't shown.

## How (src-tauri/src/bitwarden.rs)
- Chosen over the Bitwarden extension: that one already works on Windows, but costs memory all the time, isn't there on Linux, and
  Seek's own card and key button wouldn't know the vault.
- Speaks Bitwarden's own language to the server: a key is made from the master password (PBKDF2 or Argon2id, weak settings refused);
  the server only gets a hash. The master password is never kept.
- `bitwarden.bin`: the vault's key, the sign-in and a copy of the logins, sealed like passwords.bin. "Stay unlocked" off: only address and email.
  The server signs Seek out (sessions ended, password changed): the copy goes, and only the master password is asked again.
- No timer: read again when a sign-in page asks and the copy is over 15 minutes old. Server off: the copy still fills in.
- https only, except at home (192.168..., .local, Tailscale). An untrusted certificate is refused. Redirects aren't followed.
- A change sends the whole entry back (the server replaces it), so it is read fresh first and everything else goes back as it was.
- Not in Seek's sync, one per profile. bitwarden.com accounts are refused with a pointer to the extension: never tried.

## Tested (2026-12-28, on Linux)
- A real Vaultwarden 1.38.0 with made-up accounts, entries made and read back with Bitwarden's own `bw` 2026.11.2: both kinds of master key,
  authenticator code (wrong, right, remembered), shared login, new, changed (notes, fields, one-time code and history stay), renewed
  sign-in, ended session. `SEEK_TEST_VAULT=https://localhost:8222 cargo test real_vaultwarden -- --ignored` (SEEK_TEST_CODE: the code).
  It needs accounts me@test.example / "correct horse battery" and argon@test.example / "Pässwörd staple" with the entries the test names.
- A real Seek on Linux: connected in Settings, page filled, new login saved through the card, restart with the server off: still there.
- tools/ui-tests/vault.js.
- Not tried: Windows itself (only compiled for it), the owner's server, codes by email and YubiKey, older Vaultwarden versions.

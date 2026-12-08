# walgit v1 — implementation plan

Companion to [specs/v1.md](specs/v1.md). The spec says what to build; this file says in what order, and what "done" means for each step.

Working agreement: all code and all environment setup are written by hand by the author. The assistant reviews and guides and writes no code. A step is finished when its "Done when" list holds and the diff has been reviewed against the cited spec sections.

## Status

- [ ] 0. Environment and skeleton
- [ ] 1. Store
- [ ] 2. Index model
- [ ] 3. Git plumbing layer
- [ ] 4. HTTP and fetch
- [ ] 5. Receive-pack, local only
- [ ] 6. WAL commit
- [ ] 7. Reconcile, locks, lifecycle
- [ ] 8. CLI
- [ ] 9. Concurrency
- [ ] 10. Fault injection
- [ ] 11. Eviction
- [ ] 12. Acceptance run

## Decisions

| Topic | Decision | State |
|---|---|---|
| Hypervisor | QEMU (hvf) managed by libvirt on the macOS host | decided |
| Guest | Ubuntu 26.04 arm64 cloud image, configured by cloud-init | decided |
| Dev loop | Edit and run in-process (`FakeWalStore`) tests on macOS; run MinIO and abort tests in the VM | decided |
| Step order | Fetch (step 4) before receive-pack (step 5) | decided |
| MinIO source | Local clone of the archived `minio/minio`, built from source at the last release tag (see step 0.6) | decided |
| `WalStore` dispatch | Generics (static dispatch). Trait methods return `impl Future<Output = …> + Send` so callers can require `Send` futures without boxing. No `dyn WalStore`. Bounds on `Self` still open. | decided in step 1 |
| Extra crates | Added in the step that first uses them, not up front | proposed |

## Open spec issues

Each is resolved in the step named, and the spec is amended there if the finding holds.

| # | Issue | Resolve in |
|---|---|---|
| S1 | §6.1 omits the probe POST: for pushes above `http.postBuffer` (1 MiB) the client first POSTs a body of just `0000` to `git-receive-pack` and expects 200 with an empty result. From memory of `remote-curl.c` (`probe_rpc`); unverified. | 5 |
| S2 | §11 in-process crash is weaker than `abort()` when cleanup lives in `Drop`. Push-path cleanup must be explicit, and a fault must skip it. | 10 (constrains 5 and 6) |
| S3 | Stale `*.lock` files are unlikely to come from crashing walgit alone: the `update-ref` child should see stdin EOF and roll back its own locks. Unverified. §7.3 step 2 needs a test that plants lock files by hand. | 3 (verify), 7 (test) |
| S4 | The `WalStore` trait in §4 is not dyn-compatible and carries no `Send` bound; axum handlers need `Send` futures. **Resolved in step 1:** generics, with `Send` futures declared in the trait; §4 amended. | 1 |
| S5 | AC6 cannot be driven by stock `git push`; it needs a raw client that sends pkt-line commands plus a `git pack-objects` pack. | 10 (encoder from 5) |
| S6 | §2 assumes MinIO is installable. Upstream archived the open-source server and removed all community binaries (see step 0.6). | 0 |

## Steps

### 0. Environment and skeleton

Facts checked on 2026-12-02:

- Host: macOS arm64, 14 cores, 36 GiB RAM. Homebrew `qemu` 11.1.3 with the `hvf` accelerator. Homebrew `libvirt` 12.10.0, installed during step 0.1. `mkisofs` is available from `cdrtools`.
- libvirt session capabilities for `aarch64`: emulator `/opt/homebrew/bin/qemu-system-aarch64`, domain types `qemu` and `hvf`, machine `virt` (canonical `virt-11.1`), EFI firmware supported.
- UEFI firmware shipped with Homebrew QEMU: `/opt/homebrew/share/qemu/edk2-aarch64-code.fd`, with `edk2-arm-vars.fd` as the variable-store template.
- Guest image: `ubuntu-26.04-server-cloudimg-arm64.img`, release 20261108, from `https://cloud-images.ubuntu.com/releases/26.04/release/`. SHA-256 `cf3b8472b84e7de37cdc2d2e9a9bf82b3edf0ab97113a1422eff048f26688e2f`. Its manifest lists git 2.53.0 (the spec needs ≥ 2.45 for `--ref-format`), cloud-init 26.2 and curl 8.18.0.
- MinIO: `dl.min.io/server/minio/release/...` and the `mc` client downloads return HTTP 410 with a notice that the open-source projects are archived. The GitHub repository `minio/minio` is archived; its last release tag is `RELEASE.2025-10-15T17-29-55Z` (commit `9e49d5e7a648f00e26f2246f4dc28e6b07f8c84a`). That tag's `go.mod` declares `go 1.24.0` with toolchain `go1.24.8` and has no `replace` directives. Ubuntu 26.04 packages `golang-go` 1.26; the host has Go 1.23.1, which is older than the module requires.

#### 0.1 Host tooling

- Install libvirt from Homebrew. Done: `virsh -c qemu:///session version` reports libvirt 12.10.0 and running hypervisor QEMU 11.1.3.
- No daemon needs starting by hand: `virsh` on the session URI spawns `virtqemud --timeout=120` on demand, without `brew services`.
- Set `LIBVIRT_DEFAULT_URI=qemu:///session` so `virsh` uses the session instance by default.
- Keep VM artefacts in a `vm/` directory in the repo (domain XML, cloud-init files, provisioning notes) and keep disk images outside git.

#### 0.2 Disk and seed

- Download the cloud image and verify the SHA-256 above.
- Create a qcow2 overlay backed by the cloud image, sized about 40 GiB. cloud-init grows the root filesystem on first boot.
- Write NoCloud `user-data` and `meta-data`: one user with your SSH public key and passwordless sudo, a hostname, an instance id.
- Build the seed ISO with volume label `cidata`. The label is how cloud-init finds it.

#### 0.3 Prove the boot with plain QEMU

Do this before involving libvirt, so QEMU problems and libvirt problems stay separate.

- `qemu-system-aarch64` with `-accel hvf`, machine `virt`, `-cpu host`, the two pflash drives (code read-only, a private copy of the vars template), the overlay and the seed as virtio block devices, user-mode networking with one host forward to guest port 22, and `-nographic`.
- Pass: cloud-init finishes on the serial console and SSH with your key works.
- Checked on 2026-12-03 with this device set on a scratch overlay and the real seed ISO: cloud-init reported `DataSourceNoCloud [seed=/dev/vdb]` and finished in about 30 seconds, the guest got `10.0.2.15`, the user and its authorized key were created, the four packages installed (Go 1.26.8), and `sshd` answered through the host forward. An interactive SSH login was not tested: the host key `~/.ssh/id_ed25519` is passphrase-protected and was not loaded in the agent.
- Both firmware files are exactly 64 MiB, which is what the `virt` machine requires of each pflash drive.
- Shut the guest down cleanly. Keep the overlay for step 0.4: cloud-init has already run, and the cloud image boots from the firmware's fallback path, so libvirt's fresh NVRAM copy is enough.

#### 0.4 libvirt domain

Hand-write the domain XML and `virsh define` it. It needs:

- `type='hvf'`, architecture `aarch64`, machine `virt`, host-passthrough CPU, 4 vCPUs, 8 GiB.
- Emulator `/opt/homebrew/bin/qemu-system-aarch64`.
- pflash loader pointing at the code image, and an NVRAM element with the vars template.
- Overlay disk and seed ISO on the virtio bus. The `virt` machine has no IDE controller, so a classic CD-ROM device does not work without a SCSI controller.
- A pty serial console for `virsh console`. No graphics.
- Networking: user-mode with a host forward to guest port 22 only.

Expected friction, all from memory and unverified on this host:

- libvirt has no bridge or NAT networks in session mode on macOS, and its native port-forward element belongs to the Linux-only passt backend. The usual route is the `qemu:commandline` XML namespace carrying `-netdev user,...,hostfwd=...` and a matching virtio-net device.
- `qemu.conf` may need the security driver disabled and ownership management turned off.
- The GIC version may need to be stated explicitly under `features`.

Pass: `virsh start`, `virsh console` shows the login prompt, SSH works, `virsh shutdown` stops it cleanly, and a second `virsh start` boots the same disk.

#### 0.5 Guest provisioning

- Packages: a C toolchain (`build-essential`), `golang-go` (only for building MinIO), `rsync`.
- rustup, with the toolchain pinned by `rust-toolchain.toml` in the repo to the host's version (cargo 1.95.0).
- `/var/lib/walgit/repos`, owned by your user.
- Verify in the guest: `git --version` ≥ 2.45; `git http-backend` exists under `git --exec-path`; `git init --bare --ref-format=files` works.
- Record every provisioning command in `vm/`, so the VM can be rebuilt.

#### 0.6 MinIO

- Keep a local clone of `https://github.com/minio/minio` on the host, outside this repo, checked out at tag `RELEASE.2025-10-15T17-29-55Z`. Confirm `HEAD` is the commit recorded above. The clone is the copy that survives if the upstream repository disappears.
- Build in the guest, natively for linux/arm64, with the guest's Go 1.26. Get the source there the same way as walgit's (step 0.8).
- The tag's Makefile `build` target reduces to `CGO_ENABLED=0 go build -tags kqueue -trimpath` with version ldflags generated by `buildscripts/gen-ldflags.go`. Its `checks` prerequisite is not needed for a build. Not yet attempted; the build is memory-hungry, which is one reason for 8 GiB.
- The clone alone is not self-contained: dependencies still come from the Go module proxy at build time. `go mod vendor` in the clone removes that dependency if you want it gone.
- Install the binary to `/usr/local/bin/minio`, and record the commit and `minio --version` output in `vm/`.
- Run it as a systemd unit under a dedicated user: data in `/var/lib/minio`, credentials in an environment file, API bound to `127.0.0.1:9000`.
- Create the bucket. The `mc` client is gone too; `curl --aws-sigv4` can sign S3 requests without extra tooling.
- Re-run the spec's §2 check by hand against this build, and record the build and the results in `vm/`:
  1. PUT with `If-None-Match: *` on a new key → 200.
  2. The same PUT again → 412.
  3. PUT with `If-Match: <wrong etag>` → 412.
  4. PUT with `If-Match: <current etag>` → 200, and the ETag changes.
- Risk accepted: this build is unmaintained and receives no security fixes. It listens on guest loopback only.

#### 0.7 Reaching the guest from the host

- User-mode networking forwards to the guest's network address, not to its loopback. walgit (`127.0.0.1:8080`, spec §3) and MinIO (`127.0.0.1:9000`) are therefore not reachable through QEMU host forwards.
- Use SSH local forwards for 8080 and 9000 over the one forwarded SSH port. Put them in an `~/.ssh/config` host entry.
- Pass: from macOS, a signed request to `127.0.0.1:9000` reaches MinIO in the guest.

#### 0.8 Source sync

- Baseline: `rsync` the working tree to the guest over SSH, excluding `target/` and `.git/`.
- Set `CARGO_TARGET_DIR` in the guest to a guest-local path. Never share `target/` between macOS and Linux.
- Optional later: a 9p shared folder through libvirt. virtiofs is not available on a macOS host.

#### 0.9 Skeleton

- Split the crate into `src/lib.rs` and `src/main.rs`. Tests must be able to construct the server in-process (spec §11).
- Declare the `fault-injection` cargo feature, empty for now.
- Add `rust-toolchain.toml`.
- `.gitignore`: `.DS_Store` and any image paths. Decide whether `.idea/` is tracked; four of its files are currently staged.
- First commit.

#### Done when

- `virsh start` brings up the guest, and SSH and both local forwards work.
- MinIO runs under systemd and the four conditional-write probes give the listed results.
- `cargo test` and `cargo build --features fault-injection` exit 0 on macOS and in the guest.
- `vm/` holds enough to rebuild the VM from the cloud image.
- The repo has its first commit.

### 1. Store (§4, AC1)

- `WalStore` trait, `FakeWalStore`, `S3WalStore`.
- One contract test suite, generic over the store, run against both. The S3 run is gated on environment variables.
- The error type separates `PreconditionFailed`, `UnknownOutcome` (timeout, 5xx: the write may or may not have applied) and `Failed(String)` (everything else). §6.4 branches on exactly this.
- Define the fake's fault hooks now (forced 412, latency, apply-then-timeout). They are used in step 10.
- Resolve S4.

Done when: AC1 passes on macOS against the fake and in the guest against MinIO.

### 2. Index model (§5, §9, §3)

Pure code, no I/O.

- Index, entry and update types with a serde round trip matching the JSON in §5.
- `apply(push)`: `seq + 1`, snapshot update, zero OID means delete, entry appended.
- `replay(n)`: ref state at `seq = n`.
- Old-value conflict check against a snapshot.
- Repo-name validator. Config struct with the §3 defaults.

Done when: unit tests pass, including `replay(seq) == refs` and the name edge cases `.`, `..`, `x.git`, 100 characters and 101 characters.

### 3. Git plumbing layer (§6.3 steps 2, 3, 5, 6, 8; §7.1)

No HTTP. Run each command by hand in a shell first, then wrap it.

- `git init --bare --ref-format=files`; `for-each-ref`.
- `index-pack --stdin --fix-thin --strict` into a staging directory with `GIT_OBJECT_DIRECTORY` and `GIT_ALTERNATE_OBJECT_DIRECTORIES`; parse the printed pack hash.
- List the OIDs in an `.idx`.
- The `rev-list --objects --stdin --not --all` connectivity check.
- Move pack files into `objects/pack`, `.idx` last.
- An `update-ref --stdin` session over held pipes: `start`, updates, `prepare`, then `commit` or `abort`. Read git's replies to know whether `prepare` succeeded.
- Every spawn uses an isolated git environment: no user or system config.
- Verify S3: kill the parent while a session is prepared and see whether lock files remain.

Done when, on temporary repos:

- a thin pack is completed by `--fix-thin`;
- a pack whose commit has a parent that is neither in the pack nor reachable from a ref is rejected by the connectivity check;
- two sessions on the same ref: the second `prepare` fails;
- two sessions on disjoint refs: both prepare and both commit;
- no loose objects exist after any operation.

### 4. HTTP and fetch (§8, §9)

- axum routes and repo-name validation.
- CGI bridge to `git http-backend`: environment from §8, request body to stdin, CGI headers parsed from stdout, the remainder streamed as the response.
- 403 for dumb HTTP, 404 for a missing repo.
- The test harness, reused by every later step: server on port 0, temporary cache root, stock `git` client with isolated config.

Done when: clone and fetch of a hand-seeded bare repo work with `protocol.version=0` and `protocol.version=2`.

### 5. Receive-pack, local only (§6.1; §6.3 without steps 4 and 7)

- pkt-line codec.
- Advertisement built from `for-each-ref`, including the empty-repo line and the capability list.
- Command parser: capabilities after the NUL on the first line; `shallow` lines rejected.
- Request body streamed to a temporary file; object count read from the pack header to detect zero-object packs.
- Pipeline: stage → connectivity check → move → prepare → commit → `report-status`, wrapped in side-band when negotiated.
- Cleanup on rejection is explicit, not `Drop`-based (S2).
- Resolve S1.

Done when: AC2 passes against local state only — push-to-create, branches, tags, deletes, `--force` — plus a push larger than 1 MiB and a multi-ref push in which one ref fails and the others report `atomic push failed`.

### 6. WAL commit (§6.3 steps 4 and 7; §6.4; §7.4)

- Upload the pack to `repos/<name>/wal/<pack-hash>.pack`.
- CAS loop with jittered exponential backoff, up to 10 attempts.
- In-memory `(index, etag)` cache, monotonic by `seq`.
- The set of `push_id`s generated by this process.
- Creation through `If-None-Match: *` with `seq = 1`.
- The reconcile mark is only set here; step 7 consumes it.

Done when:

- after every push in the AC2 tests, the index in the fake store equals the local refs (invariants 1, 4, 5);
- every row of the §6.4 table has a test scripted through `FakeWalStore`: 412 then success, response lost, foreign entry on a disjoint ref, foreign entry on the same ref, attempts exhausted.

### 7. Reconcile, locks, lifecycle (§7.2–7.4)

- Per-repo registry: `RwLock`, reconcile mark, last-access time.
- Request entry: if the repo is marked, take the exclusive lock, reconcile, downgrade to shared.
- Reconcile steps 1–7 of §7.3. Write steps 4–6 as one primitive over a prefix of entries; `materialize` reuses it.
- Startup marks every existing local repo.

Done when:

- AC3 passes on the fake: wipe the cache root, restart over the same `Arc` store, clone, `git fsck --full`;
- a repo with hand-planted `*.lock` files, a leftover unreferenced pack and a leftover staging directory is clean after reconcile.

### 8. CLI (§13)

- `serve`, `ls`, `show`, `verify`, `materialize`.
- Inspector commands are read-only against the store.

Done when: AC3 is complete, including `materialize --at <seq>` plus `git fsck --full` for every `seq`, run once in the guest against MinIO.

### 9. Concurrency (§6.5, AC4)

- Tests: K parallel pushes to K distinct branches; K parallel pushes to one branch from the same base.
- Fix whatever they expose.

Done when: AC4 passes in a loop of repeated runs, not once.

### 10. Fault injection (§11; AC5, AC6, AC7)

- Fault points behind the `fault-injection` feature: `after_upload`, `after_move`, `after_prepare`, `after_cas`, `after_local_commit`, `before_report`.
- `cas_response_lost` in `FakeWalStore`.
- In-process crash and restart over the same store and cache root, without running cleanup (S2).
- `WALGIT_FAULT=<point>:abort` and a harness in the guest that restarts the binary.
- Raw push client for AC6 (S5).
- Foreign-writer tests for AC7.

Done when: AC5 passes for every fault point in both modes; AC6 and AC7 pass.

### 11. Eviction (§7.5, AC8)

- Sweeper on an interval; idle check; exclusive lock; idle re-check; delete the local directory.

Done when: AC8 passes, including eviction waiting for an in-flight push.

### 12. Acceptance run

- Full suite in the guest against MinIO.
- Check off AC1–AC8 and the five invariants of spec §10.
- Amend the spec for every open spec issue that was confirmed.

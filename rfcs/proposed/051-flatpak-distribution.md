# RFC 051: Flatpak distribution, and what a sandbox changes

**Status:** **Accepted by the project owner, 2026-10-22** (*"Accepted."*).
**Re-sequenced 2026-11-22:** the owner dropped the AUR (*"I dropped AUR support
idea. Alternatively, we will publish on Flathub."*), so §5's "after the AUR"
no longer applies and Flathub is arama's Linux channel. **§0 is a gate that
comes before any work here.** No implementing task has been written. Acceptance
of the RFC is not authorization of work, per the project's standing rule.
**Raised by:** the owner, 2026-10-21 — *"I got interested in publishment on
FlatPak via GitHub. It will bring the product to a broader range of Linux
users."*
**Relates to:** [RFC 030](../done/030-distribution-and-version-contracts.md),
[RFC 032](../done/032-ffmpeg-absence-contract.md),
[RFC 041](../done/041-application-data-locations.md),
[RFC 042](./042-windows-store-distribution.md)

## Summary

Flathub is how most Linux desktop users install software, so the reach argument
is right. **arama turns out to be unusually close to sandbox-ready** — three of
the things that most often block a Flatpak are already correct in our code, by
accident rather than design, and two more were produced in the last fortnight
for other reasons.

What is left is **three decisions**, not a procedure. This RFC states them. It
does not propose a timeline; §5 sets the order, behind the §0 gate.

## 0. Gate — Flathub's generative-AI policy (added 2026-11-22)

> Read by the architect 2026-11-22 from
> <https://docs.flathub.org/docs/for-app-authors/requirements#generative-ai-policy>
> (the page carries no date). Quoted in fragments; **the owner should read the
> section in full before deciding.**

- *"Submitters must disclose any AI-generated code, documentation, packaging,
  or other material they know or reasonably believe is included in the
  application or its Flathub packaging."* The disclosure names the affected
  parts and their approximate extent.
- *"Flathub manifests must not contain AI-generated or AI-assisted content.
  Disclosure does not exempt manifests from this restriction."*
- AI tools must not open or automate the submission pull request, or write its
  commit messages, description, review comments or replies.
- Other disclosed material *"is evaluated at reviewer discretion"*. Reviewers may
  reject a submission for the extent or role of generated material, and
  disclosure creates no presumption of acceptance. Undisclosed or misrepresented
  material may lead to rejection, and repeated violations to a permanent ban.

**What this means for arama.** A large share of arama's code, tests,
documentation and RFCs has been written by AI agents (the
architect and the dev team) under the owner's direction and review. So:

1. **A Flathub submission must disclose that, accurately**, and it may be
   rejected for it. That is a risk to weigh before any work starts, not after.
2. **The manifest, the PR and every reply must be the owner's own work.** No
   task here may produce them, and the architect may not draft them. The
   architect may explain requirements and answer questions; the policy allows AI
   for research and discussion when no generated material is included.
3. **The cargo sources manifest** is produced by Flathub's own recommended
   community tool (flatpak-builder-tools), which is not an AI. It is run by the
   owner.

**The decision before anything else:** proceed on these terms, perhaps after
asking Flathub's reviewers in advance (by the owner, in the owner's own words),
or choose another route (§5).

## 1. What already works, verified rather than assumed

| Concern | Finding | Checked |
|---|---|---|
| Folder selection | `rfd` 0.17's default features are `xdg-portal` + `wayland`, and its backend talks to `org.freedesktop.portal.Desktop` directly | `rfd-0.17.2/src/backend/xdg_desktop_portal/portal/` |
| Data locations | `ProjectDirs::from("", "", "arama")` resolves through `XDG_DATA_HOME`, which Flatpak redirects to `~/.var/app/<id>/data` | `env/src/dir.rs:47` |
| ffmpeg | Discovery scans `PATH`; a bundled ffmpeg at `/app/bin` is on the sandbox `PATH`, so `FfmpegLocationPreference::Auto` finds it | `env/src/config/settings/ffmpeg_location.rs`, sidecar discovery |
| Runtime libraries | All twelve `dlopen`'d sonames (dbus, EGL, vulkan, wayland, X11, xcb, Xcursor, Xi, xkbcommon…) are in `org.freedesktop.Platform` | T054's derived list, re-confirmed in T060 |
| Screenshots | Eight at 1560×1020, EN + JA | T057 |
| Icon | 32/48/64/128/256 plus a 300×300 source | T056 |
| Privacy text | Required because the app requests network | `PRIVACY.md` |

**Portal-based folder selection is the important one.** It means arama can ask
for a directory through the portal rather than holding `--filesystem=home`, which
is both the better design and the thing Flathub reviewers look for.

**The ffmpeg concern dissolves, and RFC 032 is untouched.** Bundling ffmpeg in
the Flatpak is the *packager* including it, exactly as a distro package does —
arama still never downloads or installs it on the user's behalf, which is what
RFC 032 actually forbids. No code change.

## 2. The three decisions

### 2.1 The offline build, and its per-release cost

Flathub builds are network-isolated. Every one of **705 crate dependencies**
must be declared as a source, generated by `flatpak-cargo-generator.py` into a
large JSON manifest that is **regenerated for every release**. `aws-lc-sys` and
`candle` additionally need `cmake`, `nasm` and `perl` present in the SDK.

**This is the real engineering cost and it recurs.** The owner excluded CI
automation for packaging; Flathub adds a channel with a per-release mechanical
step that is unpleasant to do by hand and easy to do stale.

**The decision:** accept a recurring manual step, or revisit the
CI-automation exclusion for packaging generally. Deferring it means the first
stale release is how we find out.

### 2.2 `root_dir_path` persistence — convenience, not correctness

> **Corrected 2026-10-24. The original version of this section was wrong**, and
> the owner accepted this RFC partly on the strength of it. It claimed arama
> would "display a library root it remembers and silently be unable to read it",
> indistinguishable from an empty directory, and that this already happened on
> every platform with an unmounted share or a removed drive.
>
> **arama already detects this and says so.** The claim was asserted from
> `settings.rs:42` without reading the startup path. Verified since:

`env/src/config/settings.rs:42` persists `root_dir_path: String` and reopens it
on launch — and `startup_dir_node` (`app/src/core.rs:462`) checks it before
anything else. Both failure modes are already handled and surfaced:

| Case | `Path::is_dir()` | What the user gets |
|---|---|---|
| Missing, unmounted share, removed drive | `false` | `startup.root_dir_unavailable` — *"Startup folder unavailable / The saved folder cannot be opened. Choose another folder to start indexing"*, with the path |
| Present but unreadable (permission denied) | `true`, `read_dir` fails | `startup.root_scan_warning`, via `swdir::WalkError::Io` which documents covering *"read_dir failing outright (e.g. permission denied, not found)"*, with the path |

Both keys exist in **both** locales, both are pushed as startup toasts through
`push_startup_notices` (`core.rs:242`), and `dir_node: None` stops indexing from
starting on a bad root. Verified empirically: a missing directory gives
`is_dir() == false`; a `chmod 000` directory gives `is_dir() == true` with
`read_dir` failing — so the two notices cover the two cases between them.

**So the honest-failure requirement is already met, on every platform, today.**
There is no defect here and no cross-platform work to schedule.

**What remains is Flatpak-only and is convenience, not correctness.** A
portal-granted path may not be re-openable after a restart, so a sandboxed arama
would show the "Startup folder unavailable" notice and ask the user to pick the
folder again — correct behaviour, and irritating every launch.

**Options, for the Flatpak work only:**

- **(a) Use the portal's persistent permissions**, so the grant survives a
  restart and the notice does not fire. The right answer; the most work.
- **(b) Accept re-picking.** Honest, already implemented, mildly annoying.
- **(c) `--filesystem=home`.** Removes the sandbox's point; Flathub review
  discourages it and it contradicts §1's portal finding. Rejected.

**Recommendation: (a), scoped inside the Flatpak work.** Nothing here is
liftable into a separate cross-platform task, which is what the corrected
version of this section changes.

### 2.3 Network permission for the model download

The Flatpak needs `--share=network`, because the first run downloads two models
from `huggingface.co`. This is allowed and common, but it is declared in the
manifest and reviewers ask about it.

**We are well placed to answer:** `PRIVACY.md` already states exactly what the
connection is, what is not sent, and that analysis afterwards needs no network.
The AppStream metainfo should carry the same statement so it is visible before
install, not after.

**The decision is whether that is acceptable at all**, or whether Flatpak should
ship models in the image. Shipping them would add ~605 MB to the Flatpak, remove
the network permission, and conflict with
[RFC 021](../done/021-clip-safetensors-source-strategy.md)'s sourcing strategy
and with [RFC 046](./046-audio-model-fidelity.md), which may change which model
is shipped at all. **Recommendation: download at runtime, as today.** Revisit
only if RFC 046 lands on a much smaller model.

## 3. What Flathub requires that we do not have

- **An AppStream metainfo file** — `io.github.nabbisen.arama.metainfo.xml`, with
  summary, description, launchable, developer, content rating, release history
  and screenshots. The screenshots and the description text exist; the file does
  not.
- **A desktop file and icons named for the app ID.** Ours are `arama.desktop`
  and `arama.png`; Flatpak wants `io.github.nabbisen.arama.*`. Mechanical. With
  the AUR dropped, it becomes the one Linux naming scheme (§5).
- **The app ID itself.** `io.github.nabbisen.arama` is available to a
  GitHub-hosted project **without owning a domain** — which matters, because a
  domain would mean registration details, and the owner has been explicit about
  not creating new exposure of that kind.

## 4. Non-goals

- **CUDA.** The Flatpak is CPU-only. The CUDA variant stays a GitHub asset; this
  is the same reasoning RFC 042 reached for the Store.
- **Replacing the GitHub release assets.** Flathub is an additional channel.
- **Automating Flathub submission.** Out of scope: the owner excluded packaging
  automation, and §0 forbids AI tools in the submission; §2.1 is where that gets revisited if it
  is going to be.
- **Bundling the AI models.** §2.3.

## 5. Sequencing (rewritten 2026-11-22)

> The original section sequenced this after the AUR packages went live. The
> owner dropped the AUR on 2026-11-22, so that reasoning is void. It is kept in
> git history.

1. **§0 decided by the owner.** If the answer is not to proceed, the
   alternatives are: a `.flatpak` bundle or a self-hosted Flatpak repository
   published with arama's own releases (no Flathub review, much less reach), or
   no Flatpak at all (the GitHub release tarballs remain the Linux channel).
2. **App-side readiness, shipped in an arama release**, because Flathub builds
   from a tagged source:
   - the Linux application id becomes `io.github.nabbisen.arama`
     (`app/src/core.rs:179`, today `"arama"`), with a desktop file and icons
     named for it. With the AUR gone this is the only Linux naming scheme, not a
     third;
   - the AppStream metainfo;
   - §2.2's portal decision.

   This is arama's own code and documentation, and is disclosed like the rest.
3. **Phase 0 on a real Flatpak build**, run by the owner, with the architect
   answering questions:
   - does a folder chosen through the portal survive a restart (§2.2)? This is
     unconfirmed: the portal spec says documents added by the FileChooser *"stay
     accessible across sessions"*, but not in what form, and `rfd` 0.17 exposes
     no persistence option;
   - how ffmpeg and ffprobe get into the sandbox (§1's *"bundled ffmpeg at
     `/app/bin`"* is unverified: whether the runtime's ffmpeg extension ships the
     programs or only the libraries could not be confirmed).
4. **The submission**, by the owner.

## 6. Acceptance

- A Flatpak builds offline from a generated cargo sources manifest, on
  Flathub's own infrastructure.
- The folder picker works through the portal, without `--filesystem=home`.
- A remembered root that is no longer accessible produces a distinct, stated
  condition — never an empty gallery (§2.2, and this holds on every platform).
- Video similarity works out of the box, with bundled ffmpeg found by `Auto`
  discovery and **no arama code change** to the sidecar.
- Models download on first run, with the network permission declared and
  explained in the metainfo.
- The metainfo validates and the listing shows the T057 screenshots.

## 7. Open questions

- **Does a Flatpak diverge from the documented ffmpeg contract in a way users
  should be told about?** On Flatpak video works immediately; everywhere else
  the user installs ffmpeg themselves. That is a better experience and an
  inconsistency at the same time. It is a documentation question, not a code
  one, but it should be answered deliberately rather than discovered.
- **Who owns the per-release update?** Flathub's external-data-checker can open
  the PR automatically for a GitHub-release-driven manifest; whether to use it
  is §2.1's decision in another form.

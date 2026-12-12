# Native NoMount daemon integration

This port brings KazeSU's NoMount transport, module planner, diagnostics and
management commands into Next. The source reference is KazeSU commit
`295d49656dd079a00106231550678c08153bdf88`. The native Exynos driver is provided
by the kernel's `fs/nomount/`; it is not copied into this submodule.

The supported protocol starts at API 23: 4096-byte page-aligned payloads,
24-byte rule headers, 18-byte delete headers, and the kernel-supplied opaque
GET_LIST continuation cursor. API 22's count-based rule pagination is not used.
The driver is probed before use; this port never attempts to load a replacement
NoMount LKM or rewrite a module's vermagic.

## Boot ownership

The default mode is `auto`. At the existing mount stage, after module
post-fs-data scripts and properties:

- An enabled metamodule keeps ownership of filesystem injection.
- Otherwise, a usable native NoMount driver handles enabled modules.
- Without either provider, no filesystem injection is attempted.

Explicit `nomount` mode rejects an enabled metamodule or an unavailable driver.
`off` disables daemon-owned NoMount injection while preserving an enabled
metamodule's existing mount path. Safe mode never injects. Provider selection
errors or failed injection do not fall through to another mount provider.
Root module scripts remain trusted code and can make filesystem changes of
their own; the ownership guard cannot control arbitrary third-party scripts.

Change modes for the next boot:

```sh
ksud nomount set-mode auto
ksud nomount set-mode nomount
ksud nomount set-mode off
```

The mode is stored separately from KazeSU's mount-provider configuration in
`/data/adb/ksu/nomount_mode`. Reboot after changing providers.

## Commands

```sh
ksud nomount status --json
ksud nomount inject --dry-run --verbose
ksud nomount inject
ksud nomount list --json
ksud nomount clear
ksud nomount hot-load MODULE_ID
ksud nomount hot-unload MODULE_ID
ksud nomount uid list --json
ksud nomount uid set 10001 10002
ksud nomount uid isolated on
```

Mutating commands acquire a nonblocking exclusive lock and refuse safe mode,
disabled NoMount, or an enabled metamodule owner. Reads and dry runs do not
change the kernel. UID configuration is persisted atomically and applied before
boot injection; an exclusion failure aborts the update.

The planner respects `disable`, `remove` and `skip_mount`. Later module IDs win
path collisions. Hot operations reconcile the complete ordered plan; unloading
one module restores another module's rule at an overlapping path. Protected
directory replacement is restricted as in KazeSU. Backing paths follow the
kernel's LOOKUP_FOLLOW semantics, including symlink aliases.

Accepted rule records are compared with complete requested records and a data
path is verified. A partial update or data-path verification failure attempts
to restore the previous rules; failed rollback attempts a final clear and
reports the error. The driver has no atomic batch transaction, so concurrent
filesystem readers can observe intermediate changes. Switching providers and
module sets is safest across a reboot.

## Validation and deployment

Validation includes an ARM64 Android daemon build and host tests covering
wire layout, batching, opaque cursors, stuck cursors, UID controls, lifecycle
markers, collision precedence, safe-mode ownership, operation locking, partial
failure recovery and backing-path aliases. Device boot testing and live VFS
redirection verification still require the matching Exynos device.

The full host suite includes an existing test requiring an embedded GKI
KernelSU module (`aarch64/android12-5.10_kernelsu.ko`). That release asset is not
present in this source checkout. The complete server suite passed using the
official v3.4.2 release asset as a temporary host-test fixture, verified against
SHA256 `9978f9f6b791d9cae8ccab204b4084bb5f5cda5e7641c01809429a93f046a970`.
The fixture was removed before the final native Android daemon build; it is
not loaded or shipped as a native-kernel dependency. Without that fixture, run
the remaining suite with:

```sh
cargo test -- --skip lkm_image::tests::embedded_module_uses_release_asset_layout
```

When building with the AOSP Rust toolchain's Android standard library, use
`CARGO_PROFILE_RELEASE_PANIC=abort`. Use the NDK ARM64 linker and Android Rust
target for the daemon; do not install a host-test executable on the phone.

The kernel stores this implementation as a pinned Git submodule at
`KernelSU-Next`, fetched from
`git@github.com:RessurectedRemix/KernelSU-Next.git`, branch `exynos9820-susfs`.
KazeSU remains a separate pinned submodule. A Next kernel needs its matching
Next daemon and manager; this change does not replace the KazeSU daemon in a
running system or add a dedicated NoMount settings screen to Next's manager.

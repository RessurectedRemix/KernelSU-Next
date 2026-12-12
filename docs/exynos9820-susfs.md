# Exynos9820 built-in SUSFS integration

This branch connects KernelSU-Next to the native SUSFS implementation already
present in the Exynos9820 7.3 kernel. It does not build or load the separate
`kernel/susfs` guard module. The KazeSU integration patch is the starting point;
SELinux context resolution uses Next's compatibility wrappers.

The integration preserves UID flags, package-filter refresh, post-fs-data
monitor startup, cached SELinux SIDs, and SELinux status-page linkage. A missing
SID is not accepted as a matching domain.

The KazeSU mount-view implementation is included with feature ID 16. Its toggle
is checked while rendering each record, including for previously opened files.
Readers opened while disabled retain wrappers so enabling applies to them too.
Hook setup failures leave the feature disabled. Buffered seq-file data is not
regenerated until a rewind. This filters proc mount views; it does not change
filesystem access permissions.

Use a daemon built from this branch to control the feature:

```sh
ksud feature check mount_hide
ksud feature set mount_hide 0
ksud feature set mount_hide 1
```

The feature registry accepts `mount_hide` and `16`; a dedicated manager settings
screen is not added by this port. Use the Next manager/userspace for a Next
kernel image. Manager migration and modules still need device validation.

Only built-in `CONFIG_KSU=y` is supported by this integration. Kbuild rejects
module builds because open mount-file callbacks can retain pointers after exit.
KSU selects `CONFIG_HEADERS_INSTALL` so a clean output directory builds Next's
embedded preinit runner instead of silently disabling it.

The kernel repository keeps KazeSU under `KernelSU` and this implementation under
`KernelSU-Next`. `CONFIG_KSU_IMPLEMENTATION_NEXT` selects one implementation per
image. The default is KazeSU; the existing KazeSU gitlink must not be replaced.

SUSFS version and variant reporting come from the kernel's `include/linux/susfs.h`,
not this submodule. A v2.5 version string does not establish a GKI/KMI target.
Do not load a prebuilt GKI guard module over the native built-in implementation.

Validation covers separate server builds and extracted-function host tests.
No runtime or boot validation is implied by compilation alone.

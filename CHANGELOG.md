# Changelog

All notable changes to Soplos Welcome are documented in this file.

## [3.0.1-5] - 2026-12-24

This version is an optimization of the whole app: it opens its tabs without stopping, it
uses almost no processor while idle and it takes less space.

### Optimized

| Measured on the same computer | 3.0.1-4 | 3.0.1-5 |
| --- | --- | --- |
| Processor while idle (of one core) | 42 % | 0.2 % |
| Window stopped when Drivers opens | 0.7 s | 0 |
| Window stopped when Software, Kernels or Customization opens | 0.3 s | 0 |
| Processor time to change tab | 1.1 to 1.4 s | 0.1 to 0.8 s |
| Size of the icons | 25.7 MB | 4.6 MB |

- The window no longer stops while a tab opens. The questions about packages, Flatpak,
  Snap, hardware and kernels ran in the thread that draws the window; now they run apart.
  Drivers, Kernels and Customization also ask for all their packages at once, instead of
  starting one program per package.
- The window no longer spends processor time while nothing is happening. The progress bar
  kept moving, hidden, all the time the app was open; now it only exists while a job runs.
- The light or dark theme of the desktop is no longer asked every 4 seconds. The app asks
  when it opens, when the desktop says that its theme changed and when the window gets the
  focus again, so the change is seen at once. The light/dark button works as before.
- The icons of the apps were far bigger than shown (up to 4096 pixels for a place of 36).
  They are now 256 pixels at most.

### Fixed

- The progress bar shows the real progress. It was worked out by counting lines of text:
  with apt it stayed at 0 during the download and reached the end before the packages were
  set up, and with Flatpak, AppImages and downloaded packages it only went back and forth.
  Now apt, Flatpak and the downloads say their own percentage, in every language. The steps
  that give none (compiling, unpacking, Snap) keep the bar that goes back and forth. When
  a job ends well the bar is shown full for a moment.
- Gaming did not know the Sway desktop and took it for Xfce: the gaming wallpapers also made
  links in the folder of Xfce. Now they only go to the folder of the wallpapers of Soplos.

### Changed

- The icons of Software, Security, Recommended and Gaming fill their place by the same
  amount. Each one had its own transparent margin, so some looked bigger than others. The
  icons of Security and of the optimizations of Gaming are also bigger.
- The note of 3.0.1 about the colored stripes gave a cause that was not right. It is
  corrected below.

## [3.0.1-4] - 2026-12-21

### Fixed

- NVIDIA drivers on Linux 7.4, for real: the previous version tried the 580 patch and then the 550 patch on every source, and the 580 patch mixed the DRM and UVM changes. The patches are now those of nvidia-patches 1.7.2, one file per part and branch (550, 580, 590, 610 and 620), applied only to the branch found in `/usr/src` and with a check of its own for each part: DRM reset for 550, 580, 590 and 610, fbdev header for all five, UVM for 580, 590, 610 and 620. NVIDIA 620.85.02 already has them and is left untouched, and sources touched by an earlier 1.7.0 or 1.7.1 are repaired. The old 550 fallback is gone, so a 580 source no longer receives the 550 patch.

### Changed

- The kernel hook `00-soplos-nvidia-patches` is the one of nvidia-patches 1.7.2: it detects the branch from the sources, applies only that branch's patches and checks DRM, fbdev and UVM separately, so it repairs sources already patched by an earlier version, covers 620.70.10 and leaves 620.85.02 untouched. It is kept on removal while Soplos Store, Soplos Kernel Installer or Soplos Linux Installer is still installed.

## [3.0.1-3] - 2026-12-21

### Added

- NVIDIA drivers on Linux 7.4: the patches that are applied to the DKMS sources before the module is built now include the ones for 7.4, which removed the plane and crtc `reset` hooks of DRM, `VM_SPECIAL` and `is_vm_hugetlb_page()`. They are the files `nvidia-580-kernel7.4.patch` (open modules 580, 590 and 610) and `nvidia-550-kernel7.4.patch` (Debian 550) of nvidia-patches, tried in that order and only on sources that still have the old DRM hooks, so NVIDIA 620, which already has the change, and the kernels before 7.4 are not affected. The hook of kernel installs (`00-soplos-nvidia-patches`) has the same step.

## [3.0.1-2] - 2026-12-19

### Added

- Customization: Sway Ricing (`soplos-sway-ricing`), the customizer of Sway, is offered in
  Sway the way Theme Manager, Look Manager and Layout Switcher are in Xfce, Plasma and
  GNOME. It takes the place that 3.0.1-1 left empty. Sway Ricing is not offered in any
  other desktop, because it depends on Sway.
- Software: Sway has its own page: the programs of Xfce, without the button that integrates
  Snap in the Whisker Menu, which only exists in Xfce.

### Changed

- Customization and Software read the desktop from the same detection as the footer of
  the window.

### Fixed

- Welcome did not recognize Sway, and the footer of the window showed no desktop. It now
  shows Sway. Sway is recognized by `XDG_CURRENT_DESKTOP` or by the `SWAYSOCK` variable,
  which it always sets.

## [3.0.1-1] - 2026-12-18

### Added

- Customization: Sway is a desktop of its own. It shows the boot loader editor, Plymouth
  Manager and LucidGlyph, and no Theme Manager, which customizes Xfce and is not the
  customizer of Sway. It has no block of desktop settings, because Sway has none. The
  customizer of Sway will take the place of Theme Manager when it exists.

### Changed

- Customization: only the editor of the boot loader of the system is shown (GRUB Editor,
  Limine Editor or systemd-boot Editor). The other two are no longer drawn greyed out.
- Customization: a desktop that Welcome does not know no longer takes the tools of Xfce;
  it gets the same tools as Sway.
- Customization: the Soplos tools go back to four columns.

## [3.0.1] - 2026-12-11

### Fixed

- The banners at the top of the pages (Home, Software, Drivers, Kernels, Security,
  Recommended, Customization and Gaming) have a solid color under the picture, as the
  banners of the other Soplos apps. The picture covers the whole banner, so it looks the
  same as before. (Corrected in 3.0.1-5: this note said that it removed the colored
  stripes seen with WebKitGTK 2.54. It did not on every computer, so the missing color was
  not their cause.)

## [3.0.0-9] - 2026-12-11

### Fixed

- Systems that boot with systemd-boot were taken as GRUB: Customization offered GRUB Editor
  and greyed out systemd-boot Editor, and the BTRFS cards of Security that depend on the
  boot loader were wrong too. The window looked for the `loader` folder on the EFI
  partition, which the installer mounts for root only. It now reads what the boot loader
  leaves in the firmware (`LoaderInfo`), which any user can read.

## [3.0.0-8] - 2026-12-10

### Added

- Software tab: Soplos Panel, the catalog of the Soplos Linux applications, next to Soplos
  Store, in the Xfce, Plasma and GNOME editions.
- Customization: Soplos Limine Editor and Soplos systemd-boot Editor. Each boot editor,
  GRUB Editor included, is only active with its own boot loader; the other two are greyed
  out and say which one they need.

### Changed

- The Soplos tools of Customization are laid out in three columns, with the three boot
  editors in the first row.

### Removed

- Software tab: Warehouse. It is still available in Recommended.

## [3.0.0-7] - 2026-12-10

### Fixed

- Uninstalling DaVinci Resolve from its card in Recommended did nothing and said that no
  package was installed: it looked for packages whose name starts with `resolve`, and
  makeresolvedeb names them `davinci-resolve` or `davinci-resolve-studio`, each with its
  `-data` package. Those are the ones removed now, so an older version can be uninstalled
  to install a new one.

## [3.0.0-6] - 2026-12-09

### Fixed

- On real hardware the images of the window were drawn as black squares until
  something made them repaint. The previous revision forced the shared-memory
  rendering of WebKitGTK on every machine; it is now forced only in virtual
  machines, where it is needed, and on real hardware WebKitGTK uses its own
  renderer. Either variable set by the user is still respected.

## [3.0.0-5] - 2026-12-09

### Fixed

- Virtual machines now keep WebKitGTK's DMA-BUF renderer active and use shared-memory rendering instead of disabling DMA-BUF. This prevents blank or partially painted windows with WebKitGTK 2.54.

## [3.0.0-4] - 2026-12-08

### Fixed

- In the Software page, the Flatpak and Snap tiles no longer pull in extra software center plugins (`gnome-software-plugin-flatpak`, `gnome-software-plugin-snap`, `plasma-discover-backend-flatpak`, `plasma-discover-backend-snap`) across Tyron (Xfce), Boro (GNOME), and Tyson (Plasma). Installing Flatpak or Snap now installs only `flatpak` or `snapd`, avoiding accidental installation of GNOME Software or Discover alongside Soplos Store unless the user explicitly installs them.

## [3.0.0-3] - 2026-12-07

### Added

- Security: added `limine-btrfs` and `systemd-boot-btrfs` to the Backups family, enabled on Btrfs when the matching boot loader (`limine` or `systemd-boot`) is active, with localized descriptions and boot loader labels in all eight languages.

## [3.0.0-2] - 2026-11-20

### Fixed

- In the Software page, the Flatpak tile on Tyron (Xfce) was installing `gnome-software-plugin-flatpak` and `package-update-indicator` as extra packages, which pulled in GNOME Software as a dependency. It now installs only `flatpak`.

## [3.0.0-1] - 2026-11-19

### Added

- Soplos Gaming Panel in the Gaming page, first among the programs: it installs `soplos-gaming-panel` from the Soplos repository, with its icon and a description in the eight languages.

### Fixed

- The footer showed the Debian revision of a version without a stage ("3.0.0-1"): it only took it away from the middle ("3.0.0-1-beta"). It now shows "3.0.0" in both cases; About still shows the whole version.

## [3.0.0] - 2026-11-15

First stable release of Soplos Welcome 3.0. The version starts again at 3.0.0, without revision: the betas (up to 3.0.2-5-beta) were only for the development team and have to be removed before installing it.

### Changed

- Gaming: the Epic Games Launcher installs from Epic's own Linux package (`EpicGamesLauncher-x86_64.deb`, package `epic-games-launcher`) instead of the AppImage, whose address no longer exists. It is installed and removed with apt, and the package brings its menu entry, its icon and the `com.epicgames.launcher` link for the browser login.
- Recommended: Antigravity reads its latest version from its download page, the same one the installation takes, so the update notice follows every new release without a new version of Welcome. The address kept for installing without that page is the 2.7.0 one.
- New screenshots of the eight sections, in English.
- The AppStream metadata lists 3.0.0 as the only release: the betas were internal, and the software centers would sort them above 3.0.0. Their history stays in this file.

### Fixed

- Security: the icon of Stacer moved in its repository; it is downloaded from `icons/hicolor/256x256/apps/stacer.png` now.
- Every address Welcome uses was checked: repositories, keys, downloads and pages answer.

## [3.0.2-5-beta] - 2026-11-14

### Changed

- Recommended: PrintCraft is now PDFCraft. The releases of `storytold/pdfcraft` ship `pdfcraft-<ver>-linux-x86_64.deb` with the package `pdfcraft` since 0.21; the card, its description in the 8 languages and its icon follow. Installing it removes the old `printcraft` package first, and removing it removes either.
- Downloads from a GitHub release are checked against the `SHA256SUMS.txt` of that release when it publishes one and it names the file, besides the `.sha256` of the file as before; a download that does not match stops the installation.

### Fixed

- Recommended: the ArtCraft apps (PhotoCraft, VectorCraft, FilmCraft, EffectCraft, SoundCraft, LightCraft, PDFCraft, WordCraft, GridCraft, DeckCraft, DesignCraft, FigCraft and the ArtCraft Launcher) and Concat did not install. Their releases now also publish the signature of each package (`…linux-x86_64.deb.asc`), so the download address took two lines; only the file that ends in `linux-x86_64.deb` is taken now.

## [3.0.2-4-beta] - 2026-11-14

### Added

- Security: Grub BTRFS (the snapshots of btrfs in the boot menu) is greyed out, with "Only with GRUB", when the system boots with Limine or systemd-boot, as GRUB Editor in Customization.

## [3.0.2-3-beta] - 2026-11-14

### Added

- The boot loader of the system is detected: GRUB, Limine (the settings `limine-soplos` saves) or systemd-boot (its package and its folder on the EFI partition), the three that Soplos Linux Installer offers. The scripts share one set of functions for it (`src-tauri/src/commands/boot.rs`): the kernel parameters go to `/etc/default/grub` with GRUB and to `/etc/kernel/cmdline` with Limine and systemd-boot, and the boot menu is written again with `update-grub`, `limine-update` or `kernel-install add` for every kernel.
- Customization: GRUB Editor is greyed out, with "Only with GRUB", when the system boots with Limine or systemd-boot.

### Changed

- NVIDIA (repository of Debian and of NVIDIA), uninstalling NVIDIA and the PRIME "NVIDIA as primary GPU" mode put `nvidia-drm.modeset=1` where the boot loader reads it, instead of always in `/etc/default/grub`.
- Kernels: cleaning old kernels and the button "Update the boot menu" (before, "Update GRUB") update the boot loader the system has.
- The initramfs is rebuilt with `update-initramfs -u -k all` instead of `dracut --force`: on Soplos it is dracut's own wrapper, which also runs the hooks that copy the new initramfs to the EFI partition for systemd-boot, and it does every kernel, not only the running one.
- NVIDIA branches: 620 (Turing and newer) replaces 590 and 610; 580 stays for Maxwell and Pascal. The 620 branch is installed as NVIDIA publishes it for Debian 13, `nvidia-driver-pinning-620` and then `nvidia-open`.
- XanMod kernels: the x86-64 level of the processor is the one the dynamic linker reports (`ld.so --help`), as Soplos Kernel Installer shows it, and the flags only when that fails.

### Fixed

- The GTX 1650 and 1660 (Turing) were recommended nouveau: "gtx 16" was matched as a whole word, which a model number never is. They get the 620 branch.
- The NVIDIA 590 and 610 branches installed `nvidia-open-590` and `nvidia-open-610`, packages that NVIDIA's Debian 13 repository does not have.
- XanMod kernels: an Intel N150 under Proxmox that runs v3 kernels was read as v2.

## [3.0.2-2-beta] - 2026-11-12

### Added

- Customization, Plasma tab: Soplos Look Manager 3.0 is listed with the other Soplos tools (GRUB Editor and Plymouth Manager), with its icon and its description in the 8 languages.

## [3.0.2-1-beta] - 2026-11-07

### Added

- The package installs, only on a computer that has an NVIDIA graphics card, the kernel hook of the nvidia-patches project (`00-soplos-nvidia-patches`) in `/etc/kernel/postinst.d` and `/etc/kernel/header_postinst.d`, and runs it once. The hook runs before the DKMS hook of Debian when a kernel or its headers are installed: it downloads the latest patches (checked against the sha256 of their MANIFEST, with the ones downloaded before as a fallback) and applies them to the NVIDIA sources, so a kernel that arrives from a terminal builds the module. It never makes the installation of a kernel fail. The same hook is put in place by Soplos Kernel Installer, and the package removes it when it is removed, unless the Kernel Installer is still installed. On a computer with no NVIDIA graphics card nothing is left in `/etc` or `/var`.

## [3.0.2-beta] - 2026-11-04

### Added

- New category in Recommended, AI agents: OpenCode (desktop and command line), Claude Code, llama.cpp, Ollama, DeepSeek Harness and 9router. Claude Code is installed from the signed repository of Anthropic, after checking the fingerprint of its key. Ollama is checked against the checksum published with its release before it is unpacked, and it is set up with its service. DeepSeek Harness and 9router are installed for the user in `~/.local`, never as administrator.

### Changed

- The manual page of the program lists the gaming launchers and the Proton managers, and now counts 13 categories in Recommended.

## [3.0.1-9-beta] - 2026-10-29

### Changed

- The window no longer has the frame of the system: it is a card with rounded corners and its own minimize, maximize and close buttons at the top right. It can be moved from the top strip, the banner and the side bar, and double click on the strip maximizes it. The rounded corners need a compositing manager running, as the one of Xfce, Plasma or GNOME.
- New screenshots of every page, taken with the new window and the interface in English.

## [3.0.1-8-beta] - 2026-10-29

### Changed

- New application icon: an open welcome box with the shield, the chip and the gamepad rising out of it, and the Soplos seal on the ribbon, in place of the S of the logo. It is changed in the sizes of the package (`.ico`, `.icns` and the square logos), the window and the About dialog.

## [3.0.1-7-beta] - 2026-10-28

### Changed

- New application icon, in the sizes of the package, the window and the interface, and the new icons of the Soplos programs on the pages that list them.
- New hero images for the pages and the sections of the program, with the circuit style of the other Soplos 3.0 programs.
- New screenshots of every page, taken with the interface in English.

## [3.0.1-6-beta] - 2026-10-28

### Fixed

- Recommended tab (Development): Google Antigravity version detection now reads `ideVersion` from `product.json` instead of VS Code's base version in `package.json`, accurately identifying installed versions and update availability for 2.6.0.

## [3.0.1-5-beta] - 2026-10-24

### Added

- Gaming tab (launchers): Heronite, a light game launcher written in Rust that gathers Steam, Epic, GOG and Amazon games. It is installed from the `.deb` of its GitHub release, like R2ModMan, and the description is translated in the 8 supported languages.

## [3.0.1-4-beta] - 2026-10-24

### Added

- The hardware scan recognises an Apple computer from its DMI data and, in the Drivers tab, offers what a Mac needs: mbpfan (fan control) and TLP (battery) on MacBooks, both from Debian, and the driver of the FaceTime HD camera on any Mac that has it (Broadcom 1570), which is not in Debian. TLP stops the install instead of removing power-profiles-daemon when the desktop uses it. The camera driver is a community project and experimental: it is built into a local package from sources fetched at a pinned commit, so DKMS rebuilds it for every kernel and it can be removed, and the camera firmware is downloaded from Apple's update servers and checked against pinned checksums. Nothing is shown on a computer that is not a Mac.

### Fixed

- The output of the terminal had a fixed dark background, so in the light theme it stayed dark while its text changed color. It now uses the panel color of the theme.

## [3.0.1-3-beta] - 2026-10-23

### Added

- The window follows the light or dark theme of the desktop. It starts in the theme of the desktop and notices when it changes. The theme is read from the XDG portal and, when that says nothing, from each desktop: the colors of `kdeglobals` on Plasma, the name of the GTK theme on Xfce (a guess from words such as "dark") and the color scheme of GNOME. The button of the sidebar still switches the theme and keeps what it chose; switching to the theme the desktop has goes back to following it.

## [3.0.1-2-beta] - 2026-10-22

### Changed

- Gaming: OpenRGB is now installed from Debian together with its udev rules, instead of as a Flatpak. The Debian package ships no rules, and a Flatpak cannot give the host access to the USB and I2C devices, so the installer generates them with `openrgb --print-udev-rules` into `/etc/udev/rules.d/60-openrgb.rules`, loads the `i2c-dev` module now and at every boot (`/etc/modules-load.d/soplos-openrgb.conf`) and reloads udev. If OpenRGB does not generate its rules the installation fails with a clear message. Removing it also removes the rules and the module file. An OpenRGB already installed as a Flatpak is not detected by the card.

### Fixed

- Gaming: installing the wallpapers did nothing in the three desktops while reporting success. The privileged scripts run under `sh` (dash), which has no brace expansion, so `*.{jpg,png,...}` stayed literal and no file matched. The image extensions are now matched with `case`, the XFCE links and the GNOME list use the same match, and the script fails with an error if the archive holds no image.

## [3.0.1-1-beta] - 2026-10-22

### Added

- Drivers: NVIDIA DKMS patch for the Debian 550 driver on Linux 7.2+ (`NV_550_KERNEL72_COMPAT_PATCH`, Fix 6). NVIDIA 550.163.01 no longer built on kernels 7.2+: `linux/of_gpio.h` and `strncpy()` were removed from the kernel and `struct drm_atomic_state` became `struct drm_atomic_commit`. It is applied only when the source tree still has the 550 text and `patch --dry-run` succeeds.
- Drivers: NVIDIA DKMS patch for the 590 open modules on Linux 7.2+ (`NV_590_KERNEL72_COMPAT_PATCH`, Fix 7). It carries the Fix 6 changes and backports the `nvidia-uvm` changes NVIDIA 610 already has (`page_free` renamed `folio_free`, three-argument `zone_device_page_init()`) through two `conftest.sh` probes. Both patches build all five modules against `7.3.0-soplos-bore-ntsync-v4` and `7.2.11-soplos-bore-ntsync-v4`.
- Gaming launchers: Xodus Nexus, an unofficial Xbox and Microsoft Store (Game Pass) launcher, and the official Epic Games Launcher. Both are AppImages installed in `~/AppImages` with a user `.desktop` entry, like ES-DE, and need no root. Xodus Nexus resolves the latest GitHub release and checks the `.sha512sum` file the project publishes; the Epic Games Launcher is downloaded from Epic's own installer URL, which publishes no checksum, and its entry registers the `com.epicgames.launcher` URL scheme. The icons come from the upstream projects, and the descriptions are in the eight languages.
- Recommended apps: the rest of the ArtCraft suite by Storytold that ships a Linux package. WordCraft, GridCraft and DeckCraft (Word, Excel and PowerPoint alternatives) go in Office, and DesignCraft and FigCraft (InDesign and Figma alternatives) go in Graphics. They install the newest `linux-x86_64.deb` of their GitHub release, like the other Craft apps, with descriptions in the eight languages. CADCraft is left out because there is no CAD section, and AniCraft because it has no published release yet.
- `CHANGELOG.md` is installed as `/usr/share/doc/soplos-welcome/changelog.gz`.
- AppStream metainfo: categories and keywords in the eight languages, the same ones as the desktop entry.
- The Debian copyright now credits the third-party material the package ships: the DaVinci Resolve package creator `makeresolvedeb` by Daniel Tufvesson (distributed by its author without a license statement), the VirtualBox 7.2.10 Guest Additions by Oracle, the application logos in `appimage-icons`, and the `soplos-vmware-modules` package, which holds only Soplos build and kernel-hook scripts and no VMware code. Lucide (ISC), used for the interface icons, is declared too.
- README: version, license, platform, Tauri, Rust and Svelte badges.

### Changed

- Manual page rewritten: the eight sections, the languages, the privilege model, the internal `--run-privileged-script` option, keyboard shortcuts and files. It is installed compressed, as `/usr/share/man/man1/soplos-welcome.1.gz`.

### Fixed

- Drivers: the `NV_DMEM_CGROUP_INIT_PATCH` added in 3.0.1-beta was never applied. Its hunk header declared 7 old and 17 new lines while the body has 6 and 15, so `patch` rejected it as malformed and the install script only printed a warning. The header is corrected (`@@ -2818,6 +2818,15 @@`); it now applies to NVIDIA 610.57.04 and the module builds against the Linux 7.3 headers.
- Drivers: the repository install and the CUDA install applied the DKMS patches after `apt install`, but the driver package builds its DKMS module while dpkg configures it, so that first build ran on unpatched sources and, with `set -e`, a failure there aborted the script before any patch was applied. The install now tolerates that failure, applies the patches, runs `dpkg --configure -a` and repeats the install; in the CUDA install this happens before the repository is removed.
- AppStream metainfo: the screenshots were bare file names instead of web addresses, so software centers could not show them and the file did not validate. They now use their `raw.githubusercontent.com` address.
- Debian copyright: the `Source` field pointed to `soplos-welcome` and now points to the `soplos-welcome-3.0` repository.
- Manual page and README no longer mention `~/.config/soplos-welcome/` (never used by the application) or a system-wide autostart entry in `/etc/xdg/autostart/` (the package only creates the user one, `~/.config/autostart/org.soplos.welcome.desktop`).
- README version badge was still at `3.0.0-9-beta`.

## [3.0.1-beta] - 2026-10-20

### Fixed

- Added NVIDIA DKMS compatibility patch for Linux 7.3+ kernels (`NV_DMEM_CGROUP_INIT_PATCH`), resolving `dmem_cgroup_register_region` API signature changes on 610/Turing+ open modules.

## [3.0.0-9-beta] - 2026-10-19

### Added

- Added Unix manual page documentation (`soplos-welcome.1`) installed to `/usr/share/man/man1/`.
- Full 8-language translations for desktop entry (`soplos-welcome.desktop.hbs`) and AppStream metainfo.
- Standard Debian DEP-5 copyright documentation (`resources/debian/copyright`).
- Building and compilation documentation in `README.md`.

## [3.0.0-8-beta] - 2026-10-18

### Fixed

- Startup crash on Wayland (`Error 71 (Error de protocolo) dispatching to Wayland display`) when running on bare-metal hardware with NVIDIA/Nouveau drivers or following graphics driver changes: forced `WEBKIT_DISABLE_DMABUF_RENDERER=1` by default across all hardware.

## [3.0.0-7-beta] - 2026-10-17

### Changed

- Software tab: "Soplos Software Center" renamed to "Soplos Store" (new name, package `soplos-store` and new icon) in the GNOME, Xfce and Plasma variants.

## [3.0.0-6-beta] - 2026-10-16

### Added

- Software tab: new "Soplos Software Center" entry next to Repo Selector (GNOME, Xfce and Plasma variants), installable/removable like the other store front-ends.

## [3.0.0-5-beta] - 2026-10-14

### Added

- New Recommended applications: ArtCraft Launcher (Storytold's own installer/updater for the whole Craft app suite), under "App management", and SoundCraft (the suite's audio editor), under Multimedia's audio apps.

### Fixed

- Security tab's "Soplos Sys Cleaner" entry launched the advanced program (`soplos-sys-cleaner`) instead of the basic one (`soplos-sys-cleaner-basic`) it's meant to open.
- Recommended's multi-select action bar (select all / install / uninstall) covered the window's progress strip while a batch job was running, so progress was invisible in that mode even though it worked fine for single installs/uninstalls.
- Recommended's extended search (apt / Flathub / Snap) froze the whole window for a long time after pressing Enter, with the global progress bar showing but static. The three search commands ran on the UI's main thread; they now run on a background thread pool, so the window stays responsive and the bar animates while searching.
- The first extended search also paid for building the apt icon index (decompressing the DEP-11 metadata); that index is now built in the background when the Recommended tab opens.
- Flathub and Snap searches now time out after 8 seconds instead of potentially hanging, and the Snap query is URL-encoded so queries with spaces or special characters work.

## [3.0.0-4-beta] - 2026-10-10

### Fixed

- Ralink/MediaTek Wi-Fi firmware install button did nothing: it offered `firmware-ralink`, which has no install candidate in Debian testing/forky. Switched to `firmware-mediatek`, which absorbed the Ralink firmware blobs after MediaTek's acquisition of Ralink.
- Broadcom Wi-Fi chips with no open-source driver (BCM4311, BCM4321, BCM43142 and others) had no working install option — only the open `firmware-b43-installer` was offered, which doesn't cover them. Added a dedicated "Broadcom Wi-Fi (proprietary)" entry installing `broadcom-sta-dkms`.

## [3.0.0-3-beta] - 2026-10-08

### Added

- New Recommended applications: the ArtCraft suite (VectorCraft, FilmCraft, EffectCraft, LightCraft and PrintCraft — clean-room Rust rewrites of Illustrator, Premiere Pro, After Effects, Lightroom and Acrobat), and VMware Workstation Pro.
- VMware Workstation Pro install flow: pick the Broadcom bundle you already downloaded, run its official installer, then automatically install and build Soplos's own vmmon/vmnet kernel modules so VMware keeps working across kernel updates. Full uninstall included.
- DaVinci Resolve: uninstall support (previously install-only).
- New app icon (the "S" mark) for Soplos Welcome itself.
- AppImage-based Recommended entries (Affinity Suite, CoolerControl, Double Commander, Audacity, ES-DE) now write `X-AppImage-Version`/`X-AppImage-UpdateUrl` into the `.desktop` file they generate, so Soplos AppImage Manager's own update check works immediately without the user filling them in by hand under Properties. Double Commander, which has no real upstream version number, only gets the update URL (enabling AppImage Manager's date-based "direct" check instead of a fabricated version).

### Changed

- Patchy now always installs the latest upstream release instead of a version pinned at v1.00, and its icon was updated to the current official logo.
- Audacity switched from the (now discontinued) Debian package to the official AppImage, since Audacity 4 dropped .deb packaging entirely. Icon updated to the real one embedded in the official AppImage.
- Waydroid moved from the Developer category to Virtualization, where it belongs, and is now blocked from installing on an X11 session (it requires Wayland) instead of silently failing.

### Fixed

- VirtualBox Extension Pack install: a `wget` probe for a per-file checksum that VirtualBox's own download server doesn't publish was silently killing the whole script under `set -e`; fixed in the shared download helper.
- VirtualBox Extension Pack install: the downloaded file is now saved under the exact name VBoxManage expects, fixing a "name mismatch" install failure.
- VirtualBox install: now prints a clear completion message instead of leaving the terminal on the last raw apt output line.
- The VMware and DaVinci Resolve file pickers no longer freeze the whole window while the native file dialog is open.
- ES-DE install was pinned to a hardcoded GitLab package file ID that had gone stale (silently stuck on 3.4.0 while upstream was already on 3.5.0); now resolved dynamically from GitLab's release permalink, same as the GitHub-hosted entries.
- 35 install/uninstall actions across the Recommended catalog never printed a completion message, leaving the terminal output on the last raw `apt`/`flatpak` line with no visible confirmation the job had actually finished — every one of them now ends with a clear "X installed."/"X removed." line.

## [3.0.0-1-beta] - 2026-09-30

- New Recommended applications: Concat, Glassy Music, Orchard and Sonora.
- Smaller installed package: removed bundled files nothing in the app referenced, and moved the About-page screenshots out of the embedded webview bundle.

## [3.0.0-beta] - 2026-09-28

First beta of Soplos Welcome 3.0, a full rewrite in Tauri 2, Rust and Svelte.

### Added

- Sections: Home, Software, Drivers, Kernels, Security, Recommended, Customization and Gaming.
- Interface in eight languages: English, Spanish, German, French, Italian, Portuguese, Romanian and Russian. It starts in the system language and can be changed from the sidebar.
- Shared popup component with info, confirm, warning and danger variants, used by every dialog including the Flatpak scope choice and the Flathub dialog.
- Choice between installing Flatpak apps for your user only or for all users.
- System update and upgrade from the sidebar, with per-source selection (APT, Flatpak user, Flatpak system, Snap).
- Recommended applications: about 100 entries in 12 categories, single or multiple selection, and extended search across APT and Flathub.
- New recommended entries: Patchy, Fog Panther, WhatsApp as a Soplos WebApp and the Soplos-packaged Telegram.
- Antigravity update detection by reading the installed version, with an update button.
- DaVinci Resolve guided installation with optional virtual microphone and integrated GPU patches.
- Uninstall support for Brave, Visual Studio Code, Sublime Text and Antigravity.
- Clear disclosure and confirmation before installing VirtualBox (adds Oracle's own repository plus Debian's trixie-security repository) or the VirtualBox Extension Pack (Oracle's PUEL license, separate from VirtualBox's own open-source license).
- Automatic detection of virtual machines (VMware, VirtualBox, QEMU/KVM, Hyper-V) to work around a WebKitGTK rendering bug that otherwise leaves the window blank with no error.
- Launching the app again while it's already open focuses the existing window instead of opening a second one.
- Checksum verification for third-party downloads when the upstream project publishes one.

### Changed

- System cleaning keeps Flatpak runtimes still in use, such as VAAPI, GL and NVIDIA extensions, instead of pruning every unused runtime.
- Drivers, Security and Gaming sections load faster.
- Antigravity installs under /opt instead of the user home.

## [3.0.0-alpha] - 2026-09-17

Full architecture rewrite of Soplos Welcome, from Python 3 + GTK3 to Tauri 2. See the Architecture section of the README for details.

### Added

- Rust backend (`src-tauri/`) replacing the Python 3 + GTK3 codebase: one command module per section, privilege escalation through `pkexec` with the privileged script run from a temporary file instead of a long-lived root process, a job runner that streams long-running command output back to the interface, shell-argument validators for values interpolated into scripts, and checksum verification for third-party downloads.
- Svelte 4 + Tailwind CSS frontend (`src/`) replacing the GTK3 UI, with one view per section and a shared component library.
- Initial scaffolding of every section: Home, Software, Drivers, Kernels, Security, Recommended, Customization and Gaming, ported from the 2.x tabs.
- Soplos's own light/dark theme, independent of the desktop environment's GTK/Qt theme.


// The boot loader of this system, for the scripts that change the kernel
// command line or the boot entries (NVIDIA, PRIME, kernels). Soplos Linux
// Installer offers GRUB, Limine and systemd-boot, and purges GRUB when
// another one is chosen, so only one is ever installed:
//   - Limine: the settings limine-soplos saves at install time;
//   - systemd-boot: its package installed and its folder on the ESP;
//   - GRUB otherwise, as every Soplos installed by Calamares.
// GRUB reads its command line from /etc/default/grub (update-grub writes the
// menu); Limine and systemd-boot from /etc/kernel/cmdline (limine-update
// writes limine.conf; kernel-install the entry of each kernel, as Debian's
// own post-update hook does it).
//
// The functions are bash, put at the top of the pkexec scripts.

pub(crate) const BOOT_FUNCTIONS: &str = r#"
soplos_bootloader() {
    if [ -f /etc/limine-soplos/install.conf ]; then
        echo limine
        return
    fi
    if dpkg-query -W -f='${Status}' systemd-boot 2>/dev/null | grep -q "install ok installed"; then
        for esp in /boot/efi /efi /boot; do
            if [ -d "$esp/loader" ]; then
                echo systemd-boot
                return
            fi
        done
    fi
    echo grub
}

# /etc/kernel/cmdline, created from the running command line when missing.
soplos_kernel_cmdline() {
    if [ ! -s /etc/kernel/cmdline ]; then
        mkdir -p /etc/kernel
        sed -e 's/BOOT_IMAGE=[^ ]* *//' -e 's/initrd=[^ ]* *//g' /proc/cmdline > /etc/kernel/cmdline
    fi
}

# Adds a kernel parameter where the boot loader reads it.
soplos_cmdline_add() {
    local param="$1"
    case "$(soplos_bootloader)" in
        grub)
            if ! grep -qF -- "$param" /etc/default/grub; then
                sed -i "s|GRUB_CMDLINE_LINUX_DEFAULT=\"\([^\"]*\)\"|GRUB_CMDLINE_LINUX_DEFAULT=\"\1 $param\"|" /etc/default/grub
            fi
            ;;
        *)
            soplos_kernel_cmdline
            if ! grep -qF -- "$param" /etc/kernel/cmdline; then
                sed -i "s|\$| $param|" /etc/kernel/cmdline
            fi
            ;;
    esac
}

# Takes a kernel parameter out of where the boot loader reads it.
soplos_cmdline_remove() {
    local param="$1"
    local file=/etc/default/grub
    [ "$(soplos_bootloader)" = grub ] || file=/etc/kernel/cmdline
    [ -f "$file" ] && sed -i "s| $param||g" "$file"
    return 0
}

# Writes the boot menu again with the kernels of /boot.
soplos_boot_update() {
    case "$(soplos_bootloader)" in
        limine)
            echo "Updating the Limine menu..."
            limine-update
            ;;
        systemd-boot)
            echo "Updating the systemd-boot entries..."
            for image in /boot/vmlinuz-*; do
                [ -e "$image" ] || continue
                version="${image#/boot/vmlinuz-}"
                if [ -f "/boot/initrd.img-$version" ]; then
                    kernel-install add "$version" "$image" "/boot/initrd.img-$version"
                else
                    kernel-install add "$version" "$image"
                fi
            done
            ;;
        *)
            echo "Updating GRUB..."
            if [ -x /usr/sbin/update-grub ]; then
                /usr/sbin/update-grub
            else
                update-grub
            fi
            ;;
    esac
}
"#;

// What the loader of this start left in the firmware, readable by any user.
const LOADER_INFO: &str = "/sys/firmware/efi/efivars/LoaderInfo-4a67b082-0a4c-41cf-b6c7-440b29bb8c4f";

fn bootloader_of(limine_soplos: bool, loader_info: &str) -> &'static str {
    if limine_soplos {
        "limine"
    } else if loader_info.starts_with("systemd-boot") {
        "systemd-boot"
    } else {
        "grub"
    }
}

/// The boot loader for the window: "grub", "limine" or "systemd-boot".
/// Customization and Security grey out what belongs to the other two. It does
/// not look for the folder on the ESP as soplos_bootloader does: the installer
/// mounts it for root only, and the window runs as the user.
#[tauri::command(async)]
pub fn get_bootloader() -> String {
    // The variable is UTF-16 after four bytes of attributes.
    let info = std::fs::read(LOADER_INFO).unwrap_or_default();
    let info: String = info.iter().skip(4).filter(|b| **b != 0).map(|b| *b as char).collect();
    bootloader_of(std::path::Path::new("/etc/limine-soplos/install.conf").exists(), &info).into()
}

#[cfg(test)]
mod tests {
    use super::bootloader_of;

    #[test]
    fn the_boot_loader_is_told_by_the_firmware() {
        assert_eq!(bootloader_of(false, "systemd-boot 259.1-1"), "systemd-boot");
        assert_eq!(bootloader_of(false, "GRUB 2.14-5"), "grub");
        // BIOS, or a loader that leaves no variable.
        assert_eq!(bootloader_of(false, ""), "grub");
        assert_eq!(bootloader_of(true, ""), "limine");
    }
}
